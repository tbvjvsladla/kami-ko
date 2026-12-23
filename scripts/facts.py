"""Compare final files against a separate, pre-composition facts.json."""
import base64
from decimal import Decimal
from fractions import Fraction
import json
import os
from pathlib import Path
import re
import subprocess

from lxml import etree
import pymupdf
from weasyprint import HTML

import docx_marks
from docx_content import body_content
from report_facts import normalize, report_blocks, verify_docx
from render import highlight_code_blocks, render_latex_in_html


def equal(where, expected, actual):
    if expected != actual:
        raise ValueError(f"{where}: expected {str(expected)[:180]!r}, observed {str(actual)[:180]!r}")


def shown(text):
    """Drop the text-style selector that Pandoc adds after some arrows. PDF text does not carry it."""
    return text.replace("\ufe0e", "")


def compact(text):
    text = shown(text).replace("\u2060", "").replace("\xad", "")
    parts = text.split()
    return "".join((" " if i and parts[i-1][-1].isdigit() and part[0].isdigit() else "") + part
                   for i, part in enumerate(parts))


def pdf_stream(text):
    # PDF extraction inserts whitespace even between adjacent table cells.
    return re.sub(r"[\s\u2060\xad\ufe0e]+", "", text)


def compare_list(where, expected, actual):
    equal(where + " count", len(expected), len(actual))
    for i, (want, got) in enumerate(zip(expected, actual), 1):
        equal(f"{where}[{i}]", compact(want), compact(got))


def half_up(value, places):
    scale = 10 ** places
    digits, remainder = divmod(abs(value.numerator) * scale, value.denominator)
    if 2 * remainder >= value.denominator:
        digits += 1
    whole, fraction = divmod(digits, scale)
    sign = "-" if value < 0 else ""
    suffix = f".{fraction:0{places}d}" if places else ""
    return f"{sign}{whole}{suffix}"


def resolve(source):
    """References are JSON row indices, including the header at index zero."""
    values = {}
    for key, op in source["calculations"].items():
        def cell(index):
            row, col = op["cells"][index]
            return Fraction(Decimal(source["tables"][op["table"]][row][col]))

        kind = op["operation"]
        if kind == "difference_pp":
            if cell(1) <= 0 or cell(3) <= 0:
                raise ValueError(f"{key} denominator")
            value = (cell(0) / cell(1) - cell(2) / cell(3)) * 100
            unit = "%p"
        elif kind == "percent":
            value = Fraction(Decimal(op["raw"])) * 100
            unit = "%"
        elif kind == "round":
            value = Fraction(Decimal(op["raw"]))
            unit = op["unit"]
        else:
            raise ValueError(f"unknown calculation {key}")
        equal(key, "half-up", op["rounding"])
        places = op["places"]
        if type(places) is not int or not 0 <= places <= 12:
            raise ValueError(key)
        values[key] = half_up(value, places) + unit
    return values


def substitute(text, values):
    if re.search(r"[{}]", re.sub(r"\{\w+\}", "", text)):
        raise ValueError(f"invalid facts placeholder: {text}")
    return re.sub(r"\{(\w+)\}", lambda match: values[match[1]], text)


def check_cells(source, key):
    """Refuse an undeclared empty cell. `blank_cells` lists the ones meant to be filled in by hand."""
    rows = source["tables"][key]
    declared = source.get("blank_cells", {}).get(key, [])
    blank = [[i, j] for i, row in enumerate(rows) for j, value in enumerate(row) if not shown(value).strip()]
    if any("[DATA NEEDED" in value for row in rows for value in row) or any(cell not in declared for cell in blank):
        raise ValueError(f"facts.json table {key} required cell")
    if sorted(declared) != blank or any(row == 0 for row, _ in blank):
        raise ValueError(f"facts.json table {key} blank_cells")


def check_blank_keys(source):
    if unknown := sorted(set(source.get("blank_cells", {})) - set(source["tables"])):
        raise ValueError(f"facts.json blank_cells without a table: {unknown}")


