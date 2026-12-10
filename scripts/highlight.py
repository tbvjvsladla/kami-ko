"""Pygments로 언어 표시 코드 블록을 강조하고 Kami 디자인 토큰 색상을 사용한다."""
from __future__ import annotations

import html as html_mod
import importlib
import re
import sys

from shared import token_value

CODE_BLOCK_RE = re.compile(
    r'(?P<open><pre\b[^>]*>\s*<code\b[^>]*>)'
    r'(?P<code>.*?)'
    r'(?P<close></code\s*>\s*</pre\s*>)',
    re.DOTALL | re.IGNORECASE,
)
CLASS_ATTR_RE = re.compile(
    r'''(?:^|\s)class\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+))''',
    re.IGNORECASE,
)

_KAMI_PALETTE: dict[str, str] | None = None


def _kami_palette() -> dict[str, str]:
    """토큰 파일을 필요할 때 읽어 구문 강조 색상에 연결한다."""
    global _KAMI_PALETTE
    if _KAMI_PALETTE is None:
        _KAMI_PALETTE = {
            "brand":      token_value("brand"),
            "stone":      token_value("stone"),
            "olive":      token_value("olive"),
            "dark_warm":  token_value("dark-warm"),
            "near_black": token_value("near-black"),
        }
    return _KAMI_PALETTE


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


def _build_kami_style():
    from pygments.style import Style
    from pygments.token import (
        Comment, Keyword, Literal, Name, Number, Operator,
        Punctuation, String, Token,
    )

    palette = _kami_palette()

    class KamiStyle(Style):
        background_color = ""
        default_style = ""
        styles = {
            Token:              "",
            Comment:            palette["stone"],
            Comment.Single:     palette["stone"],
            Comment.Multiline:  palette["stone"],
            Comment.Preproc:    palette["stone"],
            Keyword:            palette["brand"],
            Keyword.Constant:   palette["brand"],
            Keyword.Namespace:  palette["brand"],
            Keyword.Type:       palette["brand"],
            Name.Builtin:       palette["brand"],
            Name.Function:      palette["near_black"],
            Name.Class:         palette["near_black"],
            Name.Decorator:     palette["olive"],
            String:             palette["olive"],
            String.Doc:         palette["stone"],
            Number:             palette["dark_warm"],
            Number.Float:       palette["dark_warm"],
            Number.Integer:     palette["dark_warm"],
            Literal:            palette["dark_warm"],
            Operator:           "",
            Punctuation:        "",
        }

    return KamiStyle


def _language_from_open_tag(open_tag: str) -> str | None:
    """code 시작 태그에서 첫 language 클래스의 언어를 찾는다."""
    code_tag = re.search(r"<code\b(?P<attrs>[^>]*)>", open_tag, re.IGNORECASE)
    if code_tag is None:
        return None
    class_attr = CLASS_ATTR_RE.search(code_tag.group("attrs"))
    if class_attr is None:
        return None
    class_value = next(value for value in class_attr.groups() if value is not None)
    for token in class_value.split():
        match = re.fullmatch(r"language-([\w+-]+)", token, re.IGNORECASE)
        if match:
            return match.group(1)
    return None


def _highlight_block(match: re.Match[str]) -> str:
    from pygments import highlight as pyg_highlight
    from pygments.formatters import HtmlFormatter
    from pygments.lexers import get_lexer_by_name

    open_tag = match.group("open")
    language = _language_from_open_tag(open_tag)
    if language is None:
        return match.group(0)
    code = match.group("code")
    close_tag = match.group("close")
    # 인라인 마크업이 있으면 이미 꾸민 블록이다. Pygments가 태그를 이스케이프해
    # 리터럴 텍스트로 보이게 만들므로 그대로 둔다.
    if re.search(r"<[A-Za-z/!]", code):
        return match.group(0)

    code_text = html_mod.unescape(code)

    try:
        lexer = get_lexer_by_name(language, stripall=False, ensurenl=False)
    except Exception:
        return match.group(0)

    formatter = HtmlFormatter(
        style=_build_kami_style(),
        noclasses=True,
        nowrap=True,
    )

    highlighted = pyg_highlight(code_text, lexer, formatter)
    # HtmlFormatter는 마지막 줄을 개행으로 끝낸다. 작성자의 원래 끝맺음을 유지한다.
    if highlighted.endswith("\n") and not code_text.endswith("\n"):
        highlighted = highlighted[:-1]
    return f'{open_tag}{highlighted}{close_tag}'


def highlight_code_blocks(html_text: str) -> str:
    """언어가 지정된 코드 블록에 Pygments 구문 강조를 적용하고 나머지 HTML은 유지한다."""
    matches = list(CODE_BLOCK_RE.finditer(html_text))
    if not matches or not any(
        _language_from_open_tag(match.group("open")) for match in matches
    ):
        return html_text

    try:
        importlib.import_module("pygments")
    except ImportError:
        _warn_missing_pygments()
        return html_text

    return CODE_BLOCK_RE.sub(_highlight_block, html_text)
