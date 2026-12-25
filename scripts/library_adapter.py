"""문서 전문 라이브러리 호출 경계.

Rust가 원고·실행 순서·산출 경로를 결정한다. 이 파일은 WeasyPrint, lxml,
python-docx, python-pptx, PyMuPDF, Pillow의 문서·이미지 API를 연결한다.
입력 오류·누락 의존성·출력 불일치는 예외로 상위 진입점에 전달한다.
"""
import importlib.metadata
import importlib.util
import json
import os
from pathlib import Path
import sys

mode, skill_arg = sys.argv[1:3]
skill = Path(skill_arg).resolve()
runtime = Path(os.environ["KAMI_RUNTIME_ROOT"]).resolve()
document_lang = "ko-KR"
sys.path.insert(0, str(skill / "scripts"))


def font_xml(properties, prefix="w", family="Pretendard"):
    """OOXML의 동아시아 글꼴까지 지정해 Office 테마 대체를 방지한다."""
    if prefix == "w":
        from docx.oxml import OxmlElement
        from docx.oxml.ns import qn
        fonts = properties.find(qn("w:rFonts"))
        if fonts is None:
            fonts = OxmlElement("w:rFonts")
            properties.insert(0, fonts)
        for key in ("ascii", "hAnsi", "eastAsia", "cs"):
            fonts.set(qn("w:" + key), family)
        for key in ("asciiTheme", "hAnsiTheme", "eastAsiaTheme", "cstheme"):
            fonts.attrib.pop(qn("w:" + key), None)
        language = properties.find(qn("w:lang"))
        if language is None:
            language = OxmlElement("w:lang")
            properties.append(language)
        language.set(qn("w:val"), document_lang)
        language.set(qn("w:eastAsia"), document_lang)
    else:
        from pptx.oxml.xmlchemy import OxmlElement
        properties.set("lang", document_lang)
        for key in ("ea", "cs"):
            node = OxmlElement("a:" + key)
            node.set("typeface", family)
            properties.append(node)


def resize_picture(inline, width, height):
    """본문에 글자처럼 놓인 DOCX 그림의 크기를 EMU로 정한다."""
    from docx.oxml.ns import qn
    for size in [inline.find(qn("wp:extent")), *inline.xpath(".//a:xfrm/a:ext")]:
        size.set("cx", str(width))
        size.set("cy", str(height))


if mode == "report-references":
    from report_math import resolve_blocks
    blocks = json.load(sys.stdin)
    resolve_blocks(blocks)
    print(json.dumps(blocks, ensure_ascii=False))
elif mode == "report-tables":
    from table_layout import report_tables
    screen, office = report_tables(Path(sys.argv[3]).read_text(encoding="utf-8"))
    Path(sys.argv[3]).write_text(screen, encoding="utf-8")
    print(office, end="")
elif mode == "slide-tables":
    from table_layout import slide_tables
    print(json.dumps(list(slide_tables(**json.load(sys.stdin))), ensure_ascii=False))
elif mode in ("paths", "doctor"):
    import pypandoc
    pandoc = Path(pypandoc.__file__).parent / "files" / ("pandoc.exe" if os.name == "nt" else "pandoc")
    result = {"python": sys.executable, "prefix": sys.prefix, "pandoc": str(pandoc)}
    if not Path(sys.prefix).resolve().is_relative_to(runtime):
        raise RuntimeError("프로젝트 uv 환경 밖의 Python입니다")
    if mode == "doctor":
        import importlib
        result["modules"] = {}
        for name, dist in [("weasyprint", "weasyprint"), ("pypdf", "pypdf"), ("pptx", "python-pptx"), ("docx", "python-docx"), ("pymupdf", "pymupdf"), ("PIL", "pillow"), ("lxml", "lxml"), ("jsonschema", "jsonschema"), ("pypandoc", "pypandoc-binary"), ("pygments", "pygments")]:
            module = importlib.import_module(name)
            path = Path(module.__file__).resolve()
            if not path.is_relative_to(runtime):
                raise RuntimeError(f"프로젝트 외부 라이브러리: {name}: {path}")
            result["modules"][name] = {"version": importlib.metadata.version(dist), "path": str(path)}
        from weasyprint import HTML
        from pypdf import PdfReader
        from io import BytesIO
        pdf = HTML(string="<html><body>환경 점검 Runtime</body></html>").write_pdf()
        result["native_pdf_pages"] = len(PdfReader(BytesIO(pdf)).pages)
        from math_render import probe_mathjax
        result["mathjax"] = probe_mathjax()
        if result["mathjax"].get("status") != "available":
            raise RuntimeError(f"MathJax 실제 렌더 실패: {result['mathjax']}")
    print(json.dumps(result, ensure_ascii=False))
elif mode == "image-size":
    from PIL import Image
    with Image.open(sys.argv[3]) as im:
        print(json.dumps({"width":im.width,"height":im.height}))
elif mode == "normalize":
    from mermaid_normalize import normalize
    sys.stdout.write(normalize(sys.stdin.read(), font_stack="Pretendard, sans-serif"))
