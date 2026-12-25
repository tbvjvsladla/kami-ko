"""Deterministic VS Code Light+/Dark+ SVG code-block visual card generator and drift checker.

Generates pure presentation-attribute SVGs for the 55th kami-visual type (`code-block`),
sharing the single color source of truth in `vscode_theme.py` and the 3-tier language
highlighter in `highlight.py`. Uses Pillow ImageFont with bundled D2Coding TTF at 4x
resolution (with a 5% renderer safety margin) for exact wrapping and right-aligned
`→` Korean annotation column layout.
"""
from __future__ import annotations

from collections.abc import Mapping
from html import escape as xml_escape
import json
from pathlib import Path
import re
import sys
from typing import Any

from lxml import etree
from PIL import ImageFont

import highlight
import vscode_theme

SVG_NS = "http://www.w3.org/2000/svg"
SVG_TAG = f"{{{SVG_NS}}}svg"
XML_SPACE_ATTR = "{http://www.w3.org/XML/1998/namespace}space"
_TEXT_PRESERVE_TAGS: frozenset[str] = frozenset({
    f"{{{SVG_NS}}}text",
    f"{{{SVG_NS}}}tspan",
    f"{{{SVG_NS}}}title",
    f"{{{SVG_NS}}}desc",
})
_FLOAT_EPS = 1e-6

ALLOWED_SPEC_KEYS: frozenset[str] = frozenset({
    "code",
    "language",
    "theme",
    "mode",
    "shell",
    "prompt",
    "title",
    "line_numbers",
    "highlight_lines",
    "annotations",
    "size",
})
ALLOWED_ANNOTATION_KEYS: frozenset[str] = frozenset({"line", "text"})
VALID_MODES: tuple[str, str] = ("code", "terminal")
VALID_SHELLS: tuple[str, str] = ("ubuntu-bash", "powershell")
VALID_SIZES: tuple[str, str] = ("normal", "compact")

SIZE_PROFILES: dict[str, dict[str, float]] = {
    "normal": {
        "width": 960.0,
        "code_font_size": 20.0,
        "line_height": 30.0,
        "title_font_size": 18.0,
        "badge_font_size": 18.0,
        "header_height": 46.0,
        "pad_x": 24.0,
        "pad_top": 18.0,
        "pad_bottom": 20.0,
        "radius": 12.0,
    },
    "compact": {
        "width": 720.0,
        "code_font_size": 18.0,
        "line_height": 27.0,
        "title_font_size": 18.0,
        "badge_font_size": 18.0,
        "header_height": 44.0,
        "pad_x": 20.0,
        "pad_top": 16.0,
        "pad_bottom": 18.0,
        "radius": 10.0,
    },
}

LANGUAGE_DISPLAY_NAMES: dict[str, str] = {
    "bash": "Bash",
    "powershell": "PowerShell",
    "python": "Python",
    "rust": "Rust",
    "typescript": "TypeScript",
    "javascript": "JavaScript",
    "json": "JSON",
    "yaml": "YAML",
    "toml": "TOML",
    "sql": "SQL",
    "diff": "Diff",
    "dockerfile": "Dockerfile",
    "html": "HTML",
    "css": "CSS",
    "go": "Go",
    "c": "C",
    "cpp": "C++",
    "text": "Text",
}

SHELL_DISPLAY_NAMES: dict[str, str] = {
    "ubuntu-bash": "Ubuntu · bash",
    "powershell": "PowerShell",
}

_UBUNTU_PROMPT_LINE_RE = re.compile(
    r"^(?P<uh>[A-Za-z0-9._-]+@[A-Za-z0-9._-]+)(?P<sep>:)(?P<path>[^\s$#]+)(?P<sym>[$#])(?P<sp>\s+)(?P<cmd>.*)$"
)
_SIMPLE_BASH_PROMPT_LINE_RE = re.compile(
    r"^(?P<sym>[$#])(?P<sp>\s+)(?P<cmd>.*)$"
)
_PWSH_PROMPT_LINE_RE = re.compile(
    r"^(?P<prefix>PS)(?P<sp1>\s+)(?P<path>[^>]+)(?P<sym>>)(?P<sp2>\s*)(?P<cmd>.*)$"
)
_PWSH_SHORT_PROMPT_LINE_RE = re.compile(
    r"^(?P<prefix>PS)(?P<sym>>)(?P<sp2>\s*)(?P<cmd>.*)$"
)
_UBUNTU_PROMPT_ONLY_RE = re.compile(
    r"^(?P<uh>[^:@\s]+@[^:\s]+)(?P<sep>:)(?P<path>[^\s$#]+)(?P<sym>[$#])(?P<trail>\s*)$"
)
_PWSH_PROMPT_ONLY_RE = re.compile(
    r"^(?P<prefix>PS)(?P<sp>\s+)(?P<path>[^>]+)(?P<sym>>)(?P<trail>\s*)$"
)
_PWSH_SHORT_PROMPT_ONLY_RE = re.compile(
    r"^(?P<prefix>PS)(?P<sym>>)(?P<trail>\s*)$"
)
_TOKEN_UNIT_RE = re.compile(r"\S+|\s+")

_FONT_CACHE: dict[tuple[str, int], ImageFont.FreeTypeFont] = {}
_FONTS_DIR = Path(__file__).resolve().parents[1] / "assets" / "fonts"


