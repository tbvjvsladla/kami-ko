"""Ordered report paragraphs, including embedded math and verbatim code."""
import json
import math
import re
import subprocess
from xml.etree import ElementTree

from math_render import _render_svg


def normalize(blocks):
    # Merge formatting runs without collapsing code indentation or picture boundaries.
    result = []
    for block in blocks:
        if isinstance(block, dict):
            result.append(block)
            continue
        parts = []
        for part in block:
            if isinstance(part, str):
                if parts and isinstance(parts[-1], str):
                    parts[-1] += part
                else:
                    parts.append(part)
            else:
                parts.append(part)
        result.append([s.strip() if isinstance(s, str) else s for s in parts
                       if not isinstance(s, str) or s.strip()])
    return result


def manuscript(node):
    if isinstance(node, list):
        for child in node:
            yield from manuscript(child)
    elif isinstance(node, dict):
        if node.get("t") == "Math":
            mode, tex = node["c"]
            yield {"tex": tex, "display": mode["t"] == "DisplayMath"}
        elif node.get("t") == "CodeBlock":
            yield {"code": node["c"][1]}
        else:
            for value in node.values():
                yield from manuscript(value)


def report_blocks(item, path, substitute):
    blocks, formulas, contents, visuals = [], [], [], []
    for entry in item["text"]:
        if isinstance(entry, str):
            blocks.append([substitute(entry)])
        elif isinstance(entry, list) and entry:
            parts = []
            for part in entry:
                if isinstance(part, str):
                    parts.append(substitute(part))
                elif set(part) == {"tex", "display"} and part["tex"].strip() and type(part["display"]) is bool:
                    parts.append({"math": len(formulas)})
                    formulas.append(part)
                    contents.append(part)
                else:
                    raise ValueError("facts.json invalid math")
            blocks.append(parts)
        elif isinstance(entry, dict) and set(entry) == {"code"} and entry["code"].strip():
            contents.append(entry)
            blocks.append(entry)
        elif isinstance(entry, dict) and set(entry) == {"visual"}:
            blocks.append([{"visual": len(visuals)}])
            visuals.append(entry["visual"])
        else:
            raise ValueError("facts.json invalid report block")
    if visuals != item["visuals"]:
        raise ValueError("facts.json visual order")
    ast = json.loads(path.read_text(encoding="utf8"))
    if list(manuscript(ast["blocks"])) != contents:
        raise ValueError("report manuscript math/code mismatch")
    return normalize(blocks), _render_svg(formulas) if formulas else []


def math_images(fragment):
    for svg in re.findall(r"<svg\b.*?</svg>", fragment, re.S):
        root = ElementTree.fromstring(svg)
        _, _, w, h = map(float, root.attrib["viewBox"].split())
        # Match report.rs office_html rounding and Word's EMUs at 96 dpi.
        width = min(600, max(5, w * 14 / 1000))
        size = tuple(str(math.floor(n + 0.5) * 9525) for n in (width, width * h / w))
        pixels = math.ceil(width * 4)
        png = subprocess.check_output(["rsvg-convert", "-w", str(pixels)], input=svg.encode(), timeout=45)
        yield png, size


def check_math_size(blip, size):
    from docx.oxml.ns import qn
    drawing = next(blip.iterancestors(qn("w:drawing")), None)
    if drawing is None or list(drawing.iter(qn("a:srcRect"))):
        raise ValueError("DOCX missing or cropped math drawing")
    for tag in ("wp:extent", "a:ext"):
        extents = list(drawing.iter(qn(tag)))
        if len(extents) != 1 or (extents[0].get("cx"), extents[0].get("cy")) != size:
            raise ValueError("DOCX math extent mismatch")


def docx_blocks(doc):
    from docx.oxml.ns import qn
    for p in doc.paragraphs:
        if p.style.name == "Source Code":
            yield {"code": p.text}
            continue
        parts = []
        for node in p._p.xpath(".//w:t|.//w:br|.//w:tab|.//a:blip"):
            if node.tag == qn("a:blip"):
                parts.append(doc.part.related_parts[node.get(qn("r:embed"))].blob)
            else:
                parts.append(node.text or " ")
        if p.text.strip() or any(isinstance(x, bytes) for x in parts):
            yield parts


def verify_docx(doc, blocks, fragments, pictures):
    images = [list(math_images(fragment)) for fragment in fragments]
    sizes = []
    expected = []
    for block in blocks:
        if isinstance(block, dict):
            expected.append(block)
            continue
        parts = []
        for part in block:
            if isinstance(part, str):
                parts.append(part)
            elif "math" in part:
                for png, size in images[part["math"]]:
                    parts.append(png)
                    sizes.append(size)
            else:
                parts.append(pictures[part["visual"]])
                sizes.append(None)
        expected.append(parts)
    if normalize(docx_blocks(doc)) != expected:
        raise ValueError("DOCX paragraph, code or embedded picture mismatch")
    for blip, size in zip(doc.element.xpath(".//a:blip"), sizes, strict=True):
        if size is not None:
            check_math_size(blip, size)
    return [part for block in expected for part in block if isinstance(part, bytes)]
