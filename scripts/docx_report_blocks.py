"""장문의 전용 블록을 DOCX에 그린다. 표지 문단은 `report_blocks.rs`가 넣는다.

터미널 창은 두 행짜리 배치용 표다. 문단에 바탕색을 칠하면 Word의 PDF에서 줄 사이에 가는 선이 보인다.
전용 표 스타일로 편집 가능한 표와 구별하고, 창 안의 글은 본문 문단으로 다룬다.
"""
from docx.enum.style import WD_STYLE_TYPE
from docx.enum.table import WD_CELL_VERTICAL_ALIGNMENT
from docx.enum.text import WD_LINE_SPACING
from docx.oxml import OxmlElement, parse_xml
from docx.oxml.ns import qn
from docx.shared import Emu, Pt, RGBColor
from docx.table import Table

from docx_content import TERMINAL_STYLE

CODE_STYLE = "Source Code"
# HTML 창의 기본색과 같다(`report_blocks.rs`의 `TERMINAL_CSS`).
WINDOW_COLOR = "141413"
BAR_COLOR = "3D3D3A"
TEXT_COLOR = "FAF9F5"
COMMENT_COLOR = "B8B7B0"
BUTTON_COLORS = ("E8E6DC", "B8B7B0", "6B6A64")
CODE_SIZE_PT = 9
CODE_LINE_PT = 13.5
BAR_PADDING_PT = {"top": 5, "left": 12, "bottom": 5, "right": 12}
CODE_PADDING_PT = {"top": 9, "left": 12, "bottom": 9, "right": 12}
WINDOW_GAP_PT = 10
BUTTON_PT = 7
BUTTON_STEP_PT = 11
BUTTONS_WIDTH_PT = 40


def place_page_breaks(doc) -> None:
    """목차 앞 블록의 앞뒤 표지를 쪽 나눔으로 바꾼다. 가로 구역을 만들기 전에 부른다."""
    for paragraph in doc.paragraphs:
        marker = paragraph.text.strip()
        if marker not in ("KAMI_BEFORE_TOC_BEGIN", "KAMI_BEFORE_TOC_END"):
            continue
        following = paragraph._p.getnext()
        text = "".join(node.text or "" for node in following.iter(qn("w:t"))).strip()
        if following.tag == qn("w:sectPr") or text == "KAMI_SECTION_LANDSCAPE_BEGIN":
            # 문서의 끝이거나 구역이 쪽을 나눈다. 여기서 또 나누면 빈 쪽이 생긴다.
            paragraph._p.getparent().remove(paragraph._p)
            continue
        paragraph.clear()
        paragraph.paragraph_format.page_break_before = True
        _set_height(paragraph, 1)


def _set_height(paragraph, points):
    layout = paragraph.paragraph_format
    layout.space_before = layout.space_after = Pt(0)
    layout.line_spacing_rule = WD_LINE_SPACING.EXACTLY
    layout.line_spacing = Pt(points)


def take_fixed_tables(doc) -> list:
    """열 너비 블록의 표를 찾고 표지를 지운다.

    쪽 나눔과 가로 구역은 바로 다음 문단을 보고 정하므로 그보다 먼저 부른다.
    """
    tables = []
    is_inside = False
    for element in list(doc.element.body):
        text = "".join(node.text or "" for node in element.iter(qn("w:t"))) if element.tag == qn("w:p") else ""
        if text in ("KAMI_FIXED_COLUMNS_BEGIN", "KAMI_FIXED_COLUMNS_END"):
            is_inside = text == "KAMI_FIXED_COLUMNS_BEGIN"
            neighbours = (element.getprevious(), element.getnext())
            if all(node is not None and node.tag == qn("w:tbl") for node in neighbours):
                # Word는 사이에 문단이 없는 두 표를 하나로 합친다.
                for child in list(element):
                    element.remove(child)
            else:
                element.getparent().remove(element)
        elif is_inside and element.tag == qn("w:tbl"):
            tables.append(element)
    return tables