def _load_font(filename: str, size_px: float) -> ImageFont.FreeTypeFont:
    pixel_size = round(size_px * 4)
    key = (filename, pixel_size)
    font = _FONT_CACHE.get(key)
    if font is None:
        path = _FONTS_DIR / filename
        if not path.is_file():
            raise FileNotFoundError(f"번들 폰트를 찾지 못했습니다: {path}")
        font = ImageFont.truetype(str(path), pixel_size)
        _FONT_CACHE[key] = font
    return font


def _measure_px(text: str, font: ImageFont.FreeTypeFont) -> float:
    if not text:
        return 0.0
    # 4x resolution measurement with 5% renderer safety margin (matches table_layout.py).
    return float(font.getlength(text)) / (4.0 * 0.95)


def _fmt(value: float) -> str:
    rounded = round(value, 2)
    if abs(rounded) < 1e-9:
        return "0"
    if float(int(rounded)) == rounded:
        return str(int(rounded))
    return f"{rounded:.2f}".rstrip("0").rstrip(".")


def normalize_spec(spec: Mapping[str, Any]) -> dict[str, Any]:
    """Validate and canonicalize a code-block JSON spec."""
    if not isinstance(spec, Mapping):
        raise ValueError("코드블록 스펙은 JSON 객체여야 합니다")

    unknown = sorted(set(spec.keys()) - ALLOWED_SPEC_KEYS)
    if unknown:
        raise ValueError(f"알 수 없는 코드블록 스펙 필드: {', '.join(unknown)}")

    raw_code = spec.get("code")
    if not isinstance(raw_code, str) or not raw_code.strip():
        raise ValueError("code는 비어 있지 않은 문자열이어야 합니다")
    code = raw_code.replace("\r\n", "\n").replace("\r", "\n")
    if code.endswith("\n"):
        code = code[:-1]
    if not code.strip():
        raise ValueError("code는 비어 있지 않은 문자열이어야 합니다")
    num_lines = len(code.split("\n"))

    raw_lang = spec.get("language", "text")
    if raw_lang is None:
        raw_lang = "text"
    if not isinstance(raw_lang, str):
        raise ValueError("language는 문자열이어야 합니다")
    language = vscode_theme.canonical_language(raw_lang)

    raw_theme = spec.get("theme", "dark")
    if raw_theme is None:
        raw_theme = "dark"
    if not isinstance(raw_theme, str):
        raise ValueError("theme은 'dark' 또는 'light' 문자열이어야 합니다")
    theme = raw_theme.strip().lower()
    if theme not in vscode_theme.VALID_THEMES:
        raise ValueError(f"지원하지 않는 theme (dark 또는 light 필요): {raw_theme!r}")

    raw_mode = spec.get("mode", "code")
    if raw_mode is None:
        raw_mode = "code"
    if not isinstance(raw_mode, str):
        raise ValueError("mode는 'code' 또는 'terminal' 문자열이어야 합니다")
    mode = raw_mode.strip().lower()
    if mode not in VALID_MODES:
        raise ValueError(f"지원하지 않는 mode (code 또는 terminal 필요): {raw_mode!r}")

    raw_shell = spec.get("shell")
    shell: str | None = None
    if mode == "terminal":
        if raw_shell is None:
            shell = "ubuntu-bash"
        else:
            if not isinstance(raw_shell, str):
                raise ValueError("shell은 문자열이어야 합니다")
            shell = raw_shell.strip().lower()
            if shell not in VALID_SHELLS:
                raise ValueError(
                    f"지원하지 않는 shell (ubuntu-bash 또는 powershell 필요): {raw_shell!r}"
                )
    elif raw_shell is not None:
        raise ValueError("shell은 mode='terminal'에서만 지정할 수 있습니다")

    raw_prompt = spec.get("prompt")
    prompt: str | None = None
    if raw_prompt is not None:
        if mode != "terminal":
            raise ValueError("prompt는 mode='terminal'에서만 지정할 수 있습니다")
        if not isinstance(raw_prompt, str) or not raw_prompt.strip():
            raise ValueError("prompt는 비어 있지 않은 문자열이어야 합니다")
        prompt = raw_prompt.strip()

    raw_title = spec.get("title")
    title: str | None = None
    if raw_title is not None:
        if not isinstance(raw_title, str):
            raise ValueError("title은 문자열이어야 합니다")
        stripped_title = raw_title.strip()
        if stripped_title:
            title = stripped_title

    raw_line_numbers = spec.get("line_numbers", False)
    if type(raw_line_numbers) is not bool:
        raise ValueError("line_numbers는 boolean이어야 합니다")
    line_numbers = raw_line_numbers

    raw_hl = spec.get("highlight_lines", [])
    if raw_hl is None:
        raw_hl = []
    if not isinstance(raw_hl, list):
        raise ValueError("highlight_lines는 정수 배열이어야 합니다")
    hl_set: set[int] = set()
    for item in raw_hl:
        if type(item) is not int:
            raise ValueError(f"highlight_lines 항목은 1-based 정수여야 합니다: {item!r}")
        if not (1 <= item <= num_lines):
            raise ValueError(
                f"highlight_lines 행 번호가 범위를 벗어났습니다: {item} (1..={num_lines})"
            )
        hl_set.add(item)
    highlight_lines = sorted(hl_set)

    raw_annotations = spec.get("annotations", [])
    if raw_annotations is None:
        raw_annotations = []
    if not isinstance(raw_annotations, list):
        raise ValueError("annotations는 배열이어야 합니다")
    seen_ann_lines: set[int] = set()
    annotations: list[dict[str, Any]] = []
    for entry in raw_annotations:
        if not isinstance(entry, Mapping):
            raise ValueError("annotations 항목은 {line, text} 객체여야 합니다")
        unknown_ann = sorted(set(entry.keys()) - ALLOWED_ANNOTATION_KEYS)
        if unknown_ann:
            raise ValueError(f"알 수 없는 annotations 필드: {', '.join(unknown_ann)}")
        if "line" not in entry or "text" not in entry:
            raise ValueError("annotations 항목에는 line과 text가 모두 필요합니다")
        ann_line = entry["line"]
        ann_text = entry["text"]
        if type(ann_line) is not int:
            raise ValueError(f"annotations.line은 정수여야 합니다: {ann_line!r}")
        if not (1 <= ann_line <= num_lines):
            raise ValueError(
                f"annotations.line이 범위를 벗어났습니다: {ann_line} (1..={num_lines})"
            )
        if ann_line in seen_ann_lines:
            raise ValueError(f"annotations에 중복된 행 번호가 있습니다: {ann_line}")
        if not isinstance(ann_text, str) or not ann_text.strip():
            raise ValueError("annotations.text는 비어 있지 않은 문자열이어야 합니다")
        seen_ann_lines.add(ann_line)
        annotations.append({"line": ann_line, "text": ann_text.strip()})
    annotations.sort(key=lambda item: item["line"])

    raw_size = spec.get("size", "normal")
    if raw_size is None:
        raw_size = "normal"
    if not isinstance(raw_size, str):
        raise ValueError("size는 'normal' 또는 'compact' 문자열이어야 합니다")
    size = raw_size.strip().lower()
    if size not in VALID_SIZES:
        raise ValueError(f"지원하지 않는 size (normal 또는 compact 필요): {raw_size!r}")

    normalized: dict[str, Any] = {
        "code": code,
        "language": language,
        "theme": theme,
        "mode": mode,
        "size": size,
        "line_numbers": line_numbers,
        "highlight_lines": highlight_lines,
        "annotations": annotations,
    }
    if title is not None:
        normalized["title"] = title
    if mode == "terminal":
        normalized["shell"] = shell
        if prompt is not None:
            normalized["prompt"] = prompt
    return normalized


