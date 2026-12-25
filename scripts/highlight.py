"""VS Code Light+/Dark+ 구문 강조기.

HTML/PDF(<pre><code>), DOCX(Source Code 문단), 향후 SVG 코드카드가 동일한
3단계 언어 지원과 색상 정본(vscode_theme.py)을 공유한다.
"""
from __future__ import annotations

import html as html_mod
import importlib
import re
import sys

import vscode_theme

CODE_BLOCK_RE = re.compile(
    r"(?P<pre_open><pre\b(?P<pre_attrs>[^>]*)>)"
    r"(?P<between>\s*)"
    r"(?P<code_open><code\b(?P<code_attrs>[^>]*)>)"
    r"(?P<code>.*?)"
    r"(?P<close></code\s*>\s*</pre\s*>)",
    re.DOTALL | re.IGNORECASE,
)
CLASS_ATTR_RE = re.compile(
    r"""(?:^|\s)class\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))""",
    re.IGNORECASE,
)
HIGHLIGHTED_ATTR_RE = re.compile(
    r"""(?:^|\s)data-kami-highlighted\s*=\s*(?:"1"|'1'|1)(?=\s|$)""",
    re.IGNORECASE,
)

_IGNORED_LANG_CLASSES: frozenset[str] = frozenset({
    "light",
    "dark",
    "kami-code-light",
    "kami-code-dark",
    "sourcecode",
    "numberlines",
})

_BASH_CMD_SEPARATORS: frozenset[str] = frozenset({
    "|", "||", "&&", ";", "(", "$(", "`", "then", "do", "else", "elif",
})
_PYTHON_BUILTIN_TYPES: frozenset[str] = frozenset({
    "bool", "bytearray", "bytes", "complex", "dict", "float", "frozenset",
    "int", "list", "memoryview", "object", "range", "set", "slice", "str",
    "tuple", "type", "Exception", "BaseException", "ValueError", "TypeError",
    "RuntimeError", "KeyError", "IndexError", "OSError",
})
_TS_TYPE_PREFIXES: frozenset[str] = frozenset({
    "interface", "type", "class", "enum", "implements", "extends", "new",
})
_TS_BUILTIN_TYPES: frozenset[str] = frozenset({
    "Array", "BigInt", "Boolean", "Date", "Error", "Map", "Number", "Object",
    "Partial", "Pick", "Omit", "Promise", "Readonly", "Record", "RegExp",
    "Required", "Set", "String", "Symbol", "Uint8Array", "WeakMap", "WeakSet",
})
_POWERSHELL_CMDLET_RE = re.compile(r"^[A-Z][A-Za-z]+-[A-Z][A-Za-z0-9]+$")
_BASH_FLAG_RE = re.compile(r"^--?[A-Za-z0-9][\w.-]*(?:=.*)?$")
_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_-]*$")

_WARNED_MISSING_PYGMENTS = False


def _warn_missing_pygments() -> None:
    global _WARNED_MISSING_PYGMENTS
    if _WARNED_MISSING_PYGMENTS:
        return
    print(
        "WARN: Pygments is not installed; language-tagged code blocks will render monochrome. "
        "패키지 root에서 setup.sh/setup.ps1로 Pygments를 복원하세요.",
        file=sys.stderr,
    )
    _WARNED_MISSING_PYGMENTS = True


def _next_nonspace(tokens: list[tuple[str, str]], start: int) -> tuple[int, str, str] | None:
    for idx in range(start, len(tokens)):
        text, role = tokens[idx]
        if text.strip():
            return idx, text, role
    return None


