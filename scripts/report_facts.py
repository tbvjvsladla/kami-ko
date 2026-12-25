"""Ordered report paragraphs, including embedded math and verbatim code."""
import json
import subprocess

import docx_marks
import report_algorithm as algorithm
from math_render import _render_svg
from office_math import dimensions, office_math
from report_math import formula, resolve_formulas


def normalize(blocks):
    # Merge formatting runs without collapsing code indentation or picture boundaries.
    result = []
    for block in blocks:
        if isinstance(block, dict):
            result.append(block)
            continue
        parts = []
        for part in block:
            if isinstance(part, str):
                part = part.replace("\ufe0e", "")
                if parts and isinstance(parts[-1], str):
                    parts[-1] += part
                else:
                    parts.append(part)
            else:
                parts.append(part)
        result.append([s.strip() if isinstance(s, str) else s for s in parts
                       if not isinstance(s, str) or s.strip()])
    return result


def manuscript(node, points=10.5):
    if isinstance(node, list):
        for child in node:
            yield from manuscript(child, points)
    elif isinstance(node, dict):
        if item := algorithm.source(node):
            yield item, None
        elif node.get("t") in ("Math", "RawInline", "RawBlock"):
            if item := formula(node):
                yield item, points
        elif node.get("t") == "CodeBlock":
            if not {"kami-visual", "mermaid"}.intersection(node["c"][0][1]):
                yield {"code": node["c"][1]}, None
        else:
            if node.get("t") == "Header":
                points = {1: 21, 2: 16, 3: 12}.get(node["c"][0], points)
            for value in node.values():
                yield from manuscript(value, points)


def report_blocks(item, path, substitute):
    blocks, formulas, contents, visuals = [], [], [], []
    styles = {}
    ordinal = 0
    for entry in item["text"]:
        if isinstance(entry, str):
            blocks.append([substitute(entry)])
        elif isinstance(entry, list) and entry:
            parts = []
            for part in entry:
                if isinstance(part, str):
                    parts.append(substitute(part))
                elif set(part) == {"tex", "display"} and part["tex"].strip() and type(part["display"]) is bool:
                    parts.append({"math": len(formulas)})
                    formulas.append(part)
                    contents.append(part)
                else:
                    raise ValueError("facts.json invalid math")
            blocks.append(parts)
        elif isinstance(entry, dict) and set(entry) == {"algorithm", "source", "rows"}:
            ordinal += 1
            contents.append({"algorithm": entry["algorithm"], "source": entry["source"]})
            rows = entry["rows"]
            if algorithm.parse(entry, ordinal) != rows:
                raise ValueError(f"algorithm {ordinal} rows mismatch")
            for i, (depth, text) in enumerate(rows):
                styles[len(blocks)] = algorithm.style(i, depth, text, len(rows))
                parts = []
                for part in algorithm.parts(text):
                    if isinstance(part, str):
                        parts.append(part)
                    else:
                        parts.append({"math": len(formulas)})
                        formulas.append(part)
                blocks.append(parts)
        elif isinstance(entry, dict) and set(entry) == {"code"} and entry["code"].strip():
            contents.append(entry)
            blocks.append(entry)
        elif isinstance(entry, dict) and set(entry) == {"visual"}:
            blocks.append([{"visual": len(visuals)}])
            visuals.append(entry["visual"])
        else:
            raise ValueError("facts.json invalid report block")
    if visuals != item["visuals"]:
        raise ValueError("facts.json visual order")
    ast = json.loads(path.read_text(encoding="utf8"))
    entries = list(manuscript(ast["blocks"]))
    if [entry for entry, _ in entries] != contents:
        raise ValueError("report manuscript math/code mismatch")
    algorithm.expand(ast["blocks"])
    entries = list(manuscript(ast["blocks"]))
    if [entry for entry, size in entries if size is not None] != formulas:
        raise ValueError("algorithm math mismatch")
    resolved, _ = resolve_formulas(formulas)
    fragments = _render_svg(resolved) if resolved else []
    points = [size for _, size in entries if size is not None]
    return normalize(blocks), fragments, (resolved, points, ast["pandoc-api-version"], styles)


