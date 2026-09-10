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


def font_xml(properties, prefix="w"):
    """OOXML의 동아시아 글꼴까지 지정해 Office 테마 대체를 방지한다."""
    if prefix == "w":
        from docx.oxml import OxmlElement
        from docx.oxml.ns import qn
        fonts = properties.find(qn("w:rFonts"))
        if fonts is None:
            fonts = OxmlElement("w:rFonts")
            properties.insert(0, fonts)
        for key in ("ascii", "hAnsi", "eastAsia", "cs"):
            fonts.set(qn("w:" + key), "Pretendard")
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
            node.set("typeface", "Pretendard")
            properties.append(node)


if mode in ("paths", "doctor"):
    import pypandoc
    pandoc = Path(pypandoc.__file__).parent / "files" / ("pandoc.exe" if os.name == "nt" else "pandoc")
    result = {"python": sys.executable, "prefix": sys.prefix, "pandoc": str(pandoc)}
    if not Path(sys.prefix).resolve().is_relative_to(runtime):
        raise RuntimeError("프로젝트 uv 환경 밖의 Python입니다")
    if mode == "doctor":
        import importlib
        result["modules"] = {}
        for name, dist in [("weasyprint", "weasyprint"), ("pypdf", "pypdf"), ("pptx", "python-pptx"), ("docx", "python-docx"), ("fitz", "pymupdf"), ("PIL", "pillow"), ("lxml", "lxml"), ("jsonschema", "jsonschema"), ("pypandoc", "pypandoc-binary"), ("pygments", "pygments")]:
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
elif mode == "render-pdf":
    from render import render_pdf
    print(json.dumps({"pages": render_pdf(Path(sys.argv[3]), Path(sys.argv[4]))}))