def _format_badge_label(spec: Mapping[str, Any]) -> str:
    if spec["mode"] == "terminal":
        shell = spec["shell"]
        return SHELL_DISPLAY_NAMES.get(shell, shell)
    lang = spec["language"]
    return LANGUAGE_DISPLAY_NAMES.get(lang, lang.upper() if len(lang) <= 4 else lang.capitalize())


def _colorize_prompt_text(
    prompt_text: str,
    shell: str,
    theme_dict: Mapping[str, Any],
) -> list[tuple[str, str, bool]]:
    prompt_colors = theme_dict["prompts"][shell]
    if shell == "ubuntu-bash":
        m = _UBUNTU_PROMPT_ONLY_RE.match(prompt_text)
        if m:
            return [
                (m.group("uh"), prompt_colors["user_host"], True),
                (m.group("sep"), prompt_colors["separator"], False),
                (m.group("path"), prompt_colors["path"], True),
                (m.group("sym") + m.group("trail"), prompt_colors["symbol"], False),
            ]
        stripped = prompt_text.rstrip()
        trail = prompt_text[len(stripped):]
        if stripped.endswith(("$", "#")):
            prefix = stripped[:-1]
            sym = stripped[-1] + trail
            spans: list[tuple[str, str, bool]] = []
            if prefix:
                spans.append((prefix, prompt_colors["user_host"], True))
            spans.append((sym, prompt_colors["symbol"], False))
            return spans
        return [(prompt_text, prompt_colors["user_host"], True)]

    # powershell
    m = _PWSH_PROMPT_ONLY_RE.match(prompt_text)
    if m:
        return [
            (m.group("prefix"), prompt_colors["prefix"], True),
            (m.group("sp"), prompt_colors["symbol"], False),
            (m.group("path"), prompt_colors["path"], False),
            (m.group("sym") + m.group("trail"), prompt_colors["symbol"], False),
        ]
    m_short = _PWSH_SHORT_PROMPT_ONLY_RE.match(prompt_text)
    if m_short:
        return [
            (m_short.group("prefix"), prompt_colors["prefix"], True),
            (m_short.group("sym") + m_short.group("trail"), prompt_colors["symbol"], False),
        ]
    return [(prompt_text, prompt_colors["prefix"], True)]


