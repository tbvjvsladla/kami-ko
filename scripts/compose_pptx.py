"""`compose`의 슬라이드 모델을 편집 가능한 PPTX로 쓴다.

모델은 Rust가 값을 검증하고 생략값을 채운 `scene.json`이다. 표의 선 굵기(`border_pt`)만 pt이고 나머지 길이는 px이다.
셀의 굵기·색의 `null`은 머리행이나 본문의 값을 물려받는다는 뜻이다.
"""
import datetime as dt
from pathlib import Path

from pptx import Presentation
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
from pptx.oxml.xmlchemy import OxmlElement
from pptx.util import Emu, Pt

from compose_images import office_file

FONT = "Pretendard"
EMU_PER_PX = 9525
PT_PER_PX = 0.75
TABLE_LINE_HEIGHT = 1.3
NOTES_SIZE_PT = 11
BLANK_LAYOUT = 6
TEXT_COLOR = "141413"
SHAPES = {
    "rect": MSO_SHAPE.RECTANGLE,
    "round_rect": MSO_SHAPE.ROUNDED_RECTANGLE,
    "ellipse": MSO_SHAPE.OVAL,
    "right_arrow": MSO_SHAPE.RIGHT_ARROW,
}
ALIGNMENTS = {"left": PP_ALIGN.LEFT, "center": PP_ALIGN.CENTER, "right": PP_ALIGN.RIGHT}
ANCHORS = {"top": MSO_ANCHOR.TOP, "middle": MSO_ANCHOR.MIDDLE, "bottom": MSO_ANCHOR.BOTTOM}


def _px(value):
    return Emu(round(value * EMU_PER_PX))


def _frame(element):
    return [_px(element[key]) for key in ("x", "y", "w", "h")]


def _format_run(run, lang, size_pt):
    """동아시아 글꼴까지 지정해 Office 테마 글꼴로 바뀌지 않게 한다."""
    run.font.name = FONT
    run.font.size = Pt(size_pt)
    properties = run._r.get_or_add_rPr()
    properties.set("lang", lang)
    for script in ("a:ea", "a:cs"):
        font = OxmlElement(script)
        font.set("typeface", FONT)
        properties.append(font)


def _fill_text(frame, text, lang, *, size_px, color, bold, align, line_height):
    """한 문단에 글을 넣는다. 조각에 적은 굵기와 색이 인자보다 우선한다."""
    paragraph = frame.paragraphs[0]
    paragraph.alignment = ALIGNMENTS[align]
    paragraph.line_spacing = Pt(size_px * PT_PER_PX * line_height)
    for piece in text:
        for index, line in enumerate(piece["text"].split("\n")):
            if index:
                paragraph.add_line_break()
            if not line:
                continue
            run = paragraph.add_run()
            run.text = line
            run.font.bold = bold if piece["bold"] is None else piece["bold"]
            run.font.color.rgb = RGBColor.from_string(piece["color"] or color)
            _format_run(run, lang, size_px * PT_PER_PX)


def _add_text(slide, element, _base, lang):
    frame = slide.shapes.add_textbox(*_frame(element)).text_frame
    frame.word_wrap = True
    frame.margin_left = frame.margin_right = frame.margin_top = frame.margin_bottom = 0
    frame.vertical_anchor = ANCHORS[element["valign"]]
    _fill_text(
        frame,
        element["text"],
        lang,
        size_px=element["size_px"],
        color=element["color"],
        bold=element["bold"],
        align=element["align"],
        line_height=element["line_height"],
    )


def _add_shape(slide, element, _base, _lang):
    shape = slide.shapes.add_shape(SHAPES[element["shape"]], *_frame(element))
    shape.shadow.inherit = False
    if element["radius_px"] is not None:
        shape.adjustments[0] = element["radius_px"] / min(element["w"], element["h"])
    if element["fill"]:
        shape.fill.solid()
        shape.fill.fore_color.rgb = RGBColor.from_string(element["fill"])
    else:
        shape.fill.background()
    if element["stroke"]:
        shape.line.color.rgb = RGBColor.from_string(element["stroke"])
        shape.line.width = Pt(element["stroke_px"] * PT_PER_PX)
    else:
        shape.line.fill.background()


