"""`--docx-marks`: form-spec의 표지 부제, 추가 정보와 바닥글을 DOCX에 글자로 넣고 확인한다.

부제와 추가 정보는 원자료의 본문이 아니므로 전용 문단 스타일로 구별한다. 원자료 대조는 이 스타일의
문단을 본문에서 빼는 대신 같은 결과의 HTML 표지와 비교한다.
"""
from docx.enum.style import WD_STYLE_TYPE
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.shared import Mm, Pt, RGBColor
from lxml import html

import compose_docx
from docx_content import body_content

STYLE = "Kami Cover Extra"
SUBTITLE_STYLE = "Kami Cover Subtitle"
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


def _add_subtitle(doc, subtitle):
    title = next((paragraph for paragraph in doc.paragraphs if paragraph.style.name == "Title"), None)
    if title is None:
        raise ValueError("DOCX에 부제를 넣을 제목 문단이 없습니다")
    style = doc.styles.add_style(SUBTITLE_STYLE, WD_STYLE_TYPE.PARAGRAPH)
    style.base_style = doc.styles["Normal"]
    style.font.size = Pt(12)
    style.font.color.rgb = RGBColor.from_string(compose_docx.BAND_COLOR)
    style.paragraph_format.alignment = WD_ALIGN_PARAGRAPH.CENTER
    style.paragraph_format.space_after = Pt(6)
    title._p.addnext(doc.add_paragraph(subtitle, style)._p)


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
        marks: `subtitle`, `cover_lines`(글의 배열)와 `footer`(`left`·`center`·`right`).
    """
    if marks["cover_lines"]:
        _add_cover_lines(doc, marks["cover_lines"])
    subtitle = _one_line(marks["subtitle"])
    if subtitle:
        # 추가 정보는 제목부터 이어진 표지 문단 뒤에 놓이므로 부제를 그 뒤에 끼운다.
        _add_subtitle(doc, subtitle)
    if any(marks["footer"].values()):
        _add_footers(doc, marks["footer"])


def body(doc) -> list:
    """부제와 추가 정보를 뺀 본문 문단을 돌려준다."""
    return [paragraph for paragraph in body_content(doc)[0] if paragraph.style.name not in (STYLE, SUBTITLE_STYLE)]


def check(doc, page) -> None:
    """부제나 추가 정보가 있으면 HTML 표지의 것과 같은지 확인한다.

    Args:
        doc: python-docx 문서.
        page: 같은 렌더의 HTML 경로.

    Raises:
        ValueError: DOCX의 부제나 추가 정보가 HTML 표지와 다를 때.
    """
    found = {
        style: [paragraph.text for paragraph in doc.paragraphs if paragraph.style.name == style]
        for style in (SUBTITLE_STYLE, STYLE)
    }
    if not any(found.values()):
        return
    tree = html.fromstring(page.read_bytes(), parser=html.HTMLParser(huge_tree=True, encoding="utf-8"))
    for style, name in ((SUBTITLE_STYLE, "cover-sub"), (STYLE, "cover-extra")):
        shown = [_one_line(text) for text in tree.xpath(f"//section[@class='cover']//*[@class='{name}']//text()")]
        if found[style] != shown:
            raise ValueError(f"DOCX cover line: expected {shown!r}, observed {found[style]!r}")
