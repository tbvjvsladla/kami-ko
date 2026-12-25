"""완성한 DOCX·PPTX에 배포용 Pretendard Regular·Bold 전체를 내장한다.

Word는 난독화한 `odttf`(ECMA-376 Part 4)를, PowerPoint는 압축과 XOR이 없는 EOT 2.1을 읽는다.
글꼴과 그것을 가리키는 파트만 바꾸고 문서의 내용은 건드리지 않는다.
"""
from pathlib import Path
import struct
import uuid
import zipfile

from fontTools.misc import sstruct
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import O_S_2f_2
from lxml import etree

FAMILY = "Pretendard"
FACES = ("Regular", "Bold")
# GDI의 HANGUL_CHARSET. 이름만 적은 `w:font`의 내장 글꼴은 Word가 무시한다.
HANGUL_CHARSET = "81"

_W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
_P = "http://schemas.openxmlformats.org/presentationml/2006/main"
_R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
_REL = "http://schemas.openxmlformats.org/package/2006/relationships"
_CT = "http://schemas.openxmlformats.org/package/2006/content-types"

# CT_Settings에서 embedTrueTypeFonts보다 앞에 와야 하는 요소.
_BEFORE_EMBED_SETTING = (
    "writeProtection",
    "view",
    "zoom",
    "removePersonalInformation",
    "removeDateAndTime",
    "doNotDisplayPageBoundaries",
    "displayBackgroundShape",
    "printPostScriptOverText",
    "printFractionalCharacterWidth",
    "printFormsData",
)


def _to_xml(element):
    return etree.tostring(element, xml_declaration=True, encoding="UTF-8", standalone=True)


def _panose(os2):
    return sstruct.pack(O_S_2f_2.panoseFormat, os2.panose)


def _unicode_ranges(os2):
    return os2.ulUnicodeRange1, os2.ulUnicodeRange2, os2.ulUnicodeRange3, os2.ulUnicodeRange4


def _code_pages(os2):
    return os2.ulCodePageRange1, os2.ulCodePageRange2


def _obfuscate(data, key):
    """앞 32바이트를 뒤집은 GUID와 XOR한다."""
    mask = key.bytes[::-1] * 2
    return bytes(a ^ b for a, b in zip(data[:32], mask, strict=True)) + data[32:]


def _to_eot(path):
    """TrueType 파일을 EOT 2.1 머리로 감싼다."""
    data = path.read_bytes()
    with TTFont(path) as font:
        os2, names = font["OS/2"], font["name"]
        header = struct.pack("<III", len(data), 0x00020001, 0)
        header += _panose(os2)
        # Charset(DEFAULT), Italic, Weight, fsType, MagicNumber
        header += struct.pack("<BBIHH", 1, 0, os2.usWeightClass, os2.fsType, 0x504C)
        header += struct.pack("<6I", *_unicode_ranges(os2), *_code_pages(os2))
        header += struct.pack("<I16xH", font["head"].checkSumAdjustment, 0)
        # FamilyName, StyleName, VersionName, FullName
        for name_id in (1, 2, 5, 4):
            value = (names.getDebugName(name_id) or "").encode("utf-16-le")
            header += struct.pack("<H", len(value)) + value + b"\0\0"
    # RootString은 비운다.
    header += struct.pack("<H", 0)
    return struct.pack("<I", 4 + len(header) + len(data)) + header + data


def _add_relationships(parts, name, targets):
    if name in parts:
        root = etree.fromstring(parts[name])
    else:
        root = etree.Element(f"{{{_REL}}}Relationships", nsmap={None: _REL})
    for key, target in targets.items():
        etree.SubElement(root, f"{{{_REL}}}Relationship", Id=key, Type=f"{_R}/font", Target=target)
    parts[name] = _to_xml(root)


def _add_default_type(parts, extension, content_type):
    types = etree.fromstring(parts["[Content_Types].xml"])
    types.insert(0, etree.Element(f"{{{_CT}}}Default", Extension=extension, ContentType=content_type))
    parts["[Content_Types].xml"] = _to_xml(types)


def _describe_docx_font(table, path, family=FAMILY, pitch="variable"):
    """글꼴 표에 지정한 글꼴 항목을 하나만 두고 Word가 요구하는 특성을 적는다."""
    for entry in table.findall(f"{{{_W}}}font[@{{{_W}}}name='{family}']"):
        table.remove(entry)
    with TTFont(path) as font:
        os2 = font["OS/2"]
        details = {
            "panose1": _panose(os2).hex().upper(),
            "charset": HANGUL_CHARSET,
            "family": "auto",
            "pitch": pitch,
        }
        keys = ("usb0", "usb1", "usb2", "usb3", "csb0", "csb1")
        values = (*_unicode_ranges(os2), *_code_pages(os2))
        signature = {f"{{{_W}}}{key}": f"{value:08X}" for key, value in zip(keys, values, strict=True)}
    entry = etree.SubElement(table, f"{{{_W}}}font", {f"{{{_W}}}name": family})
    for name, value in details.items():
        etree.SubElement(entry, f"{{{_W}}}{name}", {f"{{{_W}}}val": value})
    etree.SubElement(entry, f"{{{_W}}}sig", signature)
    return entry