elif mode == "visual-check":
    # XML 해석과 SVG 문서 구조 확인은 기존 lxml 전문 라이브러리 경계에 둔다.
    from lxml import etree
    import math
    import re
    parser = etree.XMLParser(resolve_entities=False, no_network=True)
    tree = etree.parse(sys.argv[3], parser)
    root = tree.getroot()
    ns = "{http://www.w3.org/2000/svg}"
    if root.tag != ns + "svg" or tree.docinfo.doctype:
        raise ValueError("독립 SVG 문서가 필요합니다")
    dims = [float(v) for v in root.get("viewBox", "").split()]
    if len(dims) != 4 or not all(math.isfinite(v) for v in dims) or dims[2] <= 0 or dims[3] <= 0:
        raise ValueError("유한한 양수 SVG viewBox가 필요합니다")
    for key in ("width", "height"):
        if key in root.attrib and float(root.get(key)) <= 0:
            raise ValueError("SVG 크기는 양수여야 합니다")
    if root.find(ns + "title") is None or root.find(ns + "desc") is None:
        raise ValueError("SVG title과 desc가 필요합니다")
    for tag, key in (("title", "aria-labelledby"), ("desc", "aria-describedby")):
        el = root.find(ns + tag)
        refs = root.get(key, root.get("aria-labelledby", "")).split()
        if not "".join(el.itertext()).strip() or el.get("id") not in refs:
            raise ValueError("SVG 접근성 참조 누락: " + tag)
    ids = [el.get("id") for el in root.iter() if el.get("id")]
    if len(ids) != len(set(ids)):
        raise ValueError("SVG ID 중복")
    labelled = root.get("aria-labelledby", "").split()
    if root.get("role") != "img" or not labelled or any(item not in ids for item in labelled):
        raise ValueError("SVG 접근성 이름 참조가 필요합니다")
    for el in root.iter():
        if not isinstance(el.tag, str):
            continue
        if etree.QName(el).localname in ("script", "foreignObject", "image", "style"):
            raise ValueError("SVG는 외부 자산·스크립트·CSS 없이 presentation 속성으로 작성하세요")
        for key, value in el.attrib.items():
            if key == "style" or etree.QName(key).localname.startswith("on") or ("href" in key and not value.startswith("#")):
                raise ValueError("외부 참조 또는 이벤트 속성")
            for reference in re.findall(r'url\(#([^)]*)\)', value):
                if reference not in ids:
                    raise ValueError("SVG 내부 참조 누락: " + reference)
            if "url(" in value and not re.fullmatch(r'url\(#[^)]*\)', value):
                raise ValueError("SVG 외부 또는 복합 URL 참조")
            if key in ("width", "height", "r", "rx", "ry", "stroke-width", "x", "y", "x1", "y1", "x2", "y2", "cx", "cy"):
                numeric = float(value)
                if not math.isfinite(numeric) or (key in ("width", "height", "r", "rx", "ry", "stroke-width") and numeric < 0):
                    raise ValueError("SVG 기하 수치가 유효하지 않습니다: " + key)
    text_nodes = root.findall(".//" + ns + "text")
    visible = []
    for el in text_nodes:
        chain = [el, *el.iterancestors()]
        if any(p.tag == ns + "defs" or p.get("display") == "none" or
               p.get("visibility") == "hidden" or float(p.get("opacity", "1")) == 0 for p in chain):
            continue
        if not any(p.get("transform") for p in chain):
            x, y = float(el.get("x", "0")), float(el.get("y", "0"))
            if not (dims[0] <= x <= dims[0]+dims[2] and dims[1] <= y <= dims[1]+dims[3]):
                raise ValueError(f"SVG viewBox 밖 라벨 {el.sourceline}행 ({x}, {y}) 위치를 옮기세요")
        visible.append("".join(el.itertext()))
    labels = json.load(sys.stdin)
    for label in labels:
        if not any(label in text for text in visible):
            raise ValueError("SVG 표시 라벨 누락: " + label)
    for el in text_nodes:
        family = next((p.get("font-family") for p in [el, *el.iterancestors()] if p.get("font-family")), "")
        size = next((p.get("font-size") for p in [el, *el.iterancestors()] if p.get("font-size")), "0")
        families = [part.strip().strip("'\"") for part in family.split(",")]
        if not any(name in ("Pretendard", "D2Coding") for name in families) or not math.isfinite(float(size)) or float(size) < 16:
            raise ValueError("SVG 텍스트는 Pretendard 또는 D2Coding 및 16 이상 좌표 단위로 작성하고 실제 지면에서 재검수하세요")
    print(json.dumps({"width": dims[2], "height": dims[3], "labels": len(labels)}))
elif mode == "highlight-html":
    from highlight import highlight_code_blocks
    target = Path(sys.argv[3])
    default_theme = sys.argv[4] if len(sys.argv) > 4 else "light"
    raw_html = target.read_text(encoding="utf-8")
    highlighted = highlight_code_blocks(raw_html, default_theme=default_theme)
    target.write_text(highlighted, encoding="utf-8")
    print(json.dumps({"html": str(target), "theme": default_theme}, ensure_ascii=False))