def _match_inline_prompt(line: str, shell: str) -> tuple[str, str] | None:
    if shell == "ubuntu-bash":
        m = _UBUNTU_PROMPT_LINE_RE.match(line)
        if m:
            prefix = m.group("uh") + m.group("sep") + m.group("path") + m.group("sym") + m.group("sp")
            return prefix, m.group("cmd")
        m_simple = _SIMPLE_BASH_PROMPT_LINE_RE.match(line)
        if m_simple:
            return m_simple.group("sym") + m_simple.group("sp"), m_simple.group("cmd")
        return None
    m_pw = _PWSH_PROMPT_LINE_RE.match(line)
    if m_pw:
        prefix = m_pw.group("prefix") + m_pw.group("sp1") + m_pw.group("path") + m_pw.group("sym") + m_pw.group("sp2")
        return prefix, m_pw.group("cmd")
    m_short = _PWSH_SHORT_PROMPT_LINE_RE.match(line)
    if m_short:
        prefix = m_short.group("prefix") + m_short.group("sym") + m_short.group("sp2")
        return prefix, m_short.group("cmd")
    return None


def _split_spans_into_lines(
    spans: list[tuple[str, str]],
    expected_lines: int,
) -> list[list[tuple[str, str, bool]]]:
    lines: list[list[tuple[str, str, bool]]] = [[]]
    for text, color in spans:
        parts = text.split("\n")
        for idx, part in enumerate(parts):
            if idx > 0:
                lines.append([])
            if part:
                lines[-1].append((part.replace("\t", "    "), color, False))
    while len(lines) < expected_lines:
        lines.append([])
    return lines


def _tokenize_logical_lines(
    spec: Mapping[str, Any],
    theme_dict: Mapping[str, Any],
) -> tuple[list[list[tuple[str, str, bool]]], list[int]]:
    """Return per-logical-line colored (text, hex_color, bold) spans and prompt prefix char counts."""
    raw_lines = spec["code"].split("\n")
    theme_name = spec["theme"]
    default_color = theme_dict["tokens"]["default"]
    comment_color = theme_dict["tokens"]["comment"]

    if spec["mode"] != "terminal":
        spans = highlight.tokenize_code(spec["code"], spec["language"], theme_name)
        line_spans = _split_spans_into_lines(spans, len(raw_lines))
        return line_spans, [0] * len(raw_lines)

    shell = spec["shell"]
    explicit_prompt: str | None = spec.get("prompt")
    cmd_lang = spec["language"]
    if cmd_lang == "text":
        cmd_lang = "powershell" if shell == "powershell" else "bash"

    inline_matches = [_match_inline_prompt(line, shell) for line in raw_lines]
    has_any_inline = any(match is not None for match in inline_matches)

    default_prompt = "user@ubuntu:~$" if shell == "ubuntu-bash" else "PS>"
    effective_prompt = explicit_prompt if explicit_prompt is not None else (None if has_any_inline else default_prompt)

    out_lines: list[list[tuple[str, str, bool]]] = []
    prompt_widths_chars: list[int] = []
    prev_continued = False

    for raw_line, inline_match in zip(raw_lines, inline_matches):
        expanded = raw_line.replace("\t", "    ")
        if inline_match is not None:
            p_raw, cmd_raw = inline_match
            p_spans = _colorize_prompt_text(p_raw.replace("\t", "    "), shell, theme_dict)
            cmd_expanded = cmd_raw.replace("\t", "    ")
            cmd_spans = [
                (t, c, False)
                for t, c in highlight.tokenize_code(cmd_expanded, cmd_lang, theme_name)
            ]
            out_lines.append(p_spans + cmd_spans)
            prompt_widths_chars.append(len(p_raw.replace("\t", "    ")))
            prev_continued = cmd_expanded.rstrip().endswith(("\\", "`"))
            continue

        stripped = expanded.strip()
        if not stripped:
            out_lines.append([])
            prompt_widths_chars.append(0)
            prev_continued = False
            continue

        if stripped.startswith("#"):
            out_lines.append([(expanded, comment_color, False)])
            prompt_widths_chars.append(0)
            prev_continued = False
            continue

        if effective_prompt is not None and not prev_continued and not expanded[0].isspace():
            p_prefix = f"{effective_prompt} "
            p_spans = _colorize_prompt_text(p_prefix, shell, theme_dict)
            cmd_spans = [
                (t, c, False)
                for t, c in highlight.tokenize_code(expanded, cmd_lang, theme_name)
            ]
            out_lines.append(p_spans + cmd_spans)
            prompt_widths_chars.append(len(p_prefix))
            prev_continued = expanded.rstrip().endswith(("\\", "`"))
            continue

        if prev_continued:
            cmd_spans = [
                (t, c, False)
                for t, c in highlight.tokenize_code(expanded, cmd_lang, theme_name)
            ]
            out_lines.append(cmd_spans)
            prompt_widths_chars.append(0)
            prev_continued = expanded.rstrip().endswith(("\\", "`"))
            continue

        # Terminal output line (unprompted line after an inline-prompted command).
        out_lines.append([(expanded, default_color, False)])
        prompt_widths_chars.append(0)
        prev_continued = False

    return out_lines, prompt_widths_chars


def _span_width(
    spans: list[tuple[str, str, bool]],
    d2_regular: ImageFont.FreeTypeFont,
    d2_bold: ImageFont.FreeTypeFont,
) -> float:
    return sum(_measure_px(text, d2_bold if bold else d2_regular) for text, _, bold in spans)


