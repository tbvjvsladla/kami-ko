"""`compose` 결과의 HTML·PDF·Office를 편성 전에 만든 facts.json과 대조한다.

`report`·`slides`와 달리 표를 쪽마다 나누지 않고, 래스터와 장식 그림을 받는다.
"""
import base64
from decimal import Decimal
import json
import os
from pathlib import Path
import re
import subprocess

from docx import Document
from docx.oxml.ns import qn
from docx.table import _Cell
from lxml import etree
from pptx import Presentation
from pptx.enum.shapes import MSO_SHAPE_TYPE

from compose_images import office_file, screen_file
from docx_content import body_content
import facts

MIME_TYPES = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".svg": "image/svg+xml"}


def _read_html(html):
    """브라우저에서 실제로 보이는 글·표·그림·노트를 읽는다."""
    script = Path(facts.__file__).with_name("facts_dom.mjs")
    result = subprocess.run([os.environ["KAMI_NODE"], script, html, "compose"], input=b"null", capture_output=True, timeout=90)
    if result.returncode:
        errors = result.stderr.decode(errors="replace").splitlines()
        reason = next((line for line in errors if "Error:" in line), "browser extraction failed")
        raise ValueError(f"HTML {html.name}: {reason}")
    return json.loads(result.stdout)


def _check_bands(html):
    """HTML 표에서 셀이 하나인 행이 열 전부를 덮는지 본다. Word의 띠는 언제나 열 전부를 덮는다."""
    # 결과 HTML에는 글꼴이 들어 있어 lxml의 기본 크기 제한을 넘을 수 있다.
    tree = etree.parse(html, etree.HTMLParser(encoding="utf-8", huge_tree=True))
    for index, table in enumerate(tree.iter("table"), 1):
        rows = [row.xpath("./th|./td") for row in table.iter("tr")]
        columns = max(map(len, rows), default=0)
        for number, cells in enumerate(rows, 1):
            if len(cells) == 1:
                facts.equal(f"HTML table {index} row {number} colspan", str(columns), cells[0].get("colspan", "1"))


def _expected_table(source, key):
    """원자료의 표를 돌려준다. 문서의 표에서 값이 하나인 행은 열 전부를 덮는 띠다."""
    rows = source["tables"][key]
    cells = [cell for row in rows for cell in row]
    columns = max(map(len, rows), default=0)
    if len(rows) < 2 or any(len(row) not in (1, columns) for row in rows):
        raise ValueError(f"facts.json table {key} shape")
    if any(not cell.strip() or "[DATA NEEDED" in cell for cell in cells):
        raise ValueError(f"facts.json table {key} required cell")
    return rows


def _expected_page(source, item, values, number):
    """facts.json의 문서나 슬라이드 하나를 대조할 글·표·그림·노트로 푼다."""
    if any(not isinstance(text, str) for text in item["text"]):
        raise ValueError(f"facts.json page {number}: compose는 문자열만 대조한다")
    texts = [facts.substitute(text, values) for text in item["text"]]
    if not texts or any(not text.strip() or "[DATA NEEDED" in text for text in texts):
        raise ValueError(f"facts.json page {number} empty required field")
    gaps = item.get("optional_gaps", [])
    for gap in gaps:
        if not re.fullmatch(r"\[DATA NEEDED: [^\]\d]+\]", gap):
            raise ValueError(f"invalid optional gap {gap}")
    return {
        "text": texts + gaps + ([str(number)] if item.get("folio") else []),
        "tables": [_expected_table(source, key) for key in item["tables"]],
        "visuals": item["visuals"],
        "notes": item.get("notes", ""),
    }


def _block_pictures(block):
    """문서 블록 하나에 든 그림을 돌려준다. 배너의 로고는 언제나 장식이다."""
    if block["type"] == "picture":
        return [block]
    if block["type"] == "banner" and block["logo"]:
        return [{**block["logo"], "visual": None, "decorative": True}]
    return []


def _model_pictures(html, slides):
    """Office 모델의 그림을 쪽마다 놓인 순서로 돌려준다. 문서는 한 쪽으로 본다."""
    name = "scene.json" if slides else "document.json"
    model = json.loads((html.parent / name).read_text(encoding="utf-8"))
    if slides:
        return [[item for item in page["elements"] if item["type"] == "picture"] for page in model["pages"]]
    blocks = [block for section in model["sections"] for block in section["blocks"]]
    return [[picture for block in blocks for picture in _block_pictures(block)]]


def _check_picture(asset, uri):
    """HTML에 들어간 그림을 모델이 가리킨 파일(`screen_file`)과 비교한다."""
    prefix = f"data:{MIME_TYPES[asset.suffix]};base64,"
    same = uri.startswith(prefix) and base64.b64decode(uri[len(prefix):], validate=True) == screen_file(asset).read_bytes()
    facts.equal("HTML picture " + asset.name, True, same)


def _cell_lines(text):
    return [facts.compact(line) for line in text.split("\n") if line.strip()]


def _compare_html_row(where, row, observed):
    """HTML 표의 한 행을 셀의 줄마다 대조한다."""
    facts.equal(where + " columns", len(row), len(observed))
    for number, (want, got) in enumerate(zip(row, observed, strict=True), 1):
        facts.equal(f"{where} col {number}", _cell_lines(want), _cell_lines(got))