def fix_columns(doc, tables) -> None:
    """표를 원고의 비율대로 본문 너비에 고정한다. 그러지 않으면 Word가 글 길이에 맞춰 빈 열을 줄인다."""
    for table in tables:
        _fix_table(doc, Table(table, doc))


def _fix_table(doc, table):
    table.autofit = False
    columns = table._tbl.tblGrid.gridCol_lst
    body_width = _body_width(doc, table)
    scale = body_width / sum(column.w for column in columns)
    for column in columns:
        column.w = Emu(round(column.w * scale))
    for width in table._tbl.xpath("./w:tblPr/w:tblW"):
        width.set(qn("w:w"), str(body_width.twips))
        width.set(qn("w:type"), "dxa")
    for row in table._tbl.tr_lst:
        for cell in row.tc_lst:
            start = cell.grid_offset
            cell.width = Emu(sum(column.w for column in columns[start : start + cell.grid_span]))


def draw_terminals(doc) -> None:
    """터미널 블록의 표지 사이에 있는 문단을 창 모양으로 바꾼다."""
    bar = None
    title, codes = "", []
    for paragraph in doc.paragraphs:
        is_code = paragraph.style.name == CODE_STYLE
        marker = "" if is_code else paragraph.text.strip()
        if marker == "KAMI_TERMINAL_BEGIN":
            bar, title, codes = paragraph, "", []
        elif bar is None:
            continue
        elif is_code:
            codes.append(paragraph)
        else:
            if marker == "KAMI_TERMINAL_END":
                _draw_window(doc, bar, title, codes)
                # Word는 사이에 문단이 없는 두 표를 하나로 합친다.
                paragraph.clear()
                _set_height(paragraph, WINDOW_GAP_PT)
                bar = None
            else:
                title += paragraph.text
                paragraph._p.getparent().remove(paragraph._p)


def _draw_window(doc, bar, title, codes):
    if TERMINAL_STYLE not in doc.styles:
        doc.styles.add_style(TERMINAL_STYLE, WD_STYLE_TYPE.TABLE)
    table = doc.add_table(2, 1, style=TERMINAL_STYLE)
    bar._p.addprevious(table._tbl)
    # 고정 배치가 아니면 Word가 긴 명령에 맞춰 표를 종이 밖까지 넓힌다.
    table.autofit = False
    # 백분율 너비는 Word가 안쪽 여백만큼 더 넓게 그린다.
    body_width = _body_width(doc, table)
    for width in table._tbl.xpath("./w:tblPr/w:tblW | ./w:tblGrid/w:gridCol | ./w:tr/w:tc/w:tcPr/w:tcW"):
        width.set(qn("w:w"), str(body_width.twips))
        if width.tag != qn("w:gridCol"):
            width.set(qn("w:type"), "dxa")
    bar_cell, code_cell = (row.cells[0] for row in table.rows)
    _format_cell(bar_cell, BAR_COLOR, BAR_PADDING_PT)
    _format_cell(code_cell, WINDOW_COLOR, CODE_PADDING_PT)

    bar.clear()
    bar.style = doc.styles["Normal"]
    bar.paragraph_format.keep_with_next = True
    bar.paragraph_format.space_after = Pt(0)
    bar.paragraph_format.line_spacing = 1.0
    _add_buttons(doc, bar)
    _add_run(bar, title, TEXT_COLOR)
    # 제목이 없으면 문단 기호의 크기가 줄의 높이를 정한다.
    mark = OxmlElement("w:rPr")
    size = OxmlElement("w:sz")
    size.set(qn("w:val"), str(CODE_SIZE_PT * 2))
    mark.append(size)
    bar._p.get_or_add_pPr().append(mark)
    _fill_cell(bar_cell, [bar])
    for index, paragraph in enumerate(codes):
        _color_code(paragraph)
        _set_height(paragraph, CODE_LINE_PT)
        if index:
            paragraph.paragraph_format.space_before = Pt(CODE_LINE_PT)
    _fill_cell(code_cell, codes)


