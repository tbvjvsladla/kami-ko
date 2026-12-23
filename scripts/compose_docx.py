"""`compose`의 문서 모델을 편집 가능한 DOCX로 쓴다.

모델은 Rust가 값을 검증하고 생략값을 채운 `document.json`이다.
글자 크기·굵기·색의 `null`은 스타일이나 머리행의 값을 물려받는다는 뜻이다.
"""
import datetime as dt
from pathlib import Path
import re

from docx import Document
from docx.enum.section import WD_ORIENT, WD_SECTION
from docx.enum.style import WD_STYLE_TYPE
from docx.enum.table import WD_CELL_VERTICAL_ALIGNMENT
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_LINE_SPACING, WD_TAB_ALIGNMENT
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.shared import Mm, Pt, RGBColor
from docx.table import Table

from compose_images import office_file

FONT = "Pretendard"
BAND_COLOR = "6B6A64"
BAND_SIZE_PT = 8.5
# 머리글·바닥글과 종이 끝의 간격. Word 기본값이며 여백이 좁으면 여백의 절반을 쓴다.
BAND_DISTANCE_MM = 12.7
TABLE_GAP_PT = 8
NO_LINE = {"val": "nil"}
PAGE_FIELDS = {"{page}": "PAGE", "{pages}": "NUMPAGES"}
# OOXML 스키마가 정한 셀 여백 요소의 순서.
MARGIN_EDGES = ("top", "left", "bottom", "right")
# 배너는 배치용 표다. 이 표 스타일로 편집 가능한 표와 구별한다.
BANNER_STYLE = "Kami Banner"
BANNER_MARGINS_PT = {"top": 11, "left": 14, "bottom": 11, "right": 14}
BANNER_LINE_HEIGHT = 1.0
BANNER_TITLE_GAP_PT = 3
STYLE_SIZES_PT = {"Title": 28, "Heading 1": 21, "Heading 2": 16, "Heading 3": 12}
ALIGNMENTS = {
    "left": WD_ALIGN_PARAGRAPH.LEFT,
    "center": WD_ALIGN_PARAGRAPH.CENTER,
    "right": WD_ALIGN_PARAGRAPH.RIGHT,
}
VERTICAL_ALIGNMENTS = {
    "top": WD_CELL_VERTICAL_ALIGNMENT.TOP,
    "middle": WD_CELL_VERTICAL_ALIGNMENT.CENTER,
    "bottom": WD_CELL_VERTICAL_ALIGNMENT.BOTTOM,
}


def _element(tag, **attributes):
    element = OxmlElement(tag)
    for name, value in attributes.items():
        element.set(qn("w:" + name), str(value))
    return element


def _set_fonts(properties):
    """동아시아 글꼴까지 지정해 Office 테마 글꼴로 바뀌지 않게 한다."""
    fonts = properties.get_or_add_rFonts()
    fonts.attrib.clear()
    for script in ("ascii", "hAnsi", "eastAsia", "cs"):
        fonts.set(qn("w:" + script), FONT)


def _shade(properties, fill, successors=()):
    """배경색을 OOXML 스키마가 정한 자리에 넣는다."""
    properties.insert_element_before(_element("w:shd", val="clear", color="auto", fill=fill), *successors)


def _add_runs(paragraph, text, *, size_pt=None, color=None, bold=None):
    """글 조각을 넣는다. 조각에 적은 굵기와 색이 인자보다 우선한다."""
    for piece in text:
        if not piece["text"]:
            continue
        run = paragraph.add_run(piece["text"])
        _set_fonts(run._r.get_or_add_rPr())
        run.bold = bold if piece["bold"] is None else piece["bold"]
        if size_pt:
            run.font.size = Pt(size_pt)
        if piece["color"] or color:
            run.font.color.rgb = RGBColor.from_string(piece["color"] or color)