def _merge_visual_spans(spans: list[tuple[str, str, bool]]) -> list[tuple[str, str, bool]]:
    merged: list[tuple[str, str, bool]] = []
    for text, color, bold in spans:
        if not text:
            continue
        if merged and merged[-1][1] == color and merged[-1][2] == bold:
            merged[-1] = (merged[-1][0] + text, color, bold)
        else:
            merged.append((text, color, bold))
    return merged


def _wrap_colored_line(
    spans: list[tuple[str, str, bool]],
    max_width: float,
    d2_regular: ImageFont.FreeTypeFont,
    d2_bold: ImageFont.FreeTypeFont,
    prompt_chars: int = 0,
) -> list[tuple[float, list[tuple[str, str, bool]]]]:
    """Wrap one logical colored line into visual rows `(x_offset_px, spans)` preserving indentation."""
    if not spans:
        return [(0.0, [])]

    full_text = "".join(text for text, _, _ in spans)
    space_w = _measure_px(" ", d2_regular)

    if prompt_chars > 0:
        cont_indent = 2.0 * space_w
    else:
        leading_spaces = len(full_text) - len(full_text.lstrip(" "))
        cont_indent = (leading_spaces + 2) * space_w
    cont_indent = min(cont_indent, max_width * 0.4)

    rows: list[tuple[float, list[tuple[str, str, bool]]]] = []
    cur_spans: list[tuple[str, str, bool]] = []
    cur_offset = 0.0
    cur_width = 0.0

    def _flush() -> None:
        nonlocal cur_spans, cur_offset, cur_width
        rows.append((cur_offset, _merge_visual_spans(cur_spans)))
        cur_spans = []
        cur_offset = cont_indent
        cur_width = 0.0

    for text, color, bold in spans:
        font = d2_bold if bold else d2_regular
        for unit in _TOKEN_UNIT_RE.findall(text):
            unit_w = _measure_px(unit, font)
            avail = max_width - cur_offset
            if cur_width > 0.0 and cur_width + unit_w > avail:
                if not unit.strip():
                    # Keep trailing whitespace on the line only if it fits; otherwise wrap cleanly.
                    _flush()
                    continue
                _flush()
                avail = max_width - cur_offset

            if cur_width + unit_w <= avail:
                cur_spans.append((unit, color, bold))
                cur_width += unit_w
                continue

            # Single unit wider than available width: break at character boundaries.
            chunk = ""
            chunk_w = 0.0
            for ch in unit:
                ch_w = _measure_px(ch, font)
                avail = max_width - cur_offset
                if cur_width + chunk_w + ch_w > avail and (cur_width > 0.0 or chunk):
                    if chunk:
                        cur_spans.append((chunk, color, bold))
                        cur_width += chunk_w
                        chunk = ""
                        chunk_w = 0.0
                    _flush()
                chunk += ch
                chunk_w += ch_w
            if chunk:
                cur_spans.append((chunk, color, bold))
                cur_width += chunk_w

    rows.append((cur_offset, _merge_visual_spans(cur_spans)))
    return rows


def _wrap_annotation_text(
    text: str,
    max_width: float,
    d2_regular: ImageFont.FreeTypeFont,
) -> list[tuple[bool, str]]:
    """Wrap annotation text into `(is_first_row, content)` rows fitting within `max_width`."""
    arrow_w = _measure_px("→ ", d2_regular)
    if (
        _measure_px("→ " + text, d2_regular) <= max_width + _FLOAT_EPS
        and arrow_w + _measure_px(text, d2_regular) <= max_width + _FLOAT_EPS
    ):
        return [(True, text)]
    avail = max(max_width - arrow_w, _measure_px("가", d2_regular))
    rows: list[tuple[bool, str]] = []
    cur = ""
    for unit in _TOKEN_UNIT_RE.findall(text):
        if cur and _measure_px(cur + unit, d2_regular) > avail + _FLOAT_EPS:
            rows.append((len(rows) == 0, cur.rstrip()))
            cur = ""
            if not unit.strip():
                continue
        if _measure_px(cur + unit, d2_regular) <= avail + _FLOAT_EPS:
            cur += unit
            continue
        for ch in unit:
            if cur and _measure_px(cur + ch, d2_regular) > avail + _FLOAT_EPS:
                rows.append((len(rows) == 0, cur))
                cur = ""
            cur += ch
    if cur or not rows:
        rows.append((len(rows) == 0, cur))
    return rows


def _truncate_text(text: str, max_width: float, font: ImageFont.FreeTypeFont) -> str:
    if _measure_px(text, font) <= max_width:
        return text
    ellipsis = "…"
    ell_w = _measure_px(ellipsis, font)
    if max_width <= ell_w:
        return ""
    out = ""
    for ch in text:
        if _measure_px(out + ch, font) + ell_w > max_width:
            break
        out += ch
    return out.rstrip() + ellipsis