def _embed_docx(parts, fonts, font_folder=None):
    table = etree.fromstring(parts["word/fontTable.xml"])
    entry = _describe_docx_font(table, fonts["Regular"], family=FAMILY, pitch="variable")
    targets = {}
    for face, path in fonts.items():
        key, relationship = uuid.uuid4(), f"rIdKami{face}"
        targets[relationship] = f"fonts/{FAMILY}-{face}.odttf"
        parts["word/" + targets[relationship]] = _obfuscate(path.read_bytes(), key)
        reference = {f"{{{_R}}}id": relationship, f"{{{_W}}}fontKey": f"{{{str(key).upper()}}}"}
        etree.SubElement(entry, f"{{{_W}}}embed{face}", reference)
    uses_d2 = b"D2Coding" in parts.get("word/document.xml", b"") or b"D2Coding" in parts.get(
        "word/styles.xml", b""
    )
    if uses_d2 and font_folder is not None:
        d2_fonts = {face: font_folder / f"D2Coding-{face}.ttf" for face in FACES}
        if all(path.is_file() for path in d2_fonts.values()):
            d2_entry = _describe_docx_font(table, d2_fonts["Regular"], family="D2Coding", pitch="fixed")
            for face, path in d2_fonts.items():
                key, relationship = uuid.uuid4(), f"rIdKamiD2Coding{face}"
                targets[relationship] = f"fonts/D2Coding-{face}.odttf"
                parts["word/" + targets[relationship]] = _obfuscate(path.read_bytes(), key)
                reference = {f"{{{_R}}}id": relationship, f"{{{_W}}}fontKey": f"{{{str(key).upper()}}}"}
                etree.SubElement(d2_entry, f"{{{_W}}}embed{face}", reference)
    parts["word/fontTable.xml"] = _to_xml(table)
    _add_relationships(parts, "word/_rels/fontTable.xml.rels", targets)
    _add_default_type(parts, "odttf", "application/vnd.openxmlformats-officedocument.obfuscatedFont")

    settings = etree.fromstring(parts["word/settings.xml"])
    before = {f"{{{_W}}}{name}" for name in _BEFORE_EMBED_SETTING}
    position = sum(child.tag in before for child in settings)
    settings.insert(position, etree.Element(f"{{{_W}}}embedTrueTypeFonts"))
    parts["word/settings.xml"] = _to_xml(settings)


def _embed_pptx(parts, fonts):
    presentation = etree.fromstring(parts["ppt/presentation.xml"])
    fonts_list = etree.Element(f"{{{_P}}}embeddedFontLst")
    entry = etree.SubElement(fonts_list, f"{{{_P}}}embeddedFont")
    etree.SubElement(entry, f"{{{_P}}}font", typeface=FAMILY)
    targets = {}
    for face, path in fonts.items():
        relationship = f"rIdKami{face}"
        targets[relationship] = f"fonts/{FAMILY}-{face}.fntdata"
        parts["ppt/" + targets[relationship]] = _to_eot(path)
        etree.SubElement(entry, f"{{{_P}}}{face.lower()}", {f"{{{_R}}}id": relationship})
    presentation.find(f"{{{_P}}}notesSz").addnext(fonts_list)
    presentation.set("embedTrueTypeFonts", "1")
    parts["ppt/presentation.xml"] = _to_xml(presentation)
    _add_relationships(parts, "ppt/_rels/presentation.xml.rels", targets)
    _add_default_type(parts, "fntdata", "application/x-fontdata")


EMBEDDERS = {".docx": _embed_docx, ".pptx": _embed_pptx}


def embed(target: Path, font_folder: Path) -> None:
    """Office 파일 하나를 글꼴이 내장된 것으로 바꿔 쓴다.

    Args:
        target: 고칠 DOCX 또는 PPTX.
        font_folder: 배포용 Pretendard TTF가 있는 폴더.
    """
    with zipfile.ZipFile(target) as package:
        parts = {name: package.read(name) for name in package.namelist()}
    embedder = EMBEDDERS[target.suffix]
    fonts = {face: font_folder / f"{FAMILY}-{face}.ttf" for face in FACES}
    if target.suffix == ".docx":
        embedder(parts, fonts, font_folder=font_folder)
    else:
        embedder(parts, fonts)
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as package:
        for name, data in parts.items():
            package.writestr(name, data)
