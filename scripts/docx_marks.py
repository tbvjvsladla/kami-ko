"""`--docx-marks`: form-spec의 표지 추가 정보와 바닥글을 DOCX에 글자로 넣고 확인한다.

추가 정보는 원자료의 본문이 아니므로 전용 문단 스타일로 구별한다. 원자료 대조는 이 스타일의
문단을 본문에서 빼는 대신 같은 결과의 HTML 표지와 비교한다.
"""
from docx.enum.style import WD_STYLE_TYPE
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.shared import Mm, Pt, RGBColor
from lxml import html

import compose_docx
import docx_report_blocks

STYLE = "Kami Cover Extra"
# Pandoc이 원고의 메타데이터로 만드는 표지 문단의 스타일.
FRONT_STYLES = ("Title", "Subtitle", "Author", "Date")


def _one_line(text):
    return " ".join((text or "").split())


def _add_cover_lines(doc, lines):
    style = doc.styles.add_style(STYLE, WD_STYLE_TYPE.PARAGRAPH)
    style.base_style = doc.styles["Normal"]
    style.font.size = Pt(9.5)
    style.font.color.rgb = RGBColor.from_string(compose_docx.BAND_COLOR)
    style.paragraph_format.alignment = WD_ALIGN_PARAGRAPH.CENTER
    style.paragraph_format.space_after = Pt(2)
    front = None
    for paragraph in doc.paragraphs:
        if paragraph.style.name not in FRONT_STYLES:
            break
        front = paragraph._p
    if front is None:
        raise ValueError("DOCX에 추가 정보를 넣을 제목 문단이 없습니다")
    for line in lines:
        paragraph = doc.add_paragraph(_one_line(line), style)._p
        front.addnext(paragraph)
        front = paragraph


def _add_footers(doc, footer):
    band = {side: _one_line(text) for side, text in footer.items()}
    for section in doc.sections:
        section.footer_distance = Mm(compose_docx.BAND_DISTANCE_MM)
        body_width = section.page_width - section.left_margin - section.right_margin
        # HTML의 바닥글은 `{page}`도 글자 그대로 보인다.
        compose_docx.fill_band(section.footer, band, body_width, fields={})
        paragraph = section.footer.paragraphs[0]
        paragraph.style = doc.styles["Normal"]
        paragraph.paragraph_format.space_after = Pt(0)


def write(doc, marks: dict) -> None:
    """용지 크기를 정한 문서에 표식을 넣는다.

    Args:
        doc: python-docx 문서.
        marks: `cover_lines`(글의 배열)와 `footer`(`left`·`center`·`right`).
    """
    if marks["cover_lines"]:
        _add_cover_lines(doc, marks["cover_lines"])
    if any(marks["footer"].values()):
        _add_footers(doc, marks["footer"])


def body(doc) -> list:
    """추가 정보를 뺀 본문 문단을 돌려준다."""
    return [paragraph for paragraph in docx_report_blocks.content(doc)[0] if paragraph.style.name != STYLE]


def check(doc, page) -> None:
    """추가 정보가 있으면 HTML 표지의 것과 같은지 확인한다.

    Args:
        doc: python-docx 문서.
        page: 같은 렌더의 HTML 경로.

    Raises:
        ValueError: DOCX의 추가 정보가 HTML 표지와 다를 때.
    """
    lines = [paragraph.text for paragraph in doc.paragraphs if paragraph.style.name == STYLE]
    if not lines:
        return
    tree = html.fromstring(page.read_bytes(), parser=html.HTMLParser(huge_tree=True, encoding="utf-8"))
    shown = [_one_line(text) for text in tree.xpath("//section[@class='cover']//div[@class='cover-extra']//text()")]
    if lines != shown:
        raise ValueError(f"DOCX cover line: expected {shown!r}, observed {lines!r}")