elif mode == "code-block":
    from code_block import render_code_block
    spec_path = Path(sys.argv[3])
    dest_path = Path(sys.argv[4])
    if dest_path.suffix.lower() != ".svg":
        raise ValueError("코드블록 출력에는 .svg 경로를 지정하세요")
    spec_data = json.loads(spec_path.read_text(encoding="utf-8"))
    generated = render_code_block(spec_data)
    dest_path.parent.mkdir(parents=True, exist_ok=True)
    dest_path.write_text(generated["svg"], encoding="utf-8")
    meta = {key: value for key, value in generated.items() if key != "svg"}
    meta["svg"] = str(dest_path)
    print(json.dumps(meta, ensure_ascii=False))
elif mode == "code-block-check":
    from code_block import check_code_block_svg
    print(json.dumps(check_code_block_svg(sys.stdin.read()), ensure_ascii=False))
elif mode == "render-pdf":
    from render import render_pdf
    print(json.dumps({"pages": render_pdf(Path(sys.argv[3]), Path(sys.argv[4]))}))
elif mode == "toc-pages":
    # PyMuPDF로 목차 링크의 행·번호 글자와 목적지 쪽을 읽는다. 행 대조는 Rust가 맡는다.
    import pymupdf
    import unicodedata
    titles = json.load(sys.stdin)
    def normalized(text):
        # 쓰지 않은 연성 하이픈과 PDF 사본의 단어 결합 문자는 PDF 글자 층에 없다.
        return "".join(unicodedata.normalize("NFKC", text).replace("\u00ad", "").replace("\u2060", "").split())
    def dest_name(raw):
        # PyMuPDF는 UTF-8 이름 목적지를 Latin-1 글자로 돌려주는 경우가 있다.
        try:
            return raw.encode("latin-1").decode("utf-8")
        except (UnicodeEncodeError, UnicodeDecodeError):
            return raw
    candidates = []
    with pymupdf.open(sys.argv[3]) as doc:
        names = doc.resolve_names()
        for page in doc:
            destinations = {}
            for link in page.get_links():
                if link.get("nameddest"):
                    destinations.setdefault(dest_name(link["nameddest"]), []).append(link)
            for dest, links in sorted(destinations.items()):
                for numeral in links:
                    rect = numeral["from"]
                    # 블록 목차 앵커는 행 크기 링크와 그 안의 오른쪽 띄운 번호 링크를 만든다.
                    containers = [outer for outer in links if outer["from"].width > rect.width and rect in outer["from"] and abs(outer["from"].x1 - rect.x1) < 0.01]
                    if not containers:
                        continue
                    outer = min(containers, key=lambda link: link["from"].get_area())
                    candidates.append({"dest": dest, "row": normalized(page.get_textbox(outer["from"])), "number": normalized(page.get_textbox(rect)), "page": (numeral["page"] if "page" in numeral else names.get(dest, {}).get("page", -2)) + 1})
    print(json.dumps({"titles": [normalized(t) for t in titles], "candidates": candidates}, ensure_ascii=False))
elif mode == "facts" and sys.argv[4] in ("compose-document", "compose-slides"):
    from compose_facts import verify
    request = json.load(sys.stdin)
    print(verify(request["raw"], request["charts"], Path(sys.argv[3]).resolve(), sys.argv[4] == "compose-slides"))
elif mode == "facts":
    from facts import verify
    request = json.load(sys.stdin)
    print(verify(request["raw"], request["charts"], Path(sys.argv[3]).resolve(), sys.argv[4]))
elif mode == "check-content":
    from content import html_resource_attributes
    from content import validate_content_file, coverage_issues
    from html_visibility import visible_html_text
    contract = json.loads(Path(sys.argv[3]).read_text())
    kind, issues = validate_content_file(contract)
    raw = Path(sys.argv[4]).read_text()
    attrs = html_resource_attributes(raw)
    visible = visible_html_text(raw)
    coverage, checked, skipped = coverage_issues(contract["content"], visible, attrs)
    missing, count, _ = coverage_issues((contract.get("brief") or {}).get("required_assets", []),
                                        "", attrs, force_assets=True, root_path="brief.required_assets")
    required, facts_checked, _ = coverage_issues((contract.get("brief") or {}).get("required_facts", []),
                                                 visible, attrs, root_path="brief.required_facts")
    coverage.extend(required)
    checked += facts_checked
    coverage.extend(missing)
    checked += count
    print(json.dumps({"type": kind, "structure": issues, "coverage": coverage, "checked": checked, "skipped": skipped}, ensure_ascii=False))
    if issues or coverage:
        raise RuntimeError("content 구조 또는 coverage 검사 실패")
