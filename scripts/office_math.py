"""Editable report math, with a per-formula SVG-derived PNG fallback."""
from functools import lru_cache
from io import BytesIO
import json
import math
import os
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile

from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from lxml import etree
import pypandoc

from report_math import TOKEN, resolve_blocks

PANDOC = Path(pypandoc.__file__).parent / "files" / ("pandoc.exe" if os.name == "nt" else "pandoc")


@lru_cache(maxsize=512)
def convert(tex, display, version):
    tags = []

    def strip(match):
        command, value = match.groups()
        if command == "label":
            return ""
        if command in ("tag", "tag*"):
            value = value.replace(r"\_", "_")
            tags.append(value if command == "tag*" else f"({value})")
            return ""
        return match[0]

    source = TOKEN.sub(strip, tex)
    if len(tags) > 1 or (tags and (not re.fullmatch(r"[\w.:+() -]+", tags[0])
                                  or r"\begin{" in source)):
        return None, "complex equation numbering"
    mode = "DisplayMath" if display else "InlineMath"
    node = {"t": "Math", "c": [{"t": mode}, source]}
    ast = {"pandoc-api-version": version, "meta": {}, "blocks": [{"t": "Para", "c": [node]}]}
    result = subprocess.run([PANDOC, "-f", "json", "-t", "docx", "-o", "-"], check=True,
                            input=json.dumps(ast).encode(), capture_output=True, timeout=45)
    with ZipFile(BytesIO(result.stdout)) as archive:
        root = etree.fromstring(archive.read("word/document.xml"))
    equations = list(root.iter(qn("m:oMath")))
    if result.stderr.strip():
        return None, "Pandoc warning: " + result.stderr.decode(errors="replace").strip()[:240]
    if len(equations) != 1 or list(root.iter(qn("w:t"))):
        return None, "missing or partial OMML"
    equation = equations[0]
    if not any(t.text for t in equation.iter(qn("m:t"))):
        return None, "empty OMML"
    if tags:
        run = etree.SubElement(equation, qn("m:r"))
        etree.SubElement(etree.SubElement(run, qn("m:rPr")), qn("m:nor"))
        etree.SubElement(run, qn("m:t")).text = "\u2003" + tags[0]
    if display:
        equation = equation.getparent()
        if equation.tag != qn("m:oMathPara"):
            return None, "missing display structure"
    return etree.tostring(equation), None


def office_math(item, version, points):
    raw, reason = convert(item["tex"], item["display"], tuple(version))
    if reason:
        return None, reason
    equation = etree.fromstring(raw)
    for run in equation.iter(qn("m:r")):
        props = OxmlElement("w:rPr")
        size = etree.SubElement(props, qn("w:sz"))
        size.set(qn("w:val"), str(round(points * 2)))
        run.insert(1 if run.find(qn("m:rPr")) is not None else 0, props)
    return equation, None


def dimensions(svg, points, display):
    _, y, width, height = map(float, etree.fromstring(svg).get("viewBox").split())
    scale = min(points / 1000, 166 * 72 / 25.4 / width)
    size = tuple(str(round(n * scale * 12700)) for n in (width, height))
    position = 0 if display else round(-2 * (height + y) * scale)
    pixels = math.ceil(min(600, max(5, width * 14 / 1000)) * 4)
    return size, str(position), pixels


def apply_math(doc, folder):
    ast = json.loads((folder / "document.json").read_text(encoding="utf8"))
    formulas = resolve_blocks(ast["blocks"])
    if not formulas:
        return []
    drawings = [d for d in doc.element.xpath(".//w:drawing")
                if re.fullmatch(r"수식 \d+", d.find(".//" + qn("wp:docPr")).get("descr", ""))
                and re.search(r"math-\d+\.png$", d.find(".//" + qn("pic:cNvPr")).get("descr", ""))]
    fonts = {style.style_id: style.font.size for style in doc.styles if hasattr(style, "font")}
    records = []
    for i, (drawing, item) in enumerate(zip(drawings, formulas, strict=True), 1):
        name = f"수식 {i}"
        if drawing.find(".//" + qn("wp:docPr")).get("descr") != name:
            raise ValueError(f"DOCX math order: {name}")
        run = drawing.getparent()
        paragraph = next(run.iterancestors(qn("w:p")))
        style = paragraph.xpath("./w:pPr/w:pStyle/@w:val")
        font = (fonts.get(style[0]) if style else None) or doc.styles["Normal"].font.size
        direct = run.xpath("./w:rPr/w:sz/@w:val")
        points = int(direct[0]) / 2 if direct else font.pt
        equation, reason = office_math(item, ast["pandoc-api-version"], points)
        if item["display"]:
            props = paragraph.get_or_add_pPr()
            props.get_or_add_jc().set(qn("w:val"), "center")
        if reason:
            svg = (folder / "assets" / f"math-{i:03}.svg").read_bytes()
            size, position, _ = dimensions(svg, points, item["display"])
            for tag in ("wp:extent", "a:ext"):
                extent = drawing.find(".//" + qn(tag))
                extent.set("cx", size[0])
                extent.set("cy", size[1])
            etree.SubElement(run.get_or_add_rPr(), qn("w:position")).set(qn("w:val"), position)
            records.append(dict(id=i, format="png", reason=reason))
        else:
            if len(run) != 2 or run.find(qn("w:rPr")) is None:
                raise ValueError(f"unexpected mixed drawing run: {name}")
            run.getparent().replace(run, equation)
            records.append(dict(id=i, format="omml"))
    return records