def expected_pages(source, dom, slides, blocks):
    values = resolve(source)
    pages = []
    used = []
    for i, item in enumerate(source["slides" if slides else "report"], 1):
        if blocks is None:
            texts = [substitute(s, values) for s in item["text"]]
        else:
            texts = [s for block in blocks for s in (
                [block["code"]] if isinstance(block, dict) else block) if isinstance(s, str)]
            if any(not block for block in blocks):
                raise ValueError("facts.json empty block")
        if not texts or any(not s.strip() or "[DATA NEEDED" in s for s in texts):
            raise ValueError(f"facts.json page {i} empty required field")
        for gap in item.get("optional_gaps", []):
            if not re.fullmatch(r"\[DATA NEEDED: [^\]\d]+\]", gap):
                raise ValueError(f"invalid optional gap {gap}")
            texts.append(gap)
        start = len(pages)
        parts = []
        for key in item["tables"]:
            used.append(key)
            rows = source["tables"][key]
            if len(rows) < 2 or any(len(r) != len(rows[0]) for r in rows):
                raise ValueError(f"facts.json table {key} required cell")
            check_cells(source, key)
            cursor = 1
            while cursor < len(rows):
                page, index = (start + len(parts), 0) if slides else (start, len(parts))
                observed = dom[page]["tables"][index]
                if len(observed) < 2:
                    raise ValueError(f"HTML table {key} empty")
                part = [rows[0], *rows[cursor:cursor+len(observed)-1]]
                equal(f"HTML table {key} rows", len(part), len(observed))
                for j, (row, got) in enumerate(zip(part, observed)):
                    compare_list(f"HTML {page+1} {key} row {cursor+j-1 if j else 0}", row, got)
                parts.append(part)
                cursor += len(part)-1
        for j in range(max(1, len(parts)) if slides else 1):
            number = len(pages)+1
            page_text = texts + ([str(number)] if slides and item.get("folio") else [])
            page = dict(text=page_text, tables=[parts[j]] if slides and parts else parts,
                        visuals=item["visuals"], notes=item.get("notes", ""))
            pages.append(page)
    equal("facts.json table coverage", sorted(source["tables"]), sorted(used))
    check_blank_keys(source)
    equal("HTML pages", len(pages), len(dom))
    if not pages:
        raise ValueError("facts.json empty")
    return pages


def visual(asset, spec, uri, chart):
    svg = asset.read_bytes()
    root = etree.fromstring(svg)
    if "chart" in spec:
        equal(str(asset), spec["chart"], json.loads(root.get("data-kami-spec"), parse_float=Decimal))
        equal(str(asset) + " chart rendering", chart, svg.decode())
    else:
        equal(str(asset), spec["svg"], svg.decode())
    printed = subprocess.check_output(["rsvg-convert", "--format", "svg", asset], timeout=45)
    equal("print rendering " + asset.name, True, printed == asset.with_suffix(".print.svg").read_bytes())
    equal("HTML visual " + asset.name, True, uri.startswith("data:image/svg+xml;base64,") and
          base64.b64decode(uri.split(",", 1)[1], validate=True) == printed)
    png = subprocess.check_output(["rsvg-convert", "-z", "3", asset], timeout=45)
    equal("Office visual " + asset.name, True, png == asset.with_suffix(".png").read_bytes())
    return png


def office_tables(tables):
    return [[[cell.text for cell in row.cells] for row in t.rows] for t in tables]


def compare_rows(where, rows, actual):
    equal(where + " rows", len(rows), len(actual))
    for i, (row, got) in enumerate(zip(rows, actual), 1):
        equal(f"{where} row {i} columns", len(row), len(got))
        for j, (value, observed) in enumerate(zip(row, got), 1):
            equal(f"{where} row {i} col {j}", shown(value), shown(observed))