def _add_text(doc, block, style):
    paragraph = doc.add_paragraph(style=style)
    paragraph.alignment = ALIGNMENTS[block["align"]]
    _add_runs(paragraph, block["text"], size_pt=block["size_pt"], color=block["color"])
    if block.get("fill"):
        _shade(paragraph._p.get_or_add_pPr(), block["fill"], ("w:tabs", "w:spacing", "w:ind", "w:jc", "w:rPr", "w:sectPr"))
    return paragraph


def _add_title(doc, block, _base):
    _add_text(doc, block, "Title")


def _add_heading(doc, block, _base):
    _add_text(doc, block, f"Heading {block['level']}")


def _add_paragraph(doc, block, _base):
    paragraph = _add_text(doc, block, "Normal")
    if block["space_before_pt"] is not None:
        paragraph.paragraph_format.space_before = Pt(block["space_before_pt"])
    if block["space_after_pt"] is not None:
        paragraph.paragraph_format.space_after = Pt(block["space_after_pt"])


def _new_numbering(doc, style):
    """스타일의 번호 모양을 쓰되 1부터 다시 세는 번호 묶음을 만든다."""
    numbering = doc.part.numbering_part.element
    inherited = numbering.num_having_numId(style.element.pPr.numPr.numId.val)
    number = numbering.add_num(inherited.abstractNumId.val)
    number.add_lvlOverride(ilvl=0).add_startOverride(1)
    return number.numId


def _add_list(doc, block, _base):
    kind = "List Number" if block["ordered"] else "List Bullet"
    numbers = {}
    for item in block["items"]:
        level = item["level"]
        style = doc.styles[f"{kind} {level + 1}" if level else kind]
        paragraph = doc.add_paragraph(style=style)
        _add_runs(paragraph, item["text"])
        if not block["ordered"]:
            continue
        # 상위 항목으로 돌아가면 하위 번호는 다시 1부터 센다.
        numbers = {depth: number for depth, number in numbers.items() if depth <= level}
        if level not in numbers:
            numbers[level] = _new_numbering(doc, style)
        properties = paragraph._p.get_or_add_pPr().get_or_add_numPr()
        properties.get_or_add_ilvl().val = 0
        properties.get_or_add_numId().val = numbers[level]


def _format_table(table, columns_mm, margins_pt, line):
    """표 전체의 선·여백·고정 너비를 정한다. `line`은 선의 속성이다."""
    table.autofit = False
    properties = table._tbl.tblPr
    width = properties.find(qn("w:tblW"))
    width.set(qn("w:type"), "dxa")
    width.set(qn("w:w"), str(sum(Mm(mm).twips for mm in columns_mm)))
    borders = _element("w:tblBorders")
    for edge in ("top", "left", "bottom", "right", "insideH", "insideV"):
        borders.append(_element("w:" + edge, **line))
    margins = _element("w:tblCellMar")
    for edge in MARGIN_EDGES:
        margins.append(_element("w:" + edge, w=round(margins_pt[edge] * 20), type="dxa"))
    layout = properties.find(qn("w:tblLayout"))
    layout.addprevious(borders)
    layout.addnext(margins)
    widths = [Mm(mm) for mm in columns_mm]
    for column, width in zip(table.columns, widths, strict=True):
        column.width = width
    for row in table.rows:
        for cell, width in zip(row.cells, widths, strict=True):
            cell.width = width


def _fill_cell(cell, value, block, *, header):
    fill = value["fill"] or (block["header_fill"] if header else None)
    if fill:
        _shade(cell._tc.get_or_add_tcPr(), fill)
    cell.vertical_alignment = VERTICAL_ALIGNMENTS[value["valign"]]
    paragraph = cell.paragraphs[0]
    paragraph.alignment = ALIGNMENTS[value["align"]]
    paragraph.paragraph_format.space_after = Pt(0)
    paragraph.paragraph_format.line_spacing = block["line_height"]
    _add_runs(
        paragraph,
        value["text"],
        size_pt=block["size_pt"],
        color=value["color"] or (block["header_color"] if header else None),
        bold=header if value["bold"] is None else value["bold"],
    )


