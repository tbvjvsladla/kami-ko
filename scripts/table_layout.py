"""Measure ordinary tables once for SVG pagination and editable Office cells."""
from base64 import b64decode
from html import escape
from io import BytesIO
from itertools import accumulate
from pathlib import Path
import re

from lxml import html
from PIL import Image, ImageFont


def total(row):
    return row[0].strip().casefold() in {"합계", "총계", "소계", "total", "subtotal", "grand total"}


def numeric_columns(rows, header_count=1):
    def number(value):
        return bool(re.match(r"^[+−–(₩$€-]*\s*\d", value.strip()))

    return [i > 0 and any(number(v) for v in column[header_count:])
            and all(number(v) or v.strip() in {"", "-", "—", "–", "N/A"} for v in column[header_count:])
            for i, column in enumerate(zip(*rows))]


# An amount, a date or a range, with a unit of up to three letters.
NUMBER = re.compile(r"[(±+-]?\d[\d.,:/~–%-]*[^\W\d_]{0,3}[).,]*")


def _pieces(word):
    """Split a word that does not fit after the marks that join paths, options and names."""
    if NUMBER.fullmatch(word.strip()):
        return [word]
    return re.findall(r"[^/\\_.,=:;-]*[/\\_.,=:;-]+|[^/\\_.,=:;-]+", word)


def wrap(value, font, available, *, soft=False):
    # Keep whitespace at the end of a wrapped word so inspection recovers the cell.
    lines = []
    for part in value.split("\n"):
        line = ""
        for word in re.findall(r"\S+\s*|\s+", part):
            if line and font.getlength(line + word) > available:
                lines.append(line)
                line = ""
            if font.getlength(line + word) <= available:
                line += word
                continue
            for piece in _pieces(word) if soft else [word]:
                if line and font.getlength(line + piece) > available:
                    lines.append(line)
                    line = ""
                if font.getlength(line + piece) <= available:
                    line += piece
                    continue
                for char in piece:
                    if line and font.getlength(line + char) > available:
                        lines.append(line)
                        line = ""
                    if font.getlength(char) > available:
                        raise ValueError("표 열 폭이 한 글자보다 좁습니다")
                    line += char
        lines.append(line)
    return lines


def _content_weights(rows, width, fonts, gap):
    count = len(rows[0])
    weights = []
    for j, column in enumerate(zip(*rows)):
        pad_x = gap * ((j > 0) + (j < count - 1))
        head_px = max((fonts[1].getlength(part) for part in column[0].split("\n")), default=0.0) / (4 * .95)
        body_px = max(
            (fonts[0].getlength(part) for cell in column[1:] for part in cell.split("\n")),
            default=0.0,
        ) / (4 * .95)
        natural_px = min(max(head_px, body_px, 1.0), width * 1.8)
        weights.append(pad_x * .6 + natural_px ** .7)
    return weights


def _report_metrics(compact):
    """Font size, the two table fonts at 4x resolution, and side padding, in CSS pixels."""
    size = (8 if compact else 9.5) * 96 / 72
    return size, _fonts(size), (6 if compact else 8) * 96 / 72


def _fonts(size):
    folder = Path(__file__).resolve().parents[1] / "assets/fonts"
    return [ImageFont.truetype(folder / f"Pretendard-{name}.ttf", round(size * 4))
            for name in ("Regular", "SemiBold")]


def _fit(weights, minimum, width):
    """Share the width by weight, but give every column at least its minimum."""
    widths = [width * w / sum(weights) for w in weights]
    if all(w >= m for w, m in zip(widths, minimum)):
        return widths
    remaining = width - sum(minimum)
    spare = [max(0, w - m) for w, m in zip(widths, minimum)]
    surplus = sum(spare)
    if surplus <= 0:
        return [m + remaining / len(minimum) for m in minimum]
    return [m + remaining * extra / surplus for m, extra in zip(minimum, spare)]