elif mode == "check-content":
    from content import validate_content_file, coverage_issues
    from html_visibility import visible_html_text
    contract = json.loads(Path(sys.argv[3]).read_text())
    kind, issues = validate_content_file(contract)
    raw = Path(sys.argv[4]).read_text()
    coverage, checked, skipped = coverage_issues(contract["content"], visible_html_text(raw))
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
    doc = Document(target)
    for section in doc.sections:
        section.page_width, section.page_height = Mm(210), Mm(297)
        section.top_margin, section.bottom_margin = Mm(20), Mm(22)
        section.left_margin = section.right_margin = Mm(22)
    for style in doc.styles:
        if hasattr(style, "font"):
            style.font.name = "Pretendard"
            font_xml(style.element.get_or_add_rPr())
    normal = doc.styles["Normal"]
    normal.font.size = Pt(10.5)
    normal.font.color.rgb = RGBColor.from_string("141413")
    normal.paragraph_format.line_spacing = 1.45
    normal.paragraph_format.space_after = Pt(7)
    for name, size in [("Title", 28), ("Heading 1", 21), ("Heading 2", 16), ("Heading 3", 12)]:
        style = doc.styles[name]
        style.font.size = Pt(size)
        style.font.color.rgb = RGBColor.from_string("1B365D")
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
        if table.rows:
            repeat = OxmlElement("w:tblHeader")
            table.rows[0]._tr.get_or_add_trPr().append(repeat)
        for row in table.rows:
            for cell in row.cells:
                for para in cell.paragraphs:
                    para.paragraph_format.space_after = Pt(4)
                    for run in para.runs:
                        run.font.size = Pt(9.5)
                        font_xml(run._r.get_or_add_rPr())
    for element in doc.element.xpath(".//w:rPr"):
        font_xml(element)
    doc.save(target)
    print(json.dumps({"docx":str(target),"tables":len(doc.tables),"paragraphs":len(doc.paragraphs)}))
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
                for ri, row in enumerate(rows):
                    for ci, value in enumerate(row):
                        cell = table.cell(ri, ci)
                        cell.text = str(value)
                        cell.fill.solid()
                        cell.fill.fore_color.rgb = RGBColor.from_string("F5F4ED")
                        for para in cell.text_frame.paragraphs:
                            for run in para.runs:
                                run.font.name = "Pretendard"
                                run.font.size = Pt(el["size"] * .75)
                                run.font.bold = ri == 0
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
    pages = render_pdf(base / (scene["name"] + ".html"), base / (scene["name"] + ".pdf"))
    if pages != len(scene["slides"]):
        raise ValueError(f"슬라이드/PDF 페이지 수 불일치: {len(scene['slides'])}/{pages}")
    print(json.dumps({"slides":len(deck.slides),"pdf_pages":pages,"pptx":str(pptx)}, ensure_ascii=False))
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
    import fitz
    from PIL import Image, ImageDraw
    from lxml import html
    from docx import Document
    from pptx import Presentation
    base = Path(sys.argv[3]).resolve()
    review = base / "verification"
    review.mkdir(exist_ok=True)
    result = {"pdf":[],"docx":[],"pptx":[]}
    for file in sorted(base.glob("*.pdf")):
        pdf = fitz.open(file)
        (review / (file.stem + '.pdf-text.txt')).write_text('\n'.join(page.get_text() for page in pdf))
        pages = []
        sheets = {}
        row_height = min(500, round(400 * pdf[0].rect.height / pdf[0].rect.width)) + 24
        for index, page in enumerate(pdf):
            spans = [s for b in page.get_text("dict")["blocks"] if "lines" in b for line in b["lines"] for s in line["spans"] if s["text"].strip()]
            outside = [s["text"] for s in spans if not page.rect.contains(fitz.Rect(s["bbox"]))]
            pix = page.get_pixmap(matrix=fitz.Matrix(1.2,1.2), alpha=False)
            dest = review / f"{file.stem}-{index+1:03}.png"
            pix.save(dest)
            im = Image.open(dest).convert("RGB")
            im.thumbnail((400,row_height-24))
            group, slot = divmod(index, 12)
            sheet = sheets.setdefault(group, Image.new("RGB", (1600,3*row_height), "#d8d6cd"))
            x, y = (slot % 4)*400, (slot // 4)*row_height
            sheet.paste(im, (x,y+20))
            ImageDraw.Draw(sheet).text((x+5,y+3), str(index+1), fill="black")
            pages.append({"page":index+1,"size":list(page.rect),"outside":outside,"min_text_pt":min((s["size"] for s in spans),default=None)})
        for group, sheet in sheets.items():
            count = min(12, len(pdf) - group * 12)
            sheet = sheet.crop((0, 0, 1600, ((count + 3) // 4) * row_height))
            sheet.save(review / f"{file.stem}-contact-{group+1:02}.png")
        result["pdf"].append({"file":file.name,"pages":pages,"fonts":sorted({str(font[3]) for page in pdf for font in page.get_fonts()})})
    for file in sorted(base.glob("*.docx")):
        doc = Document(file)
        rows = [[[cell.text for cell in row.cells] for row in table.rows] for table in doc.tables]
        result["docx"].append({"file":file.name,"paragraphs":len(doc.paragraphs),"tables":rows,"images":len(doc.inline_shapes),"fonts":sorted(set(doc.element.xpath(".//w:rFonts/@w:eastAsia")))})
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
        result.setdefault("html", []).append({"file":file.name,"tables":[[[" ".join(cell.itertext()).strip() for cell in row.xpath("./th|./td")] for row in table.xpath(".//tr")] for table in tree.xpath("//table")],"headings":[" ".join(h.itertext()) for h in tree.xpath("//h1|//h2|//h3")],"images":len(tree.xpath("//img|//*[local-name()='svg']"))})
    (review / "inspection.json").write_text(json.dumps(result,ensure_ascii=False,indent=2))
    print(json.dumps({"inspection":str(review/'inspection.json'),"pdf_pages":sum(len(p['pages']) for p in result['pdf']),"outside":sum(len(p['outside']) for pdf in result['pdf'] for p in pdf['pages'])},ensure_ascii=False))
else:
    raise ValueError(f"지원하지 않는 라이브러리 명령: {mode}")