def _add_gap(doc, points):
    """간격 문단을 넣는다. Word는 사이에 문단이 없는 두 표를 하나로 합치므로 표 뒤에는 늘 넣는다."""
    paragraph = doc.add_paragraph()
    paragraph.paragraph_format.space_after = Pt(0)
    paragraph.paragraph_format.line_spacing_rule = WD_LINE_SPACING.EXACTLY
    paragraph.paragraph_format.line_spacing = Pt(points)


def _fill_band(row, value, block):
    """행의 셀을 하나로 합쳐 띠를 만든다. 띠만 쪽 끝에 남지 않게 다음 행과 같은 쪽에 둔다."""
    cell = row.cells[0].merge(row.cells[-1])
    _fill_cell(cell, value, block, header=False)
    cell.paragraphs[0].paragraph_format.keep_with_next = True


def _add_table(doc, block, _base):
    rows = block["rows"]
    table = doc.add_table(len(rows), len(block["columns_mm"]))
    line = NO_LINE
    if block["border_pt"]:
        # 선 굵기의 단위는 1/8pt이고 Word가 그리는 가장 가는 선은 2다.
        size = max(2, round(block["border_pt"] * 8))
        line = {"val": "single", "sz": size, "space": 0, "color": block["border_color"]}
    _format_table(table, block["columns_mm"], block["cell_margins_pt"], line)
    for index, (row, values) in enumerate(zip(table.rows, rows, strict=True)):
        header = index < block["header_rows"]
        properties = row._tr.get_or_add_trPr()
        properties.append(_element("w:cantSplit"))
        if header:
            properties.append(_element("w:tblHeader"))
        if isinstance(values, dict):
            _fill_band(row, values["band"], block)
            continue
        for cell, value in zip(row.cells, values, strict=True):
            _fill_cell(cell, value, block, header=header)
    _add_gap(doc, TABLE_GAP_PT)


def _insert_picture(paragraph, picture, base):
    # Word는 줄 간격 배수를 글자처럼 놓인 그림의 높이에도 곱한다.
    paragraph.paragraph_format.line_spacing = 1.0
    shape = paragraph.add_run().add_picture(str(office_file(base / picture["src"])), width=Mm(picture["width_mm"]))
    shape._inline.docPr.set("descr", picture["alt"])


def _add_picture(doc, block, base):
    paragraph = doc.add_paragraph()
    paragraph.alignment = ALIGNMENTS[block["align"]]
    _insert_picture(paragraph, block, base)


def _fill_banner_logo(cell, logo, base):
    # 글과의 간격은 글 셀의 왼쪽 여백이 만든다.
    margins = _element("w:tcMar")
    margins.append(_element("w:right", w=0, type="dxa"))
    cell._tc.get_or_add_tcPr().append(margins)
    paragraph = cell.paragraphs[0]
    paragraph.paragraph_format.space_after = Pt(0)
    _insert_picture(paragraph, logo, base)


def _fill_banner_text(cell, block):
    title = cell.paragraphs[0]
    title.style = "Title"
    title.paragraph_format.line_spacing = BANNER_LINE_HEIGHT
    title.paragraph_format.space_after = Pt(0)
    _add_runs(title, block["text"], size_pt=block["size_pt"], color=block["color"])
    if block["subtitle"] is None:
        return
    title.paragraph_format.space_after = Pt(BANNER_TITLE_GAP_PT)
    subtitle = cell.add_paragraph(style="Normal")
    subtitle.paragraph_format.line_spacing = BANNER_LINE_HEIGHT
    subtitle.paragraph_format.space_after = Pt(0)
    _add_runs(subtitle, block["subtitle"], color=block["color"])