def _refine_bash(raw: list[tuple[str, str, str]]) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    expect_cmd = True
    for tname, text, role in raw:
        stripped = text.strip()
        if not stripped:
            if "\n" in text:
                expect_cmd = True
            out.append((text, role))
            continue
        if role == "comment":
            out.append((text, role))
            if "\n" in text:
                expect_cmd = True
            continue
        if stripped in _BASH_CMD_SEPARATORS:
            out.append((text, role))
            expect_cmd = True
            continue
        if tname == "Token.Text":
            if _BASH_FLAG_RE.fullmatch(stripped):
                out.append((text, "variable"))
                expect_cmd = False
                continue
            if expect_cmd and _IDENT_RE.fullmatch(stripped):
                out.append((text, "function"))
                expect_cmd = False
                continue
        if role in ("keyword", "keyword_control"):
            expect_cmd = stripped in _BASH_CMD_SEPARATORS
            out.append((text, role))
            continue
        if role == "builtin" and expect_cmd:
            out.append((text, "function"))
            expect_cmd = False
            continue
        out.append((text, role))
        expect_cmd = False
    return out


def _refine_powershell(raw: list[tuple[str, str, str]]) -> list[tuple[str, str]]:
    out: list[tuple[str, str]] = []
    for tname, text, role in raw:
        stripped = text.strip()
        if not stripped:
            out.append((text, role))
            continue
        if tname == "Token.Name":
            if stripped.startswith("-") and len(stripped) > 1:
                out.append((text, "variable"))
                continue
            if stripped.isdigit():
                out.append((text, "number"))
                continue
            if _POWERSHELL_CMDLET_RE.fullmatch(stripped):
                out.append((text, "function"))
                continue
        if tname == "Token.Name.Builtin" and _POWERSHELL_CMDLET_RE.fullmatch(stripped):
            out.append((text, "function"))
            continue
        out.append((text, role))
    return out


def _refine_python(raw: list[tuple[str, str, str]]) -> list[tuple[str, str]]:
    pairs = [(text, role) for _, text, role in raw]
    out: list[tuple[str, str]] = []
    for idx, (tname, text, role) in enumerate(raw):
        stripped = text.strip()
        if tname == "Token.Name.Builtin":
            if stripped in _PYTHON_BUILTIN_TYPES:
                out.append((text, "type"))
            else:
                out.append((text, "function"))
            continue
        if tname == "Token.Name" and stripped:
            nxt = _next_nonspace(pairs, idx + 1)
            if nxt is not None and nxt[1].strip() == "(":
                out.append((text, "function"))
            else:
                out.append((text, "variable"))
            continue
        out.append((text, role))
    return out


def _refine_rust(raw: list[tuple[str, str, str]]) -> list[tuple[str, str]]:
    pairs = [(text, role) for _, text, role in raw]
    out: list[tuple[str, str]] = []
    for idx, (tname, text, role) in enumerate(raw):
        stripped = text.strip()
        if tname == "Token.Keyword.Pseudo" and stripped == "&":
            out.append((text, "operator"))
            continue
        if tname == "Token.Name.Function.Magic" or (
            tname.startswith("Token.Name") and stripped.endswith("!")
        ):
            out.append((text, "decorator"))
            continue
        if tname == "Token.Name.Attribute":
            out.append((text, "keyword"))
            continue
        if tname == "Token.Name" and stripped:
            nxt = _next_nonspace(pairs, idx + 1)
            if nxt is not None and nxt[1].strip() == "(":
                out.append((text, "function"))
            elif stripped[0].isupper() and any(ch.islower() for ch in stripped):
                out.append((text, "type"))
            else:
                out.append((text, "variable"))
            continue
        out.append((text, role))
    return out


def _refine_typescript(raw: list[tuple[str, str, str]]) -> list[tuple[str, str]]:
    pairs = [(text, role) for _, text, role in raw]
    out: list[tuple[str, str]] = []
    prev_word = ""
    for idx, (tname, text, role) in enumerate(raw):
        stripped = text.strip()
        if not stripped:
            out.append((text, role))
            continue
        if tname == "Token.Name.Builtin" and stripped in _TS_BUILTIN_TYPES:
            out.append((text, "type"))
            prev_word = stripped
            continue
        if tname == "Token.Name.Other":
            if prev_word in _TS_TYPE_PREFIXES:
                out.append((text, "type"))
                prev_word = stripped
                continue
            if prev_word == "function":
                out.append((text, "function"))
                prev_word = stripped
                continue
            nxt = _next_nonspace(pairs, idx + 1)
            if nxt is not None and nxt[1].strip() == "(":
                out.append((text, "function"))
                prev_word = stripped
                continue
            out.append((text, "variable"))
            prev_word = stripped
            continue
        out.append((text, role))
        prev_word = stripped
    return out