def _body_width(doc, table):
    """표가 놓인 구역의 본문 너비. 구역의 설정은 그 구역의 마지막 문단에 있다."""
    sections = {section._sectPr: section for section in doc.sections}
    for element in table._tbl.itersiblings():
        for properties in element.iter(qn("w:sectPr")):
            section = sections[properties]
            return Emu(section.page_width - section.left_margin - section.right_margin)
    raise ValueError("DOCX 구역 설정이 없습니다")


def _format_cell(cell, fill, padding_pt):
    properties = cell._tc.get_or_add_tcPr()
    shading = OxmlElement("w:shd")
    for name, value in (("val", "clear"), ("color", "auto"), ("fill", fill)):
        shading.set(qn("w:" + name), value)
    margins = OxmlElement("w:tcMar")
    for edge, points in padding_pt.items():
        margin = OxmlElement("w:" + edge)
        margin.set(qn("w:w"), str(points * 20))
        margin.set(qn("w:type"), "dxa")
        margins.append(margin)
    properties.append(shading)
    properties.append(margins)
    cell.vertical_alignment = WD_CELL_VERTICAL_ALIGNMENT.CENTER


def _fill_cell(cell, paragraphs):
    """빈 셀의 문단을 본문에 있던 문단으로 바꾼다."""
    placeholder = cell.paragraphs[0]._p
    for paragraph in paragraphs:
        placeholder.addprevious(paragraph._p)
    cell._tc.remove(placeholder)


def _add_run(paragraph, text, color):
    run = paragraph.add_run(text)
    run.font.size = Pt(CODE_SIZE_PT)
    run.font.color.rgb = RGBColor.from_string(color)
    return run


def _color_code(paragraph):
    lines = paragraph.text.split("\n")
    paragraph.clear()
    for index, line in enumerate(lines):
        color = COMMENT_COLOR if line.lstrip().startswith("#") else TEXT_COLOR
        run = _add_run(paragraph, "", color)
        if index:
            run.add_break()
        run.add_text(line)


def _add_buttons(doc, paragraph):
    """단추 세 개를 도형으로 넣는다. 글자나 그림 파일이 아니어서 본문 대조에 들어가지 않는다."""
    number = 1 + max((int(value) for value in doc.element.xpath(".//wp:docPr/@id")), default=0)
    width, height = int(Pt(BUTTONS_WIDTH_PT)), int(Pt(BUTTON_PT))
    circles = "".join(
        f'<wps:wsp><wps:cNvPr id="{number + index + 1}" name="Button {index + 1}"/><wps:cNvSpPr/>'
        f'<wps:spPr><a:xfrm><a:off x="{int(Pt(BUTTON_STEP_PT)) * index}" y="0"/><a:ext cx="{height}" cy="{height}"/></a:xfrm>'
        f'<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill>'
        "<a:ln><a:noFill/></a:ln></wps:spPr><wps:bodyPr/></wps:wsp>"
        for index, color in enumerate(BUTTON_COLORS)
    )
    drawing = parse_xml(
        '<w:drawing xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
        ' xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"'
        ' xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"'
        ' xmlns:wpg="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup"'
        ' xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">'
        f'<wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{width}" cy="{height}"/>'
        f'<wp:docPr id="{number}" name="Terminal buttons"/><wp:cNvGraphicFramePr/>'
        '<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingGroup">'
        f'<wpg:wgp><wpg:cNvGrpSpPr/><wpg:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/>'
        f'<a:chOff x="0" y="0"/><a:chExt cx="{width}" cy="{height}"/></a:xfrm></wpg:grpSpPr>{circles}</wpg:wgp>'
        "</a:graphicData></a:graphic></wp:inline></w:drawing>"
    )
    paragraph.add_run()._r.append(drawing)