def _check_html(want, got, pictures, base, source, charts, where, slides):
    facts.compare_list(where, want["text"], got["text"])
    facts.equal(where + " tables", len(want["tables"]), len(got["tables"]))
    for index, (rows, observed) in enumerate(zip(want["tables"], got["tables"], strict=True), 1):
        facts.equal(f"{where} table {index} rows", len(rows), len(observed))
        for number, (row, cells) in enumerate(zip(rows, observed, strict=True), 1):
            _compare_html_row(f"{where} table {index} row {number}", row, cells)
    if slides:
        facts.equal(where + " notes", facts.compact(want["notes"]), facts.compact(got.get("notes") or ""))
    shown = [picture for picture in pictures if not picture["decorative"]]
    facts.equal(where + " images", len(shown), len(got["images"]))
    facts.equal(where + " visuals", want["visuals"], [p["visual"] for p in shown if p["visual"]])
    for picture, uri in zip(shown, got["images"], strict=True):
        asset, key = base / picture["src"], picture["visual"]
        if key:
            facts.visual(asset, source["visuals"][key], uri, charts.get(key))
        else:
            _check_picture(asset, uri)


def _docx_rows(table):
    """표를 행마다 읽는다. `row.cells`는 병합한 셀을 덮은 열의 수만큼 되풀이하므로 쓰지 않는다."""
    return [[_Cell(tc, table).text for tc in row._tr.tc_lst] for row in table.rows]


def _check_docx(path, want, images):
    doc = Document(path)
    if doc.element.xpath(".//w:vanish|.//w:webHidden"):
        raise ValueError("DOCX hidden text")
    paragraphs, tables = body_content(doc)
    facts.compare_list("DOCX paragraph", want["text"], [p.text for p in paragraphs if p.text.strip()])
    facts.equal("DOCX tables", len(want["tables"]), len(tables))
    for index, (rows, table) in enumerate(zip(want["tables"], tables, strict=True), 1):
        facts.compare_rows(f"DOCX table {index}", rows, _docx_rows(table))
    pictures = [doc.part.related_parts[blip.get(qn("r:embed"))].blob for blip in doc.element.xpath(".//a:blip")]
    facts.equal("DOCX pictures", True, images == pictures)


def _check_pptx(path, pages, blobs):
    deck = Presentation(path)
    facts.equal("PPTX pages", len(pages), len(deck.slides))
    for number, (slide, want, images) in enumerate(zip(deck.slides, pages, blobs, strict=True), 1):
        where = f"PPTX slide {number}"
        if slide._element.get("show") in ("0", "false") or slide._element.xpath('.//*[@hidden="1" or @hidden="true"]'):
            raise ValueError(where + " hidden")
        texts = [s.text_frame.text for s in slide.shapes if s.has_text_frame and s.text_frame.text]
        facts.compare_list(where, want["text"], texts)
        tables = facts.office_tables(s.table for s in slide.shapes if s.has_table)
        facts.equal(where + " table count", len(want["tables"]), len(tables))
        for index, (rows, observed) in enumerate(zip(want["tables"], tables, strict=True), 1):
            # python-pptx는 문단 안의 줄바꿈을 수직 탭으로 돌려준다.
            lines = [[cell.replace("\v", "\n") for cell in row] for row in observed]
            facts.compare_rows(f"{where} table {index}", rows, lines)
        pictures = [s.image.blob for s in slide.shapes if s.shape_type == MSO_SHAPE_TYPE.PICTURE]
        facts.equal(where + " pictures", True, images == pictures)
        notes = slide.notes_slide.notes_text_frame.text
        facts.equal(where + " notes", facts.compact(want["notes"]), facts.compact(notes))


def verify(raw: str, charts: dict, html: Path, slides: bool) -> str:
    """세 파일을 원자료와 대조하고 근거를 `assets/report.facts.json`에 남긴다.

    Args:
        raw: facts.json 원문.
        charts: Rust가 원자료의 차트 스펙으로 다시 만든 SVG.
        html: 결과 폴더의 `report.html`.
        slides: 슬라이드 모델이면 참, 문서 모델이면 거짓.

    Raises:
        ValueError: 원자료의 값이 비었거나 어느 파일이 원자료와 다를 때.
        KeyError: 원자료에 필요한 키나 계산이 없을 때.
    """
    source = json.loads(raw, parse_float=Decimal)
    if not source["origin"].strip():
        raise ValueError("facts.json origin missing")
    items = source["slides" if slides else "report"]
    values = facts.resolve(source)
    pages = [_expected_page(source, item, values, number) for number, item in enumerate(items, 1)]
    for kind in ("tables", "visuals"):
        used = sorted(key for item in items for key in item[kind])
        facts.equal(f"facts.json {kind} coverage", sorted(source[kind]), used)
    _check_bands(html)
    dom = _read_html(html)
    pictures = _model_pictures(html, slides)
    facts.equal("HTML pages", len(pages), len(dom))
    facts.equal("Office pages", len(pages), len(pictures))
    for number, (want, got, placed) in enumerate(zip(pages, dom, pictures, strict=True), 1):
        _check_html(want, got, placed, html.parent, source, charts, f"HTML {number}", slides)
    blobs = [[office_file(html.parent / picture["src"]).read_bytes() for picture in page] for page in pictures]
    if slides:
        _check_pptx(html.with_suffix(".pptx"), pages, blobs)
    else:
        _check_docx(html.with_suffix(".docx"), pages[0], blobs[0])
    positions = facts.pdf(html, pages, slides, fragments=None)
    record = html.parent / "assets" / (html.stem + ".facts.json")
    # 원문 JSON을 그대로 넣어 다시 대조할 때 같은 십진수 표기를 쓴다.
    evidence = json.dumps({"pages": pages, "pdf": positions}, ensure_ascii=False, indent=2)
    record.write_text('{"source": ' + raw + "," + evidence[1:], encoding="utf-8")
    return f"compose HTML/PDF/Office verified: {record}"