def _add_banner(doc, block, base):
    section = doc.sections[-1]
    columns_mm = [(section.page_width - section.left_margin - section.right_margin) / Mm(1)]
    logo = block["logo"]
    if logo:
        logo_mm = logo["width_mm"] + Pt(BANNER_MARGINS_PT["left"]) / Mm(1)
        columns_mm = [logo_mm, columns_mm[0] - logo_mm]
    if BANNER_STYLE not in doc.styles:
        doc.styles.add_style(BANNER_STYLE, WD_STYLE_TYPE.TABLE)
    table = doc.add_table(1, len(columns_mm), style=BANNER_STYLE)
    _format_table(table, columns_mm, BANNER_MARGINS_PT, NO_LINE)
    row = table.rows[0]
    row._tr.get_or_add_trPr().append(_element("w:cantSplit"))
    for cell in row.cells:
        _shade(cell._tc.get_or_add_tcPr(), block["fill"])
    if logo:
        _fill_banner_logo(row.cells[0], logo, base)
    _fill_banner_text(row.cells[-1], block)
    for cell in row.cells:
        cell.vertical_alignment = WD_CELL_VERTICAL_ALIGNMENT.CENTER
    _add_gap(doc, TABLE_GAP_PT)


def body_content(doc) -> tuple[list, list]:
    """본문 문단과 편집 가능한 표를 문서 순서로 돌려준다. 배너의 글은 본문 문단이다."""
    paragraphs, tables = [], []
    for item in doc.iter_inner_content():
        if not isinstance(item, Table):
            paragraphs.append(item)
        elif item.style.name == BANNER_STYLE:
            paragraphs += [paragraph for cell in item.rows[0].cells for paragraph in cell.paragraphs]
        else:
            tables.append(item)
    return paragraphs, tables


WRITERS = {
    "title": _add_title,
    "banner": _add_banner,
    "heading": _add_heading,
    "paragraph": _add_paragraph,
    "list": _add_list,
    "table": _add_table,
    "picture": _add_picture,
}


def _add_band_run(paragraph, *content):
    run = paragraph.add_run()
    for element in content:
        run._r.append(element)
    _set_fonts(run._r.get_or_add_rPr())
    run.font.size = Pt(BAND_SIZE_PT)
    run.font.color.rgb = RGBColor.from_string(BAND_COLOR)
    return run


def _add_field(paragraph, instruction):
    """쪽 번호 필드를 넣는다. 안의 `1`은 Office가 다시 계산하기 전의 표시값이다.

    `w:fldSimple`은 Word가 값을 다시 계산하면서 글자 크기와 색을 버리므로 쓰지 않는다.
    """
    code = _element("w:instrText")
    code.text = instruction
    _add_band_run(paragraph, _element("w:fldChar", fldCharType="begin"))
    _add_band_run(paragraph, code)
    _add_band_run(paragraph, _element("w:fldChar", fldCharType="separate"))
    _add_band_run(paragraph).text = "1"
    _add_band_run(paragraph, _element("w:fldChar", fldCharType="end"))


def fill_band(part, band, body_width, fields):
    """머리글이나 바닥글에 왼쪽·가운데·오른쪽 글을 넣는다. `fields`의 글자는 쪽 번호 필드로 바꾼다."""
    # 연결을 끊으면 빈 머리글·바닥글이 생겨 앞 구역의 것을 물려받지 않는다.
    part.is_linked_to_previous = False
    if not band:
        return
    paragraph = part.paragraphs[0]
    stops = paragraph.paragraph_format.tab_stops
    stops.add_tab_stop(int(body_width / 2), WD_TAB_ALIGNMENT.CENTER)
    stops.add_tab_stop(body_width, WD_TAB_ALIGNMENT.RIGHT)
    text = "\t".join(band[side] or "" for side in ("left", "center", "right")).rstrip("\t")
    for token in filter(None, re.split(r"(\{pages?\})", text)):
        if token in fields:
            _add_field(paragraph, fields[token])
        else:
            _add_band_run(paragraph).text = token


