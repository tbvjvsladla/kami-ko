"""VS Code Light+ and Dark+ single color source of truth for Kami-ko code blocks.

All readable foreground colors satisfy WCAG AA (>= 4.5:1) against their
respective Light+ (#faf9f5) and Dark+ (#1e1e1e) code backgrounds.
Comments are intentionally non-italic because only Regular and Bold D2Coding
faces are bundled.
"""
from __future__ import annotations

from collections.abc import Mapping
from typing import Any

VALID_THEMES: tuple[str, str] = ("light", "dark")
DEFAULT_THEME = "light"

LIGHT_PLUS_TOKENS: dict[str, str] = {
    "default": "#1f1f1d",
    "comment": "#006b00",
    "keyword": "#0000c8",
    "keyword_control": "#9b009b",
    "string": "#9e1515",
    "number": "#086949",
    "function": "#6e4e1c",
    "type": "#1a6354",
    "variable": "#001080",
    "decorator": "#7b4b12",
    "builtin": "#6e4e1c",
    "operator": "#1f1f1d",
    "punctuation": "#1f1f1d",
}

DARK_PLUS_TOKENS: dict[str, str] = {
    "default": "#d4d4d4",
    "comment": "#6a9955",
    "keyword": "#569cd6",
    "keyword_control": "#c586c0",
    "string": "#ce9178",
    "number": "#b5cea8",
    "function": "#dcdcaa",
    "type": "#4ec9b0",
    "variable": "#9cdcfe",
    "decorator": "#dcdcaa",
    "builtin": "#dcdcaa",
    "operator": "#d4d4d4",
    "punctuation": "#d4d4d4",
}

LIGHT_PLUS_UI: dict[str, str] = {
    "background": "#faf9f5",
    "header_bg": "#efede3",
    "border": "#e5e3d8",
    "text": "#1f1f1d",
    "title": "#1f1f1d",
    "line_number": "#66645e",
    "highlight_line_bg": "#eae7d9",
    "highlight_line_bar": "#1B365D",
    "annotation_text": "#504e49",
    "annotation_arrow": "#66645e",
    "badge_bg": "#e5e3d8",
    "badge_text": "#1f1f1d",
    "dot_red": "#d9534f",
    "dot_yellow": "#d99b26",
    "dot_green": "#4caf50",
}

DARK_PLUS_UI: dict[str, str] = {
    "background": "#1e1e1e",
    "header_bg": "#2d2d2d",
    "border": "#333333",
    "text": "#d4d4d4",
    "title": "#d4d4d4",
    "line_number": "#8f8f8f",
    "highlight_line_bg": "#24272a",
    "highlight_line_bar": "#569cd6",
    "annotation_text": "#c8c8c8",
    "annotation_arrow": "#8f8f8f",
    "badge_bg": "#3c3c3c",
    "badge_text": "#d4d4d4",
    "dot_red": "#ff5f56",
    "dot_yellow": "#ffbd2e",
    "dot_green": "#27c93f",
}

LIGHT_PLUS_PROMPTS: dict[str, dict[str, str]] = {
    "ubuntu-bash": {
        "user_host": "#086949",
        "separator": "#1f1f1d",
        "path": "#0000c8",
        "symbol": "#1f1f1d",
    },
    "powershell": {
        "prefix": "#6e4e1c",
        "path": "#0000c8",
        "symbol": "#1f1f1d",
        "cmdlet": "#6e4e1c",
        "parameter": "#001080",
        "variable": "#001080",
    },
}

DARK_PLUS_PROMPTS: dict[str, dict[str, str]] = {
    "ubuntu-bash": {
        "user_host": "#4ec9b0",
        "separator": "#d4d4d4",
        "path": "#569cd6",
        "symbol": "#d4d4d4",
    },
    "powershell": {
        "prefix": "#dcdcaa",
        "path": "#569cd6",
        "symbol": "#d4d4d4",
        "cmdlet": "#dcdcaa",
        "parameter": "#9cdcfe",
        "variable": "#9cdcfe",
    },
}

THEMES: dict[str, dict[str, Any]] = {
    "light": {
        "name": "light",
        "css_class": "kami-code-light",
        "tokens": LIGHT_PLUS_TOKENS,
        "ui": LIGHT_PLUS_UI,
        "prompts": LIGHT_PLUS_PROMPTS,
    },
    "dark": {
        "name": "dark",
        "css_class": "kami-code-dark",
        "tokens": DARK_PLUS_TOKENS,
        "ui": DARK_PLUS_UI,
        "prompts": DARK_PLUS_PROMPTS,
    },
}

CORE_LANGUAGE_ALIASES: dict[str, str] = {
    "bash": "bash",
    "sh": "bash",
    "shell": "bash",
    "zsh": "bash",
    "powershell": "powershell",
    "pwsh": "powershell",
    "ps1": "powershell",
    "python": "python",
    "py": "python",
    "python3": "python",
    "rust": "rust",
    "rs": "rust",
    "typescript": "typescript",
    "ts": "typescript",
    "tsx": "typescript",
}

PLAIN_TEXT_LANGUAGES: frozenset[str] = frozenset({"", "text", "txt", "plain", "plaintext"})

