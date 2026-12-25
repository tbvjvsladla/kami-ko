"""DOCX의 본문 글과 편집 가능한 표를 가려 읽는다.

배치용 표는 전용 표 스타일로 구별하고 그 안의 글은 본문 문단으로 다룬다.
"""
from docx.table import Table

# 두 이름은 `references/`의 `compose.md`와 `long-doc.md`에 공개한 값이므로 바꾸지 않는다.
BANNER_STYLE = "Kami Banner"
TERMINAL_STYLE = "Kami Terminal"
LAYOUT_STYLES = (BANNER_STYLE, TERMINAL_STYLE)


def body_content(doc) -> tuple[list, list]:
    """본문 문단과 편집 가능한 표를 문서 순서로 돌려준다. 배치용 표의 글은 본문 문단이다."""
    paragraphs, tables = [], []
    for item in doc.iter_inner_content():
        if not isinstance(item, Table):
            paragraphs.append(item)
        elif item.style is not None and item.style.name in LAYOUT_STYLES:
            paragraphs += [paragraph for row in item.rows for cell in row.cells for paragraph in cell.paragraphs]
        else:
            tables.append(item)
    return paragraphs, tables