def _set_page(section, model):
    landscape = model["orientation"] == "landscape"
    section.orientation = WD_ORIENT.LANDSCAPE if landscape else WD_ORIENT.PORTRAIT
    section.page_width, section.page_height = (Mm(297), Mm(210)) if landscape else (Mm(210), Mm(297))
    margins = model["margins_mm"]
    section.top_margin, section.bottom_margin = Mm(margins["top"]), Mm(margins["bottom"])
    section.left_margin, section.right_margin = Mm(margins["left"]), Mm(margins["right"])
    section.header_distance = Mm(min(BAND_DISTANCE_MM, margins["top"] / 2))
    section.footer_distance = Mm(min(BAND_DISTANCE_MM, margins["bottom"] / 2))
    body_width = section.page_width - section.left_margin - section.right_margin
    fill_band(section.header, model["header"], body_width, PAGE_FIELDS)
    fill_band(section.footer, model["footer"], body_width, PAGE_FIELDS)


def _start_section(doc):
    """새 쪽에서 시작하는 구역을 연다."""
    doc.add_section(WD_SECTION.NEW_PAGE)
    # python-docx는 구역 경계를 빈 문단에 둔다. 앞 구역이 쪽을 꽉 채우면 그 문단이
    # 빈 쪽을 만들므로 경계를 앞 문단으로 옮긴다. 표 뒤에는 늘 간격 문단이 있다.
    boundary = doc.paragraphs[-1]._p
    boundary.getprevious().get_or_add_pPr().append(boundary.pPr.sectPr)
    boundary.getparent().remove(boundary)


def _set_styles(doc, style, lang):
    for properties in doc.styles.element.iter(qn("w:rPr")):
        _set_fonts(properties)
    for language in doc.styles.element.iter(qn("w:lang")):
        language.set(qn("w:val"), lang)
        language.set(qn("w:eastAsia"), lang)
    normal = doc.styles["Normal"]
    normal.font.size = Pt(style["size_pt"])
    normal.font.color.rgb = RGBColor.from_string(style["color"])
    normal.paragraph_format.line_spacing = style["line_height"]
    normal.paragraph_format.space_after = Pt(7)
    for name, size in STYLE_SIZES_PT.items():
        heading = doc.styles[name]
        heading.font.size = Pt(size)
        heading.font.bold = True
        heading.font.color.rgb = RGBColor.from_string(style["heading_color"])
        heading.paragraph_format.keep_with_next = True
    title = doc.styles["Title"].element.pPr
    title.remove(title.find(qn("w:pBdr")))
    for name in ("Header", "Footer"):
        doc.styles[name].paragraph_format.tab_stops.clear_all()


def _set_properties(doc, model):
    properties = doc.core_properties
    properties.title = model["title"]
    properties.author = properties.last_modified_by = model["author"]
    properties.comments = ""
    properties.created = properties.modified = dt.datetime.now(dt.UTC)
    # 14 이하면 Word가 호환 모드로 열고 표를 셀 여백만큼 왼쪽으로 내민다.
    for setting in doc.settings.element.iter(qn("w:compatSetting")):
        if setting.get(qn("w:name")) == "compatibilityMode":
            setting.set(qn("w:val"), "15")


def write(model: dict, base: Path, target: Path) -> dict:
    """DOCX를 저장하고 만든 요소의 수를 돌려준다.

    Args:
        model: `document.json`의 내용.
        base: 모델의 그림 경로가 기준으로 삼는 결과 폴더.
        target: 저장할 DOCX 경로.
    """
    doc = Document()
    _set_properties(doc, model)
    _set_styles(doc, model["style"], "en-US" if model["lang"] == "en" else "ko-KR")
    for index, section in enumerate(model["sections"]):
        if index:
            _start_section(doc)
        _set_page(doc.sections[-1], section)
        for block in section["blocks"]:
            WRITERS[block["type"]](doc, block, base)
    doc.save(target)
    paragraphs, tables = body_content(doc)
    return {
        "docx": str(target),
        "sections": len(doc.sections),
        "paragraphs": sum(1 for paragraph in paragraphs if paragraph.text.strip()),
        "tables": len(tables),
        "pictures": len(doc.inline_shapes),
    }