elif mode == "docx-format":
    from docx import Document
    from docx.shared import Mm, Pt, RGBColor
    from docx.oxml import OxmlElement
    from docx.oxml.ns import qn
    target = Path(sys.argv[3])
    document_lang = "en-US" if len(sys.argv)>4 and sys.argv[4]=="en" else "ko-KR"
    raw_style = "" if sys.stdin.isatty() else sys.stdin.read().strip()
    style_override = json.loads(raw_style) if raw_style else {}
    heading_color = (style_override.get("heading_color") or "1B365D").lstrip("#")
    doc = Document(target)
    if style_override.get("author"):
        doc.core_properties.author = str(style_override["author"])
    if style_override.get("company"):
        doc.core_properties.category = str(style_override["company"])
    from copy import deepcopy
    from docx.enum.section import WD_ORIENT
    from docx_content import body_content
    import docx_report_blocks
    fixed_tables = docx_report_blocks.take_fixed_tables(doc)
    docx_report_blocks.place_page_breaks(doc)
    landscape = False
    base_section = deepcopy(doc.sections[-1]._sectPr)
    # 연속 가로 블록은 한 구역 안의 페이지 나눔으로 연결한다.
    # 빈 세로 구역을 만들면 Word가 도식마다 공백 페이지를 삽입한다.
    from docx.enum.text import WD_BREAK
    for paragraph in list(doc.paragraphs):
        if paragraph.text.strip() != "KAMI_SECTION_LANDSCAPE_END":
            continue
        following = paragraph._p.getnext()
        if following is not None and following.tag == qn("w:p") and ''.join(following.xpath('.//w:t/text()')).strip() == "KAMI_SECTION_LANDSCAPE_BEGIN":
            paragraph.clear()
            paragraph.add_run().add_break(WD_BREAK.PAGE)
            following.getparent().remove(following)
    for paragraph in doc.paragraphs:
        marker = paragraph.text.strip()
        if marker in ("KAMI_SECTION_LANDSCAPE_BEGIN", "KAMI_SECTION_LANDSCAPE_END"):
            begin = marker.endswith("BEGIN")
            if begin == landscape:
                raise ValueError("가로 section 경계의 중첩 또는 불일치")
            if not begin and paragraph._p.getnext() is doc.element.body.sectPr:
                # 뒤에 본문이 없으면 빈 세로 마지막 페이지는 만들지 않는다.
                final_page = doc.element.body.sectPr.find(qn("w:pgSz"))
                if final_page is None:
                    final_page = OxmlElement("w:pgSz")
                    doc.element.body.sectPr.append(final_page)
                final_page.set(qn("w:orient"), "landscape")
                paragraph._p.getparent().remove(paragraph._p)
                landscape = False
                continue
            paragraph.clear()
            section_xml = deepcopy(base_section)
            page = section_xml.find(qn("w:pgSz"))
            if page is None:
                page = OxmlElement("w:pgSz")
                section_xml.append(page)
            page.set(qn("w:w"), "16838" if landscape else "11906")
            page.set(qn("w:h"), "11906" if landscape else "16838")
            page.set(qn("w:orient"), "landscape" if landscape else "portrait")
            section_type = section_xml.find(qn("w:type"))
            if section_type is None:
                section_type = OxmlElement("w:type")
                section_xml.insert(0, section_type)
            section_type.set(qn("w:val"), "nextPage")
            paragraph._p.get_or_add_pPr().append(section_xml)
            paragraph.paragraph_format.space_before = Pt(0)
            paragraph.paragraph_format.space_after = Pt(0)
            paragraph.paragraph_format.line_spacing = Pt(1)
            landscape = begin
        elif landscape:
            # Pandoc가 기본 세로 용지폭으로 제한한 넓은 그림의 실물 크기를 복원한다.
            for drawing in paragraph._p.xpath(".//wp:inline"):
                extent = drawing.find(qn("wp:extent"))
                cx, cy = int(extent.get("cx")), int(extent.get("cy"))
                ratio = cy / cx
                width = min(int(Mm(253)), int(Mm(140) / ratio))
                resize_picture(drawing, width, int(width * ratio))
    if landscape:
        raise ValueError("가로 section 끝 경계 없음")
    if style_override.get("landscape"):
        for section in doc.sections:
            section.orientation = WD_ORIENT.LANDSCAPE
        # Pandoc은 그림을 세로 용지의 너비에 맞추므로 긴 그림은 가로 용지의 본문보다 높다.
        body_height = int(Mm(210 - 20 - 22))
        for drawing in doc.element.body.iter(qn("wp:inline")):
            extent = drawing.find(qn("wp:extent"))
            width, height = int(extent.get("cx")), int(extent.get("cy"))
            if height > body_height:
                # 본문 높이에 맞추면 캡션이 다음 쪽으로 밀리므로 가로 블록의 그림과 같은 높이로 줄인다.
                fitted = int(Mm(140))
                resize_picture(drawing, width * fitted // height, fitted)
    for section in doc.sections:
        is_landscape = section.orientation == WD_ORIENT.LANDSCAPE
        section.page_width, section.page_height = (Mm(297), Mm(210)) if is_landscape else (Mm(210), Mm(297))
        section.top_margin, section.bottom_margin = Mm(20), Mm(22)
        section.left_margin = section.right_margin = Mm(22)
    if style_override.get("marks"):
        import docx_marks
        docx_marks.write(doc, style_override["marks"])
    for style in doc.styles:
        if hasattr(style, "font"):
            style.font.name = "Pretendard"
            font_xml(style.element.get_or_add_rPr())
    normal = doc.styles["Normal"]
    normal.font.size = Pt(10.5)
    normal.font.color.rgb = RGBColor.from_string("141413")
    normal.paragraph_format.line_spacing = 1.55
    normal.paragraph_format.space_after = Pt(7)
    for element in doc.styles.element.xpath(".//w:rPr"):
        font_xml(element)
    # Word의 직접 서식과 기본 run 속성도 테마 폰트로 되돌아가지 않게 한다.
    for run in doc.element.xpath(".//w:r"):
        font_xml(run.get_or_add_rPr())
    if "Image Caption" in doc.styles:
        doc.styles["Image Caption"].font.italic = False
    for name, size in [("Title", 28), ("Heading 1", 21), ("Heading 2", 16), ("Heading 3", 12)]:
        style = doc.styles[name]
        style.font.size = Pt(size)
        style.font.color.rgb = RGBColor.from_string(heading_color)
        style.paragraph_format.keep_with_next = True
    for table in doc.tables:
        table.autofit = True
        properties = table._tbl.tblPr
        borders = OxmlElement("w:tblBorders")
        for key in ("top", "left", "bottom", "right", "insideH", "insideV"):
            edge = OxmlElement("w:" + key)
            edge.set(qn("w:val"), "single" if key == "insideH" else "nil")
            edge.set(qn("w:sz"), "2")
            edge.set(qn("w:color"), "E8E6DC")
            borders.append(edge)
        previous = properties.find(qn("w:tblBorders"))
        if previous is not None:
            properties.remove(previous)
        properties.append(borders)
        # Pandoc marks repeating header rows and sets tblLook from thead.
        header_count = len(table._tbl.xpath("./w:tr[w:trPr/w:tblHeader]"))
        from docx.enum.text import WD_ALIGN_PARAGRAPH
        from table_layout import numeric_columns, total
        rows = [[c.text for c in row.cells] for row in table.rows]
        right = numeric_columns(rows, header_count)
        compact = len(rows) > 8 or len(right) >= 5
        for ri, row in enumerate(table.rows):
            header = ri < header_count
            row._tr.get_or_add_trPr().append(OxmlElement("w:cantSplit"))
            for ci, cell in enumerate(row.cells):
                properties = cell._tc.get_or_add_tcPr()
                margins = OxmlElement("w:tcMar")
                vertical = (3 if header else 2.5) if compact else (6 if header else 5)
                side = 6 if compact else 8
                for edge, points in (("top", vertical), ("bottom", vertical),
                                     ("left", side if ci else 0), ("right", side if ci+1 < len(right) else 0)):
                    margin = OxmlElement("w:" + edge)
                    margin.set(qn("w:w"), str(int(points * 20)))
                    margin.set(qn("w:type"), "dxa")
                    margins.append(margin)
                if header or total(rows[ri]):
                    lines = OxmlElement("w:tcBorders")
                    line = OxmlElement("w:bottom" if header else "w:top")
                    for key, value in (("val", "single"), ("sz", "5"), ("color", "E8E6DC")):
                        line.set(qn("w:" + key), value)
                    lines.append(line)
                    properties.append(lines)
                properties.append(margins)
                for para in cell.paragraphs:
                    para.paragraph_format.space_after = Pt(0)
                    para.paragraph_format.line_spacing = 1.4 if compact else 1.45
                    if right[ci]:
                        para.alignment = WD_ALIGN_PARAGRAPH.RIGHT
                    for run in para.runs:
                        run.font.size = Pt(8 if compact else 9.5)
                        if header or total(rows[ri]):
                            run.bold = True
                        font_xml(run._r.get_or_add_rPr())
    docx_report_blocks.fix_columns(doc, fixed_tables)
    docx_report_blocks.draw_terminals(doc)
    for element in doc.element.xpath(".//w:rPr"):
        font_xml(element)
    code_blocks = style_override.get("code_blocks") or []
    default_code_theme = style_override.get("code_theme") or "light"
    source_code_paras = [
        p for p in doc.paragraphs
        if p.style is not None and p.style.name == "Source Code"
    ]
    if source_code_paras:
        from highlight import tokenize_code
        from vscode_theme import get_theme
        if "Source Code" in doc.styles:
            sc_style = doc.styles["Source Code"]
            sc_style.font.name = "D2Coding"
            font_xml(sc_style.element.get_or_add_rPr(), family="D2Coding")
        for idx, para in enumerate(source_code_paras):
            entry = code_blocks[idx] if idx < len(code_blocks) else {}
            language = entry.get("language") or "text"
            theme_name = entry.get("theme") or default_code_theme
            theme = get_theme(theme_name)
            bg_hex = theme["ui"]["background"].lstrip("#").upper()
            border_hex = theme["ui"]["border"].lstrip("#").upper()
            original_text = para.text
            para.paragraph_format.space_before = Pt(6)
            para.paragraph_format.space_after = Pt(8)
            para.paragraph_format.line_spacing = 1.35
            para.paragraph_format.left_indent = Pt(6)
            para.paragraph_format.right_indent = Pt(6)
            p_pr = para._p.get_or_add_pPr()
            for tag in ("w:pBdr", "w:shd"):
                prev = p_pr.find(qn(tag))
                if prev is not None:
                    p_pr.remove(prev)
            p_bdr = OxmlElement("w:pBdr")
            for side in ("top", "left", "bottom", "right"):
                edge = OxmlElement("w:" + side)
                edge.set(qn("w:val"), "single")
                edge.set(qn("w:sz"), "4")
                edge.set(qn("w:space"), "6")
                edge.set(qn("w:color"), border_hex)
                p_bdr.append(edge)
            p_pr.insert_element_before(
                p_bdr, "w:shd", "w:tabs", "w:spacing", "w:ind", "w:jc", "w:rPr", "w:sectPr"
            )
            shd = OxmlElement("w:shd")
            shd.set(qn("w:val"), "clear")
            shd.set(qn("w:color"), "auto")
            shd.set(qn("w:fill"), bg_hex)
            p_pr.insert_element_before(
                shd, "w:tabs", "w:spacing", "w:ind", "w:jc", "w:rPr", "w:sectPr"
            )
            p_rpr = p_pr.find(qn("w:rPr"))
            if p_rpr is not None:
                font_xml(p_rpr, family="D2Coding")
            para.clear()
            for tok_text, tok_color in tokenize_code(original_text, language, theme_name):
                color_rgb = RGBColor.from_string(tok_color.lstrip("#").upper())
                for piece_idx, piece in enumerate(tok_text.split("\n")):
                    if piece_idx > 0:
                        br_run = para.add_run()
                        br_run.add_break()
                        br_run.font.name = "D2Coding"
                        br_run.font.size = Pt(9)
                        font_xml(br_run._r.get_or_add_rPr(), family="D2Coding")
                    if piece:
                        run = para.add_run(piece)
                        run.font.name = "D2Coding"
                        run.font.size = Pt(9)
                        run.font.italic = False
                        run.font.color.rgb = color_rgb
                        font_xml(run._r.get_or_add_rPr(), family="D2Coding")
            if para.text != original_text:
                raise ValueError("DOCX Source Code 원문 불일치")
    from office_math import apply_math
    from report_algorithm import format_docx
    format_docx(doc)
    equations = apply_math(doc, target.parent)
    # Pandoc은 여기에 그림 파일의 전체 경로를 적는다. 그림 설명은 wp:docPr에 있으므로 작성자의 폴더만 지운다.
    for picture in doc.element.iter(qn("pic:cNvPr")):
        picture.attrib.pop("descr", None)
    doc.save(target)
    paragraphs, tables = body_content(doc)
    print(json.dumps({"docx":str(target),"math":equations,"tables":len(tables),"paragraphs":len(paragraphs),"code_blocks":len(source_code_paras)}))
elif mode == "render-slides":
    from pptx import Presentation
    from pptx.dml.color import RGBColor
    from pptx.enum.shapes import MSO_SHAPE
    from pptx.enum.text import PP_ALIGN
    from pptx.util import Inches, Pt
    from render import render_pdf
    spec = importlib.util.spec_from_file_location("kami_slides_template", skill / "assets/templates/slides-en.py")
    template = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(template)
    scene_path = Path(sys.argv[3])
    scene = json.loads(scene_path.read_text())
    document_lang = "en-US" if scene.get("lang")=="en" else "ko-KR"
    base = scene_path.parent
    deck = Presentation()
    deck.slide_width, deck.slide_height = Inches(40 / 3), Inches(7.5)
    deck.core_properties.title = scene["slides"][0]["title"]
    deck.core_properties.author = "Kami-ko"
    for page in scene["slides"]:
        slide = template.blank_slide(deck)
        for el in page["elements"]:
            x, y, w, h = [Inches(el[key] / 96) for key in ("x", "y", "w", "h")]
            if el["kind"] == "text":
                shape = template.add_text(slide, el["text"], x, y, w, h, font="Pretendard", size=el["size"] * .75, bold=el["weight"] >= 600, color=RGBColor.from_string(el["color"][1:]), align={"left":PP_ALIGN.LEFT,"center":PP_ALIGN.CENTER,"right":PP_ALIGN.RIGHT}[el["align"]])
                for para in shape.text_frame.paragraphs:
                    para.line_spacing = 1.3
                    for run in para.runs:
                        font_xml(run._r.get_or_add_rPr(), "a")
            elif el["kind"] == "rect":
                shape = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, x, y, w, h)
                shape.fill.solid()
                shape.fill.fore_color.rgb = RGBColor.from_string(el["color"][1:])
                shape.line.fill.background()
            elif el["kind"] in ("svg", "image"):
                asset = base / el["asset"]
                if el["kind"] == "svg":
                    asset = asset.with_suffix(".png")
                slide.shapes.add_picture(str(asset), x, y, width=w, height=h)
            elif el["kind"] == "table":
                rows = el["rows"]
                table = slide.shapes.add_table(len(rows), len(rows[0]), x, y, w, h).table
                from pptx.oxml.xmlchemy import OxmlElement
                from table_layout import total
                layout = page["table_layout"]
                table.first_row = table.horz_banding = False
                for ri, row in enumerate(rows):
                    table.rows[ri].height = Inches(layout["heights"][ri] / 96)
                    for ci, value in enumerate(row):
                        cell = table.cell(ri, ci)
                        cell.text = str(value)
                        cell.margin_left = Pt(9 if ci else 0)
                        cell.margin_right = Pt(9 if ci+1 < len(row) else 0)
                        cell.margin_top = cell.margin_bottom = Pt(7.5)
                        for edge in ("L", "R", "T", "B"):
                            line = OxmlElement("a:ln" + edge)
                            if edge == "B" or (edge == "T" and total(row)):
                                line.set("w", str(int(Pt(.6 if not ri or edge == "T" else .25))))
                                fill = OxmlElement("a:solidFill")
                                color = OxmlElement("a:srgbClr")
                                color.set("val", "E8E6DC")
                                fill.append(color)
                                line.append(fill)
                            else:
                                line.append(OxmlElement("a:noFill"))
                            cell._tc.get_or_add_tcPr().append(line)
                        cell.fill.solid()
                        cell.fill.fore_color.rgb = RGBColor.from_string("F5F4ED")
                        for para in cell.text_frame.paragraphs:
                            para.alignment = PP_ALIGN.RIGHT if layout["right"][ci] else PP_ALIGN.LEFT
                            para.line_spacing = 1.3
                            for run in para.runs:
                                run.font.name = "Pretendard"
                                run.font.size = Pt(el["size"] * .75)
                                run.font.bold = layout["bold"][ri][ci]
                                run.font.color.rgb = RGBColor.from_string("141413")
                                font_xml(run._r.get_or_add_rPr(), "a")
            else:
                raise ValueError(f"지원하지 않는 slide 요소: {el['kind']}")
        slide.notes_slide.notes_text_frame.text = page["notes"]
        for para in slide.notes_slide.notes_text_frame.paragraphs:
            for run in para.runs:
                run.font.name, run.font.size = "Pretendard", Pt(11)
                font_xml(run._r.get_or_add_rPr(), "a")
    pptx = base / (scene["name"] + ".pptx")
    deck.save(pptx)
    # Rust가 한글 어절 결합을 적용한 PDF 전용 사본을 넘기면 그 사본으로 조판한다.
    pdf_source = Path(sys.argv[4]) if len(sys.argv) > 4 else base / (scene["name"] + ".html")
    pages = render_pdf(pdf_source, base / (scene["name"] + ".pdf"))
    if pages != len(scene["slides"]):
        raise ValueError(f"슬라이드/PDF 페이지 수 불일치: {len(scene['slides'])}/{pages}")
    print(json.dumps({"slides":len(deck.slides),"pdf_pages":pages,"pptx":str(pptx)}, ensure_ascii=False))