def _word_minimum(rows, width, size, fonts, gap, floor, *, tracking=0, extra=None):
    """Raise the smallest column widths so that whole words fit; the longest words give way first.

    A name reserves at most 10 characters, so that it cannot squeeze the column with the most text. A number
    is never split, because the parts would read as other numbers.
    """
    count = len(floor)

    def needed(word, font):
        length = font.getlength(word) / (4 * .95) + tracking * len(word)
        return length if NUMBER.fullmatch(word) else min(length, 10 * size)

    words = []
    for j, column in enumerate(zip(*rows)):
        longest = max((needed(word, font) for font in fonts for cell in column for word in cell.split()), default=0)
        words.append(gap * ((j > 0) + (j < count - 1)) + longest + .01 + (extra[j] if extra else 0))

    def capped(cap):
        return [max(f, min(w, cap)) for f, w in zip(floor, words)]

    low, high = 0, width * .45
    if sum(capped(high)) <= width:
        return capped(high)
    for _ in range(30):
        middle = (low + high) / 2
        low, high = (middle, high) if sum(capped(middle)) <= width else (low, middle)
    return capped(low)


def pages(rows, width, limit, *, slide=False, compact=False, strong=(), weights=None, right=None):
    scale = 1 if slide else 96 / 72
    size = 21 if slide else (8 if compact else 9.5) * scale
    leading = size * (1.3 if slide else 1.4 if compact else 1.45)
    gap = 12 if slide else (6 if compact else 8) * scale
    # Measure at 4x resolution and reserve 5% for renderer rounding.
    fonts = _fonts(size)
    count = len(rows[0])
    widths = [width / count] * count
    effective_weights = weights if weights else (None if slide else _content_weights(rows, width, fonts, gap))
    if effective_weights:
        # Reserve space for the widest single glyph before wrapping long identifiers.
        minimum = []
        for j, column in enumerate(zip(*rows)):
            chars = set("".join(column)) - {"\n"}
            glyph = max((font.getlength(ch) for font in fonts for ch in chars), default=0)
            minimum.append(gap * ((j > 0) + (j < count-1)) + glyph / (4 * .95) + .01)
        if sum(minimum) > width:
            raise ValueError("표 열 폭이 한 글자보다 좁습니다")
        if not slide and not weights:
            minimum = _word_minimum(rows, width, size, fonts, gap, minimum)
        widths = _fit(effective_weights, minimum, width)
    right = right or numeric_columns(rows)
    measured = []
    for i, row in enumerate(rows):
        pad = 10 if slide else ((3 if not i else 2.5) if compact else (6 if not i else 5)) * scale
        bold = [not i or total(row) or (i, j) in strong for j in range(count)]
        lines = [wrap(value, fonts[bold[j]], (widths[j] - gap * ((j > 0) + (j < count-1))) * 4 * .95, soft=not slide)
                 for j, value in enumerate(row)]
        height = max(map(len, lines)) * leading + 2 * pad
        measured.append((row, lines, bold, pad, height))

    def render(group):
        height = sum(item[-1] for item in group)
        label = escape(" · ".join(rows[0]).strip(" ·") or "Table")
        out = [f'<svg xmlns="http://www.w3.org/2000/svg" role="table" aria-label="{label}" '
               f'class="kami-grid" width="{width}" height="{height}" viewBox="0 0 {width} {height}">']
        y = 0
        for ri, (row, lines, bold, pad, h) in enumerate(group):
            out.append('<g role="row">')
            if not slide and ri == 0:
                out.append(f'<rect x="0" y="0" width="{width}" height="{h}" fill="#f5f4ed"/>')
            for j, edge in enumerate(accumulate(widths)):
                role = "columnheader" if ri == 0 else "cell"
                x = edge - (gap if j < count-1 else 0) if right[j] else edge - widths[j] + (gap if j else 0)
                anchor = "end" if right[j] else "start"
                out.append(f'<g role="{role}" data-col="{j}" data-left="{edge-widths[j]}" data-right="{edge}">')
                for k, line in enumerate(lines[j]):
                    baseline = y + pad + leading * (k + .5) + size * .35
                    out.append(f'<text x="{x}" y="{baseline}" font-family="Pretendard" '
                               f'font-size="{size}" font-weight="{600 if bold[j] else 400}" '
                               f'text-anchor="{anchor}" fill="#141413" style="letter-spacing:normal;font-variant-numeric:tabular-nums;white-space:pre">'
                               f'{escape(line)}</text>')
                out.append('</g>')
            y += h
            above_total = ri+1 < len(group) and total(group[ri+1][0])
            header_rule = not slide and ri == 0
            stroke = (.75 if header_rule else (.6 if not ri or above_total else .25)) * scale
            rule_color = "#d5d1c6" if header_rule else "#e8e6dc"
            out.append(f'<path d="M0 {y-stroke/2} H{width}" stroke="{rule_color}" stroke-width="{stroke}"/></g>')
        out.append("</svg>")
        return dict(svg="".join(out), rows=[r[0] for r in group], heights=[r[-1] for r in group],
                    bold=[r[2] for r in group], right=right)

    group = [measured[0]]
    used = measured[0][-1]
    for entry in measured[1:]:
        if measured[0][-1] + entry[-1] > limit:
            raise ValueError("머리와 본문 한 행이 한 면을 넘습니다. 원고를 의미별로 분할하세요.")
        if used + entry[-1] > limit:
            yield render(group)
            group = [measured[0]]
            used = measured[0][-1]
        group.append(entry)
        used += entry[-1]
    yield render(group)