def _add_borders(cell, color, width_pt):
    properties = cell._tc.get_or_add_tcPr()
    for edge in ("a:lnL", "a:lnR", "a:lnT", "a:lnB"):
        line = OxmlElement(edge)
        if width_pt:
            line.set("w", str(int(Pt(width_pt))))
            fill = OxmlElement("a:solidFill")
            value = OxmlElement("a:srgbClr")
            value.set("val", color)
            fill.append(value)
        else:
            fill = OxmlElement("a:noFill")
        line.append(fill)
        properties.append(line)


def _fill_cell(cell, value, element, lang, *, header):
    cell.margin_left = cell.margin_right = Pt(6)
    cell.margin_top = cell.margin_bottom = Pt(3)
    cell.vertical_anchor = ANCHORS[value["valign"]]
    # 스키마에서 셀의 선은 배경보다 앞에 온다.
    _add_borders(cell, element["border_color"], element["border_pt"])
    fill = value["fill"] or (element["header_fill"] if header else None)
    if fill:
        cell.fill.solid()
        cell.fill.fore_color.rgb = RGBColor.from_string(fill)
    else:
        cell.fill.background()
    _fill_text(
        cell.text_frame,
        value["text"],
        lang,
        size_px=element["size_px"],
        color=value["color"] or (element["header_color"] if header else None) or TEXT_COLOR,
        bold=header if value["bold"] is None else value["bold"],
        align=value["align"],
        line_height=TABLE_LINE_HEIGHT,
    )


def _add_table(slide, element, _base, lang):
    rows = element["rows"]
    table = slide.shapes.add_table(len(rows), len(rows[0]), *_frame(element)).table
    table.first_row = table.horz_banding = False
    for column, width in zip(table.columns, element["columns"], strict=True):
        column.width = _px(width)
    for index, (row, values) in enumerate(zip(table.rows, rows, strict=True)):
        row.height = _px(element["row_heights"][index])
        for cell, value in zip(row.cells, values, strict=True):
            _fill_cell(cell, value, element, lang, header=index < element["header_rows"])


def _add_picture(slide, element, base, _lang):
    picture = slide.shapes.add_picture(str(office_file(base / element["src"])), *_frame(element))
    picture._element.nvPicPr.cNvPr.set("descr", element["alt"])


WRITERS = {"text": _add_text, "shape": _add_shape, "table": _add_table, "picture": _add_picture}


def _add_notes(slide, notes, lang):
    frame = slide.notes_slide.notes_text_frame
    frame.text = notes
    for paragraph in frame.paragraphs:
        for run in paragraph.runs:
            _format_run(run, lang, NOTES_SIZE_PT)


def write(model: dict, base: Path, target: Path) -> dict:
    """PPTX를 저장하고 만든 요소의 수를 돌려준다.

    Args:
        model: `scene.json`의 내용.
        base: 모델의 그림 경로가 기준으로 삼는 결과 폴더.
        target: 저장할 PPTX 경로.
    """
    lang = "en-US" if model["lang"] == "en" else "ko-KR"
    deck = Presentation()
    deck.slide_width, deck.slide_height = _px(model["width"]), _px(model["height"])
    properties = deck.core_properties
    properties.title = model["title"]
    properties.author = properties.last_modified_by = model["author"]
    properties.created = properties.modified = dt.datetime.now(dt.UTC)
    counts = dict.fromkeys(WRITERS, 0)
    for page in model["pages"]:
        slide = deck.slides.add_slide(deck.slide_layouts[BLANK_LAYOUT])
        slide.background.fill.solid()
        slide.background.fill.fore_color.rgb = RGBColor.from_string(model["background"])
        for element in page["elements"]:
            WRITERS[element["type"]](slide, element, base, lang)
            counts[element["type"]] += 1
        _add_notes(slide, page["notes"], lang)
    deck.save(target)
    return {
        "pptx": str(target),
        "slides": len(deck.slides),
        "texts": counts["text"],
        "shapes": counts["shape"],
        "tables": counts["table"],
        "pictures": counts["picture"],
    }