_REFINERS = {
    "bash": _refine_bash,
    "powershell": _refine_powershell,
    "python": _refine_python,
    "rust": _refine_rust,
    "typescript": _refine_typescript,
}


def _merge_adjacent(spans: list[tuple[str, str]]) -> list[tuple[str, str]]:
    merged: list[tuple[str, str]] = []
    for text, tag in spans:
        if not text:
            continue
        if merged and merged[-1][1] == tag:
            merged[-1] = (merged[-1][0] + text, tag)
        else:
            merged.append((text, tag))
    return merged


def tokenize_code_roles(code: str, language: str | None = None) -> list[tuple[str, str]]:
    """Tokenize source code into lossless (text, semantic_role) pairs."""
    if not code:
        return []
    canonical = vscode_theme.canonical_language(language)
    if canonical == "text":
        return [(code, "default")]

    try:
        lexers_mod = importlib.import_module("pygments.lexers")
    except ImportError:
        _warn_missing_pygments()
        return [(code, "default")]

    lexer = None
    for candidate in (canonical, (language or "").strip()):
        if not candidate:
            continue
        try:
            lexer = lexers_mod.get_lexer_by_name(candidate, stripall=False, ensurenl=False)
            break
        except Exception:
            continue
    if lexer is None:
        return [(code, "default")]

    raw_tokens: list[tuple[str, str, str]] = [
        (str(ttype), value, vscode_theme.pygments_token_role(ttype, value))
        for ttype, value in lexer.get_tokens(code)
    ]

    # Pygments lexers occasionally append one trailing newline even with ensurenl=False.
    reconstructed = "".join(value for _, value, _ in raw_tokens)
    if reconstructed == code + "\n" and raw_tokens and raw_tokens[-1][1].endswith("\n"):
        last_tname, last_val, last_role = raw_tokens[-1]
        trimmed = last_val[:-1]
        if trimmed:
            raw_tokens[-1] = (last_tname, trimmed, last_role)
        else:
            raw_tokens.pop()
        reconstructed = "".join(value for _, value, _ in raw_tokens)

    if reconstructed != code:
        return [(code, "default")]

    refiner = _REFINERS.get(canonical)
    if refiner is not None:
        pairs = refiner(raw_tokens)
    else:
        pairs = [(value, role) for _, value, role in raw_tokens]

    if "".join(text for text, _ in pairs) != code:
        return [(code, "default")]
    return _merge_adjacent(pairs)


def tokenize_code(
    code: str,
    language: str | None = None,
    theme: str = vscode_theme.DEFAULT_THEME,
) -> list[tuple[str, str]]:
    """Tokenize source code into lossless (text, hex_color) pairs for HTML/DOCX/SVG."""
    normalized_theme = vscode_theme.normalize_theme(theme)
    role_spans = tokenize_code_roles(code, language)
    color_spans = [
        (text, vscode_theme.token_color(role, normalized_theme))
        for text, role in role_spans
    ]
    return _merge_adjacent(color_spans)


def _extract_classes(attrs: str) -> list[str]:
    match = CLASS_ATTR_RE.search(attrs)
    if match is None:
        return []
    class_value = next(value for value in match.groups() if value is not None)
    return [token for token in class_value.split() if token]


def _parse_block_meta(
    pre_attrs: str,
    code_attrs: str,
    default_theme: str,
) -> tuple[str | None, str]:
    pre_classes = _extract_classes(pre_attrs)
    code_classes = _extract_classes(code_attrs)

    theme = default_theme
    for token in (*pre_classes, *code_classes):
        low = token.lower()
        if low in ("dark", "kami-code-dark"):
            theme = "dark"
        elif low in ("light", "kami-code-light"):
            theme = "light"

    # Prefer explicit language-* prefix on either tag, then first non-theme class.
    language: str | None = None
    for token in (*code_classes, *pre_classes):
        lang_match = re.fullmatch(r"language-([\w+-]+)", token, re.IGNORECASE)
        if lang_match:
            language = lang_match.group(1)
            break
    if language is None:
        for token in (*code_classes, *pre_classes):
            if token.lower() in _IGNORED_LANG_CLASSES:
                continue
            if re.fullmatch(r"[\w+-]+", token):
                language = token
                break

    return language, theme