def slide_tables(rows, limit, emphasis):
    if not rows or not rows[0] or len(rows) < 2 or any(len(row) != len(rows[0]) for row in rows):
        raise ValueError("표에는 같은 열 개수의 머리행과 본문행이 필요합니다")
    if not any(v.strip() for v in rows[0]) or not any(v.strip() for row in rows[1:] for v in row):
        raise ValueError("빈 표 머리 또는 본문")
    if any(i < 1 or i >= len(rows) for i in emphasis):
        raise ValueError("강조 행이 본문 범위를 벗어났습니다")
    for start in range(1, max(2, len(rows[0])), 4):
        part = [[row[0], *row[start:start+4]] for row in rows]
        strong = {(i, j) for i in emphasis for j in range(len(part[0]))}
        yield from pages(part, 1160, limit, slide=True, strong=strong)


# Pandoc writes the separator lengths of a Markdown table as rounded percentages in this form.
# They say nothing about the content, so only a kami-fixed-columns block keeps them.
PANDOC_COLUMNS = re.compile(r'<colgroup>\s*(?:<col style="width: \d+%" />\s*)+</colgroup>\s*')
TABLE_START = re.compile(r"(<table\b[^>]*>(?:\s*<caption\b.*?</caption>)?\s*)(?:<colgroup>.*?</colgroup>)?", re.S)


def _picture_width(picture, size):
    """Drawn width of a formula or an embedded image in CSS pixels, or None when it is not certain."""
    if picture.tag == "svg":
        found = re.fullmatch(r"(\d+(?:\.\d+)?)em", picture.get("width", ""))
        return float(found[1]) * size if found else None
    data = re.match(r"data:image/(?:png|jpeg|gif|webp);base64,(.+)", picture.get("src", ""), re.S)
    if not data or any(picture.get(name) for name in ("width", "height", "style")):
        return None
    try:
        with Image.open(BytesIO(b64decode(data[1]))) as image:
            return image.width
    except (OSError, ValueError, Image.DecompressionBombError):
        return None


def _measured_columns(table, rows, width, compact):
    """Column widths in percent for a table that stays HTML, from the same measurement as the SVG.

    Return None when a picture has no certain width or leaves too little room for the text beside it.
    """
    size, fonts, gap = _report_metrics(compact)
    count = len(rows[0])
    columns = list(zip(*(row.xpath("./th|./td") for row in table.xpath("./*/tr|./tr"))))
    pictures = [[_picture_width(p, size) for cell in column for p in cell.xpath(".//svg[not(ancestor::svg)]|.//img")]
                for column in columns]
    minimum, extra = [], []
    for j, column in enumerate(columns):
        if None in pictures[j]:
            return None
        need = max([size, *pictures[j]])
        if any(pictures):
            # Keep room for about eight characters of text; a formula inside the text does not change that.
            longest = max(font.getlength(row[j]) / (4 * .95) for font in fonts for row in rows)
            need = max(need, min(longest, 8 * size))
        minimum.append(gap * ((j > 0) + (j < count - 1)) + need + .01)
        # HTML text has 0.3pt of letter spacing, and a code chip is set at 9pt with 4pt of padding on each side.
        extra.append(8 * 96 / 72 + size if any(cell.xpath(".//code") for cell in column) else 0)
    if sum(minimum) > width:
        return None
    widths = _fit(_content_weights(rows, width, fonts, gap),
                  _word_minimum(rows, width, size, fonts, gap, minimum, tracking=.3 * 96 / 72, extra=extra), width)
    return [100 * w / width for w in widths]