CONTROL_KEYWORDS: frozenset[str] = frozenset({
    "as", "async", "await", "break", "case", "catch", "continue", "default",
    "do", "done", "elif", "else", "elseif", "esac", "except", "export", "fi",
    "finally", "for", "foreach", "from", "if", "import", "in", "loop", "match",
    "pass", "raise", "return", "switch", "then", "throw", "try", "until",
    "use", "while", "with", "yield",
})

READABLE_UI_KEYS: tuple[str, ...] = (
    "text",
    "title",
    "line_number",
    "annotation_text",
    "annotation_arrow",
)


def normalize_theme(theme: str | None) -> str:
    """Normalize and validate a theme name ('light' or 'dark')."""
    if theme is None or not theme.strip():
        return DEFAULT_THEME
    normalized = theme.strip().lower()
    if normalized in ("light", "kami-code-light"):
        return "light"
    if normalized in ("dark", "kami-code-dark"):
        return "dark"
    raise ValueError(f"Unsupported code theme (expected light or dark): {theme!r}")


def get_theme(theme: str | None = None) -> Mapping[str, Any]:
    """Return the theme dictionary for 'light' or 'dark'."""
    return THEMES[normalize_theme(theme)]


def token_color(role: str, theme: str = DEFAULT_THEME) -> str:
    """Return the hex color for a semantic token role under the given theme."""
    tokens = THEMES[normalize_theme(theme)]["tokens"]
    return tokens.get(role, tokens["default"])


def canonical_language(language: str | None) -> str:
    """Normalize a language tag to a canonical lowercase name or 'text'."""
    if language is None:
        return "text"
    cleaned = language.strip().lower()
    if cleaned.startswith("language-"):
        cleaned = cleaned[len("language-"):]
    if cleaned in PLAIN_TEXT_LANGUAGES:
        return "text"
    return CORE_LANGUAGE_ALIASES.get(cleaned, cleaned)


def _linearize_channel(channel_8bit: int) -> float:
    srgb = channel_8bit / 255.0
    if srgb <= 0.03928:
        return srgb / 12.92
    return ((srgb + 0.055) / 1.055) ** 2.4


def relative_luminance(hex_color: str) -> float:
    """Compute WCAG 2.1 relative luminance for a 6-digit hex color string."""
    raw = hex_color.strip().lstrip("#")
    if len(raw) == 3:
        raw = "".join(ch * 2 for ch in raw)
    if len(raw) != 6:
        raise ValueError(f"Invalid hex color: {hex_color!r}")
    r = int(raw[0:2], 16)
    g = int(raw[2:4], 16)
    b = int(raw[4:6], 16)
    return (
        0.2126 * _linearize_channel(r)
        + 0.7152 * _linearize_channel(g)
        + 0.0722 * _linearize_channel(b)
    )


def contrast_ratio(fg_hex: str, bg_hex: str) -> float:
    """Compute WCAG 2.1 contrast ratio between two hex colors."""
    lum_a = relative_luminance(fg_hex)
    lum_b = relative_luminance(bg_hex)
    lighter = max(lum_a, lum_b)
    darker = min(lum_a, lum_b)
    return (lighter + 0.05) / (darker + 0.05)


def pygments_token_role(token_type: Any, value: str = "") -> str:
    """Map a Pygments TokenType (and optional lexeme) to a VS Code semantic role."""
    name = str(token_type)
    if not name.startswith("Token."):
        return "default"
    parts = name.split(".")[1:]
    head = parts[0]

    if head == "Comment":
        if len(parts) >= 2 and parts[1] == "Preproc":
            return "decorator"
        return "comment"

    if head == "Keyword":
        sub = parts[1] if len(parts) >= 2 else ""
        if sub == "Type":
            return "type"
        if sub == "Constant":
            return "keyword"
        if sub == "Namespace" or value.strip() in CONTROL_KEYWORDS:
            return "keyword_control"
        return "keyword"

    if head == "Operator":
        if len(parts) >= 2 and parts[1] == "Word":
            return "keyword_control" if value.strip() in CONTROL_KEYWORDS else "keyword"
        return "operator"

    if head == "Punctuation":
        return "punctuation"

    if head == "Literal":
        sub = parts[1] if len(parts) >= 2 else ""
        if sub == "String":
            return "string"
        if sub == "Number":
            return "number"
        return "number"

    if head == "Name":
        sub = parts[1] if len(parts) >= 2 else ""
        if sub in ("Class", "Namespace", "Exception"):
            return "type"
        if sub == "Function":
            return "function"
        if sub == "Decorator":
            return "decorator"
        if sub == "Builtin":
            return "builtin"
        if sub in ("Variable", "Attribute", "Property", "Tag"):
            return "variable"
        if sub == "Constant":
            return "number"
        if sub == "Other":
            return "variable"
        return "default"

    if head == "Generic":
        sub = parts[1] if len(parts) >= 2 else ""
        if sub == "Deleted":
            return "string"
        if sub == "Inserted":
            return "comment"
        if sub in ("Heading", "Subheading"):
            return "keyword"
        return "default"

    return "default"