def render_code_block(spec: Mapping[str, Any]) -> dict[str, Any]:
    """Render a validated code-block spec into a deterministic pure-presentation SVG."""
    normalized = normalize_spec(spec)
    theme_dict = vscode_theme.get_theme(normalized["theme"])
    ui = theme_dict["ui"]
    profile = SIZE_PROFILES[normalized["size"]]

    width = profile["width"]
    code_fs = profile["code_font_size"]
    line_h = profile["line_height"]
    title_fs = profile["title_font_size"]
    badge_fs = profile["badge_font_size"]
    header_h = profile["header_height"]
    pad_x = profile["pad_x"]
    pad_top = profile["pad_top"]
    pad_bottom = profile["pad_bottom"]
    radius = profile["radius"]

    d2_regular = _load_font("D2Coding-Regular.ttf", code_fs)
    d2_bold = _load_font("D2Coding-Bold.ttf", code_fs)
    pretendard_semi = _load_font("Pretendard-SemiBold.ttf", title_fs)

    logical_lines, prompt_chars = _tokenize_logical_lines(normalized, theme_dict)
    num_lines = len(logical_lines)

    # Line number gutter calculation
    if normalized["line_numbers"]:
        digits = max(2, len(str(num_lines)))
        gutter_text_w = _measure_px("9" * digits, d2_regular)
        gutter_right_x = pad_x + gutter_text_w
        gutter_divider_x = gutter_right_x + 9.0
        code_x = gutter_right_x + 20.0
    else:
        gutter_right_x = 0.0
        gutter_divider_x = 0.0
        code_x = pad_x

    usable_w = width - pad_x - code_x
    ann_map: dict[int, str] = {entry["line"]: entry["text"] for entry in normalized["annotations"]}

    if ann_map:
        col_gap = 24.0
        ann_arrow_w = _measure_px("→ ", d2_regular)
        natural_ann_w = max(
            max(_measure_px("→ " + text, d2_regular), ann_arrow_w + _measure_px(text, d2_regular))
            for text in ann_map.values()
        )
        natural_code_w = max(
            (_span_width(spans, d2_regular, d2_bold) for spans in logical_lines),
            default=0.0,
        )
        min_code_w = usable_w * 0.54
        max_ann_w = usable_w - col_gap - min_code_w
        if natural_code_w + col_gap + natural_ann_w <= usable_w + _FLOAT_EPS:
            ann_col_w = natural_ann_w
        else:
            ann_col_w = min(natural_ann_w, max_ann_w)
        ann_col_x = width - pad_x - ann_col_w
        code_max_w = ann_col_x - col_gap - code_x
    else:
        ann_col_w = 0.0
        ann_col_x = 0.0
        code_max_w = usable_w
        ann_arrow_w = 0.0

    # Wrap all logical lines and annotations
    hl_set = set(normalized["highlight_lines"])
    laid_out_lines: list[dict[str, Any]] = []
    total_visual_rows = 0
    for idx, (spans, p_chars) in enumerate(zip(logical_lines, prompt_chars), start=1):
        code_rows = _wrap_colored_line(spans, code_max_w, d2_regular, d2_bold, prompt_chars=p_chars)
        ann_rows: list[tuple[bool, str]] = []
        if idx in ann_map:
            ann_rows = _wrap_annotation_text(ann_map[idx], ann_col_w, d2_regular)
        row_count = max(len(code_rows), len(ann_rows), 1)
        laid_out_lines.append({
            "line_no": idx,
            "highlighted": idx in hl_set,
            "code_rows": code_rows,
            "ann_rows": ann_rows,
            "row_count": row_count,
            "start_row": total_visual_rows,
        })
        total_visual_rows += row_count

    height = header_h + pad_top + total_visual_rows * line_h + pad_bottom

    badge_label = _format_badge_label(normalized)
    badge_text_w = _measure_px(badge_label, pretendard_semi)
    badge_pad_x = 12.0
    badge_w = badge_text_w + 2.0 * badge_pad_x
    badge_h = 28.0
    badge_x = width - pad_x - badge_w
    badge_y = (header_h - badge_h) / 2.0

    title_text = normalized.get("title")
    accessible_title = title_text or (
        f"{badge_label} 터미널" if normalized["mode"] == "terminal" else f"{badge_label} 코드블록"
    )
    theme_label = "VS Code Dark+" if normalized["theme"] == "dark" else "VS Code Light+"
    accessible_desc = f"{theme_label} 테마의 {accessible_title} ({num_lines}행)"

    spec_json = json.dumps(normalized, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    spec_attr = xml_escape(spec_json, quote=True)

    parts: list[str] = [
        f'<svg xmlns="{SVG_NS}" role="img" aria-labelledby="title desc" '
        f'width="{_fmt(width)}" height="{_fmt(height)}" '
        f'viewBox="0 0 {_fmt(width)} {_fmt(height)}" '
        f'data-kami-code-block="1" data-kami-code-spec="{spec_attr}">',
        f'<title id="title">{xml_escape(accessible_title)}</title>',
        f'<desc id="desc">{xml_escape(accessible_desc)}</desc>',
        # Card background
        f'<rect x="0.5" y="0.5" width="{_fmt(width - 1.0)}" height="{_fmt(height - 1.0)}" '
        f'rx="{_fmt(radius)}" ry="{_fmt(radius)}" fill="{ui["background"]}" '
        f'stroke="{ui["border"]}" stroke-width="1"/>',
        # Header top-rounded band
        f'<path d="M {_fmt(radius)} 1 H {_fmt(width - radius)} '
        f'Q {_fmt(width - 1.0)} 1 {_fmt(width - 1.0)} {_fmt(radius)} '
        f'V {_fmt(header_h)} H 1 V {_fmt(radius)} '
        f'Q 1 1 {_fmt(radius)} 1 Z" fill="{ui["header_bg"]}"/>',
        f'<line x1="1" y1="{_fmt(header_h)}" x2="{_fmt(width - 1.0)}" y2="{_fmt(header_h)}" '
        f'stroke="{ui["border"]}" stroke-width="1"/>',
    ]

    # Header chrome (dots in terminal mode, clean accent marker in code mode)
    if normalized["mode"] == "terminal":
        dot_cy = header_h / 2.0
        for dot_idx, dot_key in enumerate(("dot_red", "dot_yellow", "dot_green")):
            dot_cx = pad_x + 6.0 + dot_idx * 20.0
            parts.append(
                f'<circle cx="{_fmt(dot_cx)}" cy="{_fmt(dot_cy)}" r="6" fill="{ui[dot_key]}"/>'
            )
        title_x = pad_x + 68.0
    else:
        title_x = pad_x

    # Header title
    if title_text:
        max_title_w = max(badge_x - 16.0 - title_x, 0.0)
        display_title = _truncate_text(title_text, max_title_w, pretendard_semi)
        if display_title:
            title_y = header_h / 2.0 + title_fs * 0.35
            parts.append(
                f'<text x="{_fmt(title_x)}" y="{_fmt(title_y)}" '
                f'font-family="Pretendard, sans-serif" font-size="{_fmt(title_fs)}" '
                f'font-weight="600" fill="{ui["title"]}">{xml_escape(display_title)}</text>'
            )

    # Header language/shell badge
    badge_text_y = header_h / 2.0 + badge_fs * 0.35
    parts.append(
        f'<rect x="{_fmt(badge_x)}" y="{_fmt(badge_y)}" width="{_fmt(badge_w)}" '
        f'height="{_fmt(badge_h)}" rx="6" ry="6" fill="{ui["badge_bg"]}"/>'
    )
    parts.append(
        f'<text x="{_fmt(badge_x + badge_w / 2.0)}" y="{_fmt(badge_text_y)}" '
        f'font-family="Pretendard, sans-serif" font-size="{_fmt(badge_fs)}" '
        f'font-weight="600" text-anchor="middle" fill="{ui["badge_text"]}">'
        f'{xml_escape(badge_label)}</text>'
    )

    # Highlighted line backgrounds (drawn before gutter divider and text)
    body_top_y = header_h + pad_top
    for entry in laid_out_lines:
        if not entry["highlighted"]:
            continue
        hl_y = body_top_y + entry["start_row"] * line_h
        hl_h = entry["row_count"] * line_h
        parts.append(
            f'<rect x="1" y="{_fmt(hl_y)}" width="{_fmt(width - 2.0)}" height="{_fmt(hl_h)}" '
            f'fill="{ui["highlight_line_bg"]}"/>'
        )
        parts.append(
            f'<rect x="1" y="{_fmt(hl_y)}" width="4" height="{_fmt(hl_h)}" '
            f'fill="{ui["highlight_line_bar"]}"/>'
        )

    # Optional gutter divider
    if normalized["line_numbers"]:
        parts.append(
            f'<line x1="{_fmt(gutter_divider_x)}" y1="{_fmt(header_h)}" '
            f'x2="{_fmt(gutter_divider_x)}" y2="{_fmt(height - 1.0)}" '
            f'stroke="{ui["border"]}" stroke-width="1"/>'
        )

    # Code lines, line numbers, and right-aligned `→` Korean annotations
    default_fg = theme_dict["tokens"]["default"]
    parts.append(
        f'<g font-family="D2Coding, monospace" font-size="{_fmt(code_fs)}">'
    )
    for entry in laid_out_lines:
        first_baseline = body_top_y + entry["start_row"] * line_h + line_h * 0.5 + code_fs * 0.34
        if normalized["line_numbers"]:
            parts.append(
                f'<text x="{_fmt(gutter_right_x)}" y="{_fmt(first_baseline)}" '
                f'text-anchor="end" fill="{ui["line_number"]}">{entry["line_no"]}</text>'
            )

        for row_idx, (x_offset, row_spans) in enumerate(entry["code_rows"]):
            if not row_spans:
                continue
            row_y = body_top_y + (entry["start_row"] + row_idx) * line_h + line_h * 0.5 + code_fs * 0.34
            row_x = code_x + x_offset
            tspan_pieces: list[str] = []
            for text, color, bold in row_spans:
                attrs = ""
                if color.lower() != default_fg.lower():
                    attrs += f' fill="{color}"'
                if bold:
                    attrs += ' font-weight="700"'
                escaped = xml_escape(text)
                if attrs:
                    tspan_pieces.append(f"<tspan{attrs}>{escaped}</tspan>")
                else:
                    tspan_pieces.append(escaped)
            parts.append(
                f'<text x="{_fmt(row_x)}" y="{_fmt(row_y)}" fill="{default_fg}" '
                f'xml:space="preserve">{"".join(tspan_pieces)}</text>'
            )

        for row_idx, (is_first, ann_text) in enumerate(entry["ann_rows"]):
            row_y = body_top_y + (entry["start_row"] + row_idx) * line_h + line_h * 0.5 + code_fs * 0.34
            if is_first:
                parts.append(
                    f'<text x="{_fmt(ann_col_x)}" y="{_fmt(row_y)}" fill="{ui["annotation_text"]}" '
                    f'xml:space="preserve"><tspan fill="{ui["annotation_arrow"]}">→ </tspan>'
                    f'{xml_escape(ann_text)}</text>'
                )
            else:
                parts.append(
                    f'<text x="{_fmt(ann_col_x + ann_arrow_w)}" y="{_fmt(row_y)}" '
                    f'fill="{ui["annotation_text"]}" xml:space="preserve">'
                    f'{xml_escape(ann_text)}</text>'
                )

    parts.append("</g>")
    # Crisp outer border stroke on top of highlight strips
    parts.append(
        f'<rect x="0.5" y="0.5" width="{_fmt(width - 1.0)}" height="{_fmt(height - 1.0)}" '
        f'rx="{_fmt(radius)}" ry="{_fmt(radius)}" fill="none" '
        f'stroke="{ui["border"]}" stroke-width="1"/>'
    )
    parts.append("</svg>")

    svg = "\n".join(parts) + "\n"
    return {
        "kind": "code-block",
        "language": normalized["language"],
        "theme": normalized["theme"],
        "mode": normalized["mode"],
        "size": normalized["size"],
        "width": width,
        "height": height,
        "lines": num_lines,
        "wrapped_lines": total_visual_rows,
        "svg": svg,
    }


def _norm_xml_text(value: str | None, preserve_ws: bool) -> str:
    text = value or ""
    if preserve_ws:
        return text
    return "" if not text.strip() else text


def _trees_equal(
    got: etree._Element,
    want: etree._Element,
    parent_preserve_ws: bool = False,
) -> bool:
    if got.tag != want.tag:
        return False
    if dict(got.attrib) != dict(want.attrib):
        return False
    inner_preserve_ws = (
        parent_preserve_ws
        or got.tag in _TEXT_PRESERVE_TAGS
        or got.get(XML_SPACE_ATTR) == "preserve"
    )
    if _norm_xml_text(got.text, inner_preserve_ws) != _norm_xml_text(want.text, inner_preserve_ws):
        return False
    if _norm_xml_text(got.tail, parent_preserve_ws) != _norm_xml_text(want.tail, parent_preserve_ws):
        return False
    if len(got) != len(want):
        return False
    return all(
        _trees_equal(got_child, want_child, inner_preserve_ws)
        for got_child, want_child in zip(got, want)
    )


def check_code_block_svg(svg: str) -> dict[str, Any]:
    """Verify that a code-block SVG matches a fresh re-render of its embedded spec."""
    parser = etree.XMLParser(resolve_entities=False, no_network=True, remove_comments=False)
    try:
        root = etree.fromstring(svg.encode("utf-8"), parser=parser)
    except etree.XMLSyntaxError as err:
        raise ValueError(f"코드블록 SVG XML 파싱 실패: {err}") from err

    if root.tag != SVG_TAG:
        raise ValueError("코드블록 루트 요소가 <svg>가 아닙니다")

    marker = root.get("data-kami-code-block")
    raw_spec = root.get("data-kami-code-spec")
    if marker != "1" or not raw_spec:
        raise ValueError(
            "코드블록 SVG에 data-kami-code-block=\"1\"과 data-kami-code-spec 속성이 필요합니다"
        )

    try:
        parsed_spec = json.loads(raw_spec)
    except json.JSONDecodeError as err:
        raise ValueError(f"내장 data-kami-code-spec JSON이 잘못되었습니다: {err}") from err

    expected = render_code_block(parsed_spec)
    expected_root = etree.fromstring(expected["svg"].encode("utf-8"), parser=parser)

    got_attrs = dict(root.attrib)
    want_attrs = dict(expected_root.attrib)
    if got_attrs != want_attrs:
        diff_keys = sorted(
            key
            for key in (set(got_attrs) | set(want_attrs))
            if got_attrs.get(key) != want_attrs.get(key)
        )
        raise ValueError(
            f"코드블록 SVG 루트 속성이 내장 스펙과 다릅니다(drift 검출: {', '.join(diff_keys)}); "
            "스펙을 고쳐 `kami-ko code-block`으로 다시 만드세요"
        )

    if not _trees_equal(root, expected_root):
        raise ValueError(
            "코드블록 SVG 내용이 내장 스펙과 다릅니다(drift 검출); "
            "SVG를 손으로 고치지 말고 스펙을 고쳐 `kami-ko code-block`으로 다시 만드세요"
        )

    return {
        "ok": True,
        "kind": "code-block",
        "width": expected["width"],
        "height": expected["height"],
        "lines": expected["lines"],
        "wrapped_lines": expected["wrapped_lines"],
    }


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print("usage: code_block.py SPEC.json OUTPUT.svg", file=sys.stderr)
        return 2
    spec_path = Path(argv[1])
    dest_path = Path(argv[2])
    if dest_path.suffix.lower() != ".svg":
        raise ValueError("코드블록 출력에는 .svg 경로를 지정하세요")
    spec = json.loads(spec_path.read_text(encoding="utf-8"))
    result = render_code_block(spec)
    dest_path.parent.mkdir(parents=True, exist_ok=True)
    dest_path.write_text(result["svg"], encoding="utf-8")
    meta = {k: v for k, v in result.items() if k != "svg"}
    meta["svg"] = str(dest_path)
    print(json.dumps(meta, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