def office(path, pages, source, pictures, blocks, fragments, math_source):
    if path.suffix == ".docx":
        from docx import Document
        from docx.oxml.ns import qn
        doc = Document(path)
        if doc.element.xpath(".//w:vanish|.//w:webHidden"):
            raise ValueError("DOCX hidden text")
        docx_marks.check(doc, path.with_suffix(".html"))
        if blocks is not None:
            pictures[0] = verify_docx(doc, blocks, fragments, pictures[0], math_source)
        else:
            compare_list("DOCX paragraph", pages[0]["text"], [p.text for p in docx_marks.body(doc) if p.text.strip()])
        keys = source["report"][0]["tables"]
        _, tables = body_content(doc)
        equal("DOCX tables", len(keys), len(tables))
        for key, table in zip(keys, office_tables(tables)):
            compare_rows("DOCX " + key, source["tables"][key], table)
        images = [doc.part.related_parts[b.get(qn("r:embed"))].blob
                  for b in doc.element.xpath(".//a:blip")]
        equal("DOCX pictures", True, images == pictures[0])
        return

    from pptx import Presentation
    deck = Presentation(path)
    equal("PPTX pages", len(pages), len(deck.slides))
    for n, (slide, want, images) in enumerate(zip(deck.slides, pages, pictures), 1):
        where = f"PPTX slide{n}.xml"
        if slide._element.get("show") in ("0", "false") or slide._element.xpath('.//*[@hidden="1" or @hidden="true"]'):
            raise ValueError(where + " hidden")
        compare_list(where, want["text"], [s.text for s in slide.shapes if s.has_text_frame and s.text])
        tables = office_tables(s.table for s in slide.shapes if s.has_table)
        equal(where + " table count", len(want["tables"]), len(tables))
        for i, (rows, actual) in enumerate(zip(want["tables"], tables), 1):
            compare_rows(f"{where} table {i}", rows, actual)
        equal(where + " pictures", True, images == [s.image.blob for s in slide.shapes if s.shape_type == 13])
        equal(where + " notes", compact(want["notes"]), compact(slide.notes_slide.notes_text_frame.text))


def report_body(words, page_box):
    # Running headers and folios interrupt paragraphs that span two pages.
    top = page_box.content_box_y() * 0.75
    bottom = top + page_box.height * 0.75
    return pdf_stream("".join(w[4] for w in words if top <= (w[1] + w[3]) / 2 < bottom))


def pdf(html, pages, slides, fragments):
    src = html.parent / "assets" / (html.stem + ".pdf-source.html")
    raw = src.read_text(encoding="utf8")
    equal("PDF source", True, raw.replace("\u2060", "") == html.read_text(encoding="utf8").replace("\u2060", ""))
    rendered = HTML(string=highlight_code_blocks(render_latex_in_html(raw)), base_url=str(src.parent)).render()
    layout = rendered.pages
    rendered = rendered.write_pdf()
    math_count = 0
    observed = []
    positions = []
    with pymupdf.open(html.with_suffix(".pdf")) as doc, pymupdf.open(stream=rendered, filetype="pdf") as ref:
        equal("PDF pages", len(ref), len(doc))
        if slides:
            equal("PDF slides", len(pages), len(doc))
        for n, page in enumerate(doc):
            where = f"PDF page {n+1}"
            if fragments:
                drawings = page.get_drawings()
                for box in layout[n]._page_box.descendants():
                    if box.element_tag != "{http://www.w3.org/2000/svg}svg" or box.element.get("role") != "img":
                        continue
                    math_count += 1
                    x, y = box.content_box_x(), box.content_box_y()
                    region = pymupdf.Rect(x, y, x + box.width, y + box.height) * 0.75
                    # MathJax uses empty paths for function application and nonbreaking space.
                    paths = sum(1 for path in box.element.findall(".//{*}path")
                                if path.get("d") or path.get("data-c") not in ("2061", "A0"))
                    ink = sum(region.contains(d["rect"].tl + (d["rect"].br - d["rect"].tl) * 0.5)
                              for d in drawings if d["type"] in ("f", "fs"))
                    if ink < paths or not page.rect.contains(region):
                        raise ValueError(where + " missing math glyphs")
            pix = page.get_pixmap()
            equal(where + " image", True, pix.samples == ref[n].get_pixmap().samples)
            text = compact(page.get_text())
            equal(where + " text", compact(ref[n].get_text()), text)
            words = page.get_text("words")
            equal(where + " text positions", True, words == ref[n].get_text("words"))
            positions.append([word[:5] for word in words])
            observed.append(pdf_stream(text) if slides else report_body(words, layout[n]._page_box))
    if fragments:
        equal("PDF math regions", len(fragments), math_count)
    for n, want in enumerate(pages):
        body = observed[n] if slides else "".join(observed)
        for text in want["text"]:
            if pdf_stream(text) not in body:
                raise ValueError(f"PDF {n+1} missing {text}")
        remaining = body
        for table in want["tables"]:
            for row in table:
                key = pdf_stream("".join(row))
                if not key:
                    continue
                if key not in remaining:
                    raise ValueError(f"PDF {n+1} missing or displaced row {row}")
                remaining = remaining.split(key, 1)[1]
    return positions