def structure(node):
    return node.tag, dict(node.attrib), node.text, [structure(c) for c in node]


def check_math_size(blip, size, position):
    from docx.oxml.ns import qn
    drawing = next(blip.iterancestors(qn("w:drawing")), None)
    if drawing is None or list(drawing.iter(qn("a:srcRect"))):
        raise ValueError("DOCX missing or cropped math drawing")
    if drawing.getparent().xpath("./w:rPr/w:position/@w:val") != [position]:
        raise ValueError("DOCX math baseline mismatch")
    for tag in ("wp:extent", "a:ext"):
        extents = list(drawing.iter(qn(tag)))
        if len(extents) != 1 or (extents[0].get("cx"), extents[0].get("cy")) != size:
            raise ValueError("DOCX math extent mismatch")


def docx_blocks(doc, styles):
    from docx.oxml.ns import qn
    index = 0
    for p in docx_marks.body(doc):
        if p.style.name == "Source Code":
            index += 1
            yield {"code": p.text}
            continue
        parts = []
        for node in p._p.xpath(".//w:t|.//w:br|.//w:tab|.//a:blip|.//m:oMathPara|.//m:oMath[not(ancestor::m:oMathPara)]"):
            if node.tag in (qn("m:oMath"), qn("m:oMathPara")):
                parts.append(structure(node))
            elif node.tag == qn("a:blip"):
                parts.append(doc.part.related_parts[node.get(qn("r:embed"))].blob)
            else:
                parts.append(node.text or " ")
        if p.text.strip() or any(not isinstance(x, str) for x in parts):
            if name := styles.get(index):
                _, role, depth = name.split("-")
                if p.style.name != name or not p.paragraph_format.keep_together:
                    raise ValueError("DOCX algorithm row style mismatch")
                if role in ("body", "last"):
                    from docx.shared import Pt
                    indent = Pt(30 + 14 * int(depth))
                    fmt = p.paragraph_format
                    if (fmt.left_indent != indent or fmt.first_line_indent != -indent
                            or not fmt.tab_stops or fmt.tab_stops[0].position != indent):
                        raise ValueError("DOCX algorithm indentation mismatch")
            index += 1
            yield parts


def verify_docx(doc, blocks, fragments, pictures, math_source):
    formulas, points, version, styles = math_source
    if formulas and doc.styles["Normal"].font.size.pt != 10.5:
        raise ValueError("DOCX report font size mismatch")
    sizes = []
    expected = []
    for block in blocks:
        if isinstance(block, dict):
            expected.append(block)
            continue
        parts = []
        for part in block:
            if isinstance(part, str):
                parts.append(part)
            elif "math" in part:
                index = part["math"]
                item = formulas[index]
                equation, reason = office_math(item, version, points[index])
                if reason:
                    fragment = fragments[index]
                    svg = fragment[fragment.index("<svg "):fragment.rindex("</svg>")+6].encode()
                    size, position, pixels = dimensions(svg, points[index], item["display"])
                    png = subprocess.check_output(["rsvg-convert", "-w", str(pixels)],
                                                  input=svg, timeout=45)
                    parts.append(png)
                    sizes.append((size, position))
                else:
                    parts.append(structure(equation))
            else:
                parts.append(pictures[part["visual"]])
                sizes.append(None)
        expected.append(parts)
    if normalize(docx_blocks(doc, styles)) != expected:
        raise ValueError("DOCX paragraph, code or embedded picture mismatch")
    for blip, size in zip(doc.element.xpath(".//a:blip"), sizes, strict=True):
        if size is not None:
            check_math_size(blip, *size)
    return [part for block in expected for part in block if isinstance(part, bytes)]