elif mode == "compose-images":
    from compose_images import measure
    print(json.dumps([measure(Path(path)) for path in json.load(sys.stdin)], ensure_ascii=False))
elif mode == "compose-office":
    record, target = Path(sys.argv[3]), Path(sys.argv[4])
    if target.suffix == ".docx":
        from compose_docx import write
    else:
        from compose_pptx import write
    print(json.dumps(write(json.loads(record.read_text(encoding="utf-8")), record.parent, target), ensure_ascii=False))
elif mode == "embed-fonts":
    from embed_fonts import embed
    embed(Path(sys.argv[3]), skill / "assets/fonts")
elif mode == "import-fixture":
    from pptx import Presentation
    from pptx.util import Inches
    source, target = Path(sys.argv[3]), Path(sys.argv[4])
    deck = Presentation(source)
    deck.slides[0].shapes.add_textbox(Inches(1), Inches(.3), Inches(5), Inches(.4)).text = "미완성 입력 검증 · 추가 원고"
    deck.slides[0].notes_slide.notes_text_frame.text = "초안 노트: 다음 편집에서 확인할 내용"
    table = deck.slides[0].shapes.add_table(2, 2, Inches(1), Inches(5), Inches(4), Inches(1)).table
    for ri, values in enumerate([["상태", "수량"], ["작성 중", "17"]]):
        for ci, value in enumerate(values): table.cell(ri, ci).text = value
    deck.save(target)
    print(json.dumps({"fixture": str(target), "slides": len(deck.slides)}))