def _update_pre_open_tag(pre_attrs: str, theme: str) -> str:
    theme_class = vscode_theme.THEMES[theme]["css_class"]
    opposite_class = vscode_theme.THEMES["light" if theme == "dark" else "dark"]["css_class"]

    def _replace_class(match: re.Match[str]) -> str:
        class_value = next(value for value in match.groups() if value is not None)
        tokens = [tok for tok in class_value.split() if tok and tok != opposite_class]
        if theme_class not in tokens:
            tokens.append(theme_class)
        prefix = " " if match.group(0).startswith((" ", "\t", "\n", "\r")) else ""
        return f'{prefix}class="{" ".join(tokens)}"'

    if CLASS_ATTR_RE.search(pre_attrs):
        updated_attrs = CLASS_ATTR_RE.sub(_replace_class, pre_attrs, count=1)
    else:
        updated_attrs = f'{pre_attrs} class="{theme_class}"'

    if not HIGHLIGHTED_ATTR_RE.search(updated_attrs):
        updated_attrs = f'{updated_attrs} data-kami-highlighted="1"'
    return f"<pre{updated_attrs}>"


def _render_html_spans(code_text: str, language: str | None, theme: str) -> str:
    default_color = vscode_theme.token_color("default", theme)
    spans = tokenize_code(code_text, language, theme)
    pieces: list[str] = []
    for text, color in spans:
        escaped = html_mod.escape(text, quote=True)
        if color.lower() == default_color.lower():
            pieces.append(escaped)
        else:
            pieces.append(f'<span style="color:{color}">{escaped}</span>')
    return "".join(pieces)


def highlight_code_blocks(
    html_text: str,
    default_theme: str = vscode_theme.DEFAULT_THEME,
) -> str:
    """HTML의 모든 <pre><code> 블록에 VS Code Light+/Dark+ 구문 강조와 테마 클래스를 적용한다."""
    normalized_default = vscode_theme.normalize_theme(default_theme)

    def _replace(match: re.Match[str]) -> str:
        # Leave kami-terminal raw HTML blocks untouched so their dark window styling stays intact.
        term_start = html_text.rfind("<!--kami-terminal-start-->", 0, match.start())
        if term_start != -1:
            term_end = html_text.rfind("<!--kami-terminal-end-->", 0, match.start())
            if term_end < term_start:
                return match.group(0)

        pre_attrs = match.group("pre_attrs")
        code_attrs = match.group("code_attrs")
        if HIGHLIGHTED_ATTR_RE.search(pre_attrs) or HIGHLIGHTED_ATTR_RE.search(code_attrs):
            return match.group(0)

        language, theme = _parse_block_meta(pre_attrs, code_attrs, normalized_default)
        new_pre_open = _update_pre_open_tag(pre_attrs, theme)
        code_inner = match.group("code")
        between = match.group("between")
        code_open = match.group("code_open")
        close_tag = match.group("close")

        # 이미 인라인 HTML 마크업이 들어 있는 블록은 태그를 이중 이스케이프하지 않는다.
        if re.search(r"<[A-Za-z/!]", code_inner):
            return f"{new_pre_open}{between}{code_open}{code_inner}{close_tag}"

        code_text = html_mod.unescape(code_inner)
        highlighted = _render_html_spans(code_text, language, theme)
        return f"{new_pre_open}{between}{code_open}{highlighted}{close_tag}"

    if "<pre" not in html_text and "<PRE" not in html_text:
        return html_text
    return CODE_BLOCK_RE.sub(_replace, html_text)