def verify(raw, charts, html, mode):
    source = json.loads(raw, parse_float=Decimal)
    if not source["origin"].strip():
        raise ValueError("facts.json origin missing")
    if mode not in ("report", "slides"):
        raise ValueError("facts.json mode")
    slides = mode == "slides"
    blocks = fragments = math_source = None
    if not slides and any(not isinstance(s, str) for s in source["report"][0]["text"]):
        values = resolve(source)
        blocks, fragments, math_source = report_blocks(
            source["report"][0], html.parent / "document.json", lambda text: substitute(text, values))
    result = subprocess.run([os.environ["KAMI_NODE"], Path(__file__).with_name("facts_dom.mjs"), html],
                            input=json.dumps(fragments).encode(), capture_output=True, timeout=90)
    if result.returncode:
        errors = result.stderr.decode(errors="replace").splitlines()
        reason = next((s for s in errors if "Error:" in s), "browser extraction failed")
        raise ValueError(f"HTML {html.name}: {reason}")
    dom = json.loads(result.stdout)
    pages = expected_pages(source, dom, slides, blocks)
    if blocks is not None:
        blocks.extend([gap] for gap in source["report"][0].get("optional_gaps", []))
    pictures = []
    count = 0
    for n, (want, got) in enumerate(zip(pages, dom), 1):
        where = f"HTML {n}"
        if blocks is None:
            compare_list(where, want["text"], got["text"])
        else:
            equal(where + " algorithm rows", {str(k): v for k, v in math_source[3].items()},
                  got["algorithms"])
            equal(where + " report blocks", blocks, normalize(got["blocks"]))
        equal(where + " tables", len(want["tables"]), len(got["tables"]))
        if slides:
            equal(where + " notes", compact(want["notes"]), compact(got["notes"]))
        equal(where + " images", len(want["visuals"]), len(got["images"]))
        images = []
        for key, uri in zip(want["visuals"], got["images"]):
            count += 1
            name = f"slide-{n:02}-visual.svg" if slides else f"visual-{count:03}.svg"
            images.append(visual(html.parent / "assets" / name, source["visuals"][key], uri, charts.get(key)))
        pictures.append(images)
    equal("visual coverage", sorted(source["visuals"]), sorted(k for p in pages for k in p["visuals"]))
    office(html.with_suffix(".pptx" if slides else ".docx"), pages, source, pictures, blocks, fragments, math_source)
    positions = pdf(html, pages, slides, fragments)
    record = html.parent / "assets" / (html.stem + ".facts.json")
    # Embed the validated JSON directly so replay uses the same decimal literals.
    evidence = json.dumps(dict(pages=pages, pdf=positions), ensure_ascii=False, indent=2)
    record.write_text('{"source": ' + raw + ',' + evidence[1:], encoding="utf8")
    return f"{mode} HTML/PDF/Office verified: {record}"