elif mode == "import-pptx":
    from pptx import Presentation
    from pptx.enum.shapes import MSO_SHAPE_TYPE
    source, out = Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    presentation = Presentation(source)
    pages = []
    for number, slide in enumerate(presentation.slides, 1):
        elements = []
        for index, shape in enumerate(slide.shapes):
            if shape.has_text_frame:
                elements.append({"kind":"text","text":shape.text})
            elif shape.has_table:
                elements.append({"kind":"table","rows":[[cell.text for cell in row.cells] for row in shape.table.rows]})
            elif shape.shape_type == MSO_SHAPE_TYPE.PICTURE:
                asset = out / f"slide-{number:03}-{index:03}.{shape.image.ext}"
                asset.write_bytes(shape.image.blob)
                elements.append({"kind":"image","path":asset.name})
            else:
                elements.append({"kind":"unsupported-shape","type":str(shape.shape_type)})
        notes = slide.notes_slide.notes_text_frame.text if slide.has_notes_slide else ""
        pages.append({"number":number,"elements":elements,"notes":notes})
    result = {"source":str(source),"slides":pages}
    (out / "imported.json").write_text(json.dumps(result, ensure_ascii=False, indent=2))
    print(json.dumps({"slides":len(pages),"output":str(out / 'imported.json')},ensure_ascii=False))