def report_tables(document):
    # Preserve MathJax SVG, anchors and surrounding markup byte-for-byte.
    office, screen = [], []
    end = 0
    landscape = fixed = False
    for match in re.finditer(r"<!--kami-(?:landscape|fixed-columns)-(?:start|end)-->|<table\b[^>]*>.*?</table>", document, re.S):
        for output in (office, screen):
            output.append(document[end:match.start()])
        end = match.end()
        raw = match.group()
        if raw.startswith("<!--"):
            if "landscape" in raw:
                landscape = "start" in raw
            else:
                fixed = "start" in raw
            office.append(raw)
            screen.append(raw)
            continue
        table = html.fromstring(raw)
        cells = [tr.xpath("./th|./td") for tr in table.xpath(".//tr")]
        headers = table.xpath("./thead/tr")
        if not cells or not cells[0] or len(cells) <= len(headers):
            raise ValueError("표 머리와 본문이 필요합니다")
        rich = table.xpath(".//*[@rowspan or @colspan] | .//svg | .//img | .//a | .//br | .//ul | .//ol | .//sup | .//sub | .//del | .//em | .//td[p[2]]")
        partial = table.xpath(
            ".//*[self::td or self::th][.//strong or .//b]"
            "[.//text()[normalize-space() and not(ancestor::strong or ancestor::b)]]"
        )
        rows = [[" ".join(c.text_content().split()) for c in row] for row in cells]
        n = len(rows[0])
        if not rich and len(headers) == 1 and any(len(row) != n for row in rows):
            raise ValueError("표 열 개수 불일치")
        auto = n >= 7 and not landscape
        wide = landscape or auto
        if auto:
            office.append('<!--kami-landscape-start-->')
            screen.append('<div class="kami-landscape">')
        office.append(raw)
        right = numeric_columns(rows, len(headers))
        width = (253 if wide else 166) * 96 / 25.4
        compact = n >= 5 or len(rows) > 8
        # An author's own HTML table keeps the widths written in it.
        shared = not fixed and "kami-table" in table.get("class", "").split()
        if rich or partial or len(headers) != 1:
            reason = ("expected one header row" if len(headers) != 1 else
                      "partial emphasis" if partial else "rich or merged cells")
            screen.append(f"<!-- SVG exception: {reason}, preserving native HTML table semantics -->")
            if partial and any(right) and not table.xpath(".//*[@rowspan or @colspan]"):
                for row in cells:
                    for cell, align in zip(row, right):
                        if align:
                            style = cell.get("style", "").rstrip("; ")
                            cell.set("style", (style + "; " if style else "") + "text-align: right")
                raw = html.tostring(table, encoding="unicode")
            regular = all(len(row) == n for row in cells) and not table.xpath(".//*[@rowspan or @colspan]")
            columns = _measured_columns(table, rows, width, compact) if shared and regular else None
            if columns:
                cols = "".join(f'<col style="width: {c:.2f}%" />' for c in columns)
                # Only this line changes: writing the table out again would rename SVG attributes.
                raw = TABLE_START.sub(lambda start: f"{start[1]}<colgroup>{cols}</colgroup>", raw, count=1)
            screen.append(raw)
        else:
            caption = table.find("caption")
            ident = f' id="{escape(table.get("id"))}"' if table.get("id") else ""
            screen.append(f'<div class="kami-table-pages"{ident}>')
            if caption is not None:
                screen.append(html.tostring(caption, encoding="unicode").replace("<caption", "<p").replace("</caption>", "</p>"))
            strong = {(i, j) for i, row in enumerate(cells) for j, c in enumerate(row) if c.xpath(".//strong|.//b")}
            weights = [float(w) for w in re.findall(r"width:\s*([\d.]+)%", raw.split("</colgroup>")[0])]
            if shared and PANDOC_COLUMNS.search(raw):
                weights = []
            if len(weights) != n or min(weights) <= 0 or max(weights) - min(weights) <= 1.5:
                weights = None
            for j, c in enumerate(cells[0]):
                right[j] |= "text-align: right" in c.get("style", "")
            for page in pages(rows, width, (150 if wide else 237)*96/25.4,
                              compact=compact, strong=strong, weights=weights, right=right):
                screen.append(page["svg"])
            screen.append("</div>")
        if auto:
            office.append('<!--kami-landscape-end-->')
            screen.append("</div>")
    return "".join(screen) + document[end:], "".join(office) + document[end:]


def inspect_tables(tree):
    for table in tree.xpath("//table|//svg[@role='table']"):
        if table.tag == "table":
            yield [[" ".join(c.itertext()).strip() for c in row.xpath("./th|./td")] for row in table.xpath(".//tr")]
        else:
            yield [["".join(cell.itertext()) for cell in row.xpath("./g")] for row in table.xpath("./g[@role='row']")]