elif mode == "inspect":
    import pymupdf
    from PIL import Image, ImageDraw
    from lxml import html
    from docx import Document
    from pptx import Presentation
    from docx_content import body_content
    base = Path(sys.argv[3]).resolve()
    review = base / "verification"
    review.mkdir(exist_ok=True)
    result = {"pdf":[],"docx":[],"pptx":[]}
    for file in sorted(base.glob("*.pdf")):
        pdf = pymupdf.open(file)
        (review / (file.stem + '.pdf-text.txt')).write_text('\n'.join(page.get_text() for page in pdf))
        pages = []
        sheets = {}
        for index, page in enumerate(pdf):
            spans = [s for b in page.get_text("dict")["blocks"] if "lines" in b for line in b["lines"] for s in line["spans"] if s["text"].strip()]
            outside = [s["text"] for s in spans if not page.rect.contains(pymupdf.Rect(s["bbox"]))]
            pix = page.get_pixmap(matrix=pymupdf.Matrix(1.2,1.2), alpha=False)
            dest = review / f"{file.stem}-{index+1:03}.png"
            pix.save(dest)
            im = Image.open(dest).convert("RGB")
            im.thumbnail((400,500))
            group, slot = divmod(index, 12)
            sheet = sheets.setdefault(group, Image.new("RGB", (1600,1560), "#d8d6cd"))
            x, y = (slot % 4)*400, (slot // 4)*520
            sheet.paste(im, (x,y+20))
            ImageDraw.Draw(sheet).text((x+5,y+3), str(index+1), fill="black")
            pages.append({"page":index+1,"size":list(page.rect),"outside":outside,"min_text_pt":min((s["size"] for s in spans),default=None),"text":page.get_text(),"image":dest.name,"fallback_spans":[{"text":s["text"],"font":s["font"]} for s in spans if not any(allowed in s["font"] for allowed in ("Pretendard", "D2Coding"))]})
        for group, sheet in sheets.items():
            sheet.save(review / f"{file.stem}-contact-{group+1:02}.png")
        result["pdf"].append({"file":file.name,"pages":pages,"fonts":sorted({str(font[3]) for page in pdf for font in page.get_fonts()})})
    for file in sorted(base.glob("*.docx")):
        doc = Document(file)
        paragraphs, tables = body_content(doc)
        rows = [[[cell.text for cell in row.cells] for row in table.rows] for table in tables]
        result["docx"].append({"file":file.name,"paragraphs":len(paragraphs),"tables":rows,"images":len(doc.inline_shapes),"fonts":sorted(set(doc.element.xpath(".//w:rFonts/@w:eastAsia")))})
    for file in sorted(base.glob("*.pptx")):
        deck = Presentation(file)
        data = []
        for index, slide in enumerate(deck.slides):
            data.append({"slide":index+1,"text":[shape.text for shape in slide.shapes if shape.has_text_frame],"notes":slide.notes_slide.notes_text_frame.text,"tables":[[[c.text for c in row.cells] for row in s.table.rows] for s in slide.shapes if s.has_table]})
        result["pptx"].append({"file":file.name,"size":[deck.slide_width,deck.slide_height],"slides":data,"fonts":sorted({str(t) for s in deck.slides for t in s.element.xpath(".//a:latin/@typeface|.//a:ea/@typeface|.//a:cs/@typeface")})})
    for file in sorted(base.glob("*.html")):
        if file.name.endswith(".docx-source.html"):
            continue
        tree = html.fromstring(file.read_text(), parser=html.HTMLParser(huge_tree=True))
        from table_layout import inspect_tables
        result.setdefault("html", []).append({"file":file.name,"tables":list(inspect_tables(tree)),"headings":[" ".join(h.itertext()) for h in tree.xpath("//h1|//h2|//h3")],"images":len(tree.xpath("//img|//*[local-name()='svg']"))})
    (review / "inspection.json").write_text(json.dumps(result,ensure_ascii=False,indent=2))
    print(json.dumps({"inspection":str(review/'inspection.json'),"pdf_pages":sum(len(p['pages']) for p in result['pdf']),"outside":sum(len(p['outside']) for pdf in result['pdf'] for p in pdf['pages'])},ensure_ascii=False))
elif mode == "contact-images":
    # Pillow의 래스터 합성 경계. 파일 선택·검증 단위 편성은 호출하는 Rust가 맡는다.
    from PIL import Image, ImageDraw
    items = json.load(sys.stdin)
    target = Path(sys.argv[3])
    sheet = Image.new("RGB", (1560, 1240), "#d8d6cd")
    for index, item in enumerate(items):
        if index >= 4:
            raise ValueError("검수 시트는 최대 네 장")
        im = Image.open(item["path"]).convert("RGB")
        im.thumbnail((780, 590))
        x, y = (index % 2) * 780, (index // 2) * 620
        sheet.paste(im, (x, y + 26))
        ImageDraw.Draw(sheet).text((x+8, y+6), item["label"], fill="black")
    sheet.save(target)
    print(json.dumps({"image":str(target),"items":len(items)}))
else:
    raise ValueError(f"지원하지 않는 라이브러리 명령: {mode}")
