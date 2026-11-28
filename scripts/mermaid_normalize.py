#!/usr/bin/env python3
"""beautiful-mermaid의 CSS 색상 역할·var·color-mix를 Kami 정적 색상으로 바꾸고 외부 font import를 제거한다. flowchart·state·sequence·class·ER용이며 임의 SVG와 브라우저 전용 차트는 대상이 아니다."""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

_ROOT = Path(__file__).resolve().parent.parent
_THEME_FILE = _ROOT / "references" / "mermaid-theme.json"

# 테마 파일이 없을 때도 같은 Kami 색과 사용자 지정 서체를 적용한다.
_DEFAULT_FONT_STACK = 'Pretendard, sans-serif'
_DEFAULT_COLORS = {
    "--bg": "#f5f4ed", "--fg": "#141413", "--line": "#504e49",
    "--accent": "#1B365D", "--muted": "#6b6a64", "--surface": "#faf9f5",
    "--border": "#e8e6dc",
}

# beautiful-mermaid가 내보낼 수 있는 CSS 색상 이름. 최종 출력은 hex를 사용한다.
_NAMED = {"white": (255, 255, 255), "black": (0, 0, 0), "transparent": None}


def _load_theme() -> tuple[dict[str, str], str]:
    """테마 파일에서 Kami 색상 역할과 서체를 읽는다."""
    try:
        data = json.loads(_THEME_FILE.read_text(encoding="utf-8"))
        colors = {f"--{k}": v for k, v in data.get("colors", {}).items()}
        font = data.get("cssFontStack") or _DEFAULT_FONT_STACK
        if colors:
            return colors, font
    except (OSError, ValueError):
        pass
    return dict(_DEFAULT_COLORS), _DEFAULT_FONT_STACK


# ---------------------------------------------------------------------------
# 색상 보조 함수
# ---------------------------------------------------------------------------

def _parse_hex(value: str) -> tuple[int, int, int]:
    h = value.strip().lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    if len(h) != 6:
        raise ValueError(f"not a hex color: {value!r}")
    return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)


def _to_hex(rgb: tuple[float, float, float]) -> str:
    return "#" + "".join(f"{max(0, min(255, round(c))):02x}" for c in rgb)


def _mix_srgb(c1: tuple[int, int, int], p1: float,
              c2: tuple[int, int, int], p2: float) -> tuple[float, float, float]:
    """sRGB 공간에서 두 색을 지정 비율로 선형 혼합한다. 합이 100% 미만이면 종이색에 합성한다."""
    total = p1 + p2 or 1.0
    w1, w2 = p1 / total, p2 / total
    return tuple(a * w1 + b * w2 for a, b in zip(c1, c2))


# ---------------------------------------------------------------------------
# 중첩 괄호 해석
# ---------------------------------------------------------------------------

def _match_paren(s: str, open_idx: int) -> int:
    """여는 괄호 위치에 대응하는 닫는 괄호 위치를 찾는다."""
    depth = 0
    for i in range(open_idx, len(s)):
        if s[i] == "(":
            depth += 1
        elif s[i] == ")":
            depth -= 1
            if depth == 0:
                return i
    raise ValueError("unbalanced parentheses")


def _split_top(s: str, sep: str = ",") -> list[str]:
    """괄호 깊이가 0인 위치에서만 구분자로 나눈다."""
    parts, depth, start = [], 0, 0
    for i, ch in enumerate(s):
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif ch == sep and depth == 0:
            parts.append(s[start:i])
            start = i + 1
    parts.append(s[start:])
    return [p.strip() for p in parts]


class _Resolver:
    """CSS 사용자 속성 맵으로 색상 값을 정적 hex로 해석한다."""

    def __init__(self, raw_defs: dict[str, str]):
        self._raw = raw_defs

    def hex_of(self, value: str) -> str | None:
        rgb = self._rgb(value)
        return None if rgb is None else _to_hex(rgb)

    def var_map(self) -> dict[str, str]:
        out: dict[str, str] = {}
        for name in self._raw:
            h = self.hex_of(f"var({name})")
            if h is not None:
                out[name] = h
        return out

    def _rgb(self, value: str, _seen: frozenset[str] = frozenset()) -> tuple[int, int, int] | None:
        value = value.strip().rstrip(";").strip()
        if not value:
            return None
        if value.startswith("#"):
            return _parse_hex(value)
        low = value.lower()
        if low in _NAMED:
            return _NAMED[low]
        if value.startswith("var(") and value.endswith(")"):
            inner = value[4:_match_paren(value, 3)]
            args = _split_top(inner)
            name = args[0].strip()
            fallback = args[1] if len(args) > 1 else None
            if name in _seen:
                return None  # cycle guard
            if name in self._raw:
                return self._rgb(self._raw[name], _seen | {name})
            if fallback is not None:
                return self._rgb(fallback, _seen | {name})
            return None
        if value.startswith("color-mix(") and value.endswith(")"):
            inner = value[len("color-mix("):_match_paren(value, len("color-mix"))]
            args = _split_top(inner)
            # args[0]은 in srgb 같은 색 공간이다.
            if not args or "srgb" not in args[0]:
                raise ValueError(f"unsupported color-mix space: {args[0] if args else '?'}")
            ops = [self._parse_operand(a, _seen) for a in args[1:3]]
            (c1, p1), (c2, p2) = ops[0], ops[1]
            if p1 is None and p2 is None:
                p1 = p2 = 50.0
            elif p1 is None:
                p1 = max(0.0, 100.0 - p2)
            elif p2 is None:
                p2 = max(0.0, 100.0 - p1)
            if c1 is None or c2 is None:
                return None
            return tuple(round(x) for x in _mix_srgb(c1, p1, c2, p2))
        return None

    def _parse_operand(self, token: str,
                       _seen: frozenset[str]) -> tuple[tuple[int, int, int] | None, float | None]:
        """Parse a color-mix operand 'COLOR' or 'COLOR P%'."""
        token = token.strip()
        pct = None
        m = re.search(r"\s(\d+(?:\.\d+)?)%\s*$", " " + token)
        if m:
            pct = float(m.group(1))
            token = token[: token.rfind(m.group(1) + "%")].strip()
        return self._rgb(token, _seen), pct


# ---------------------------------------------------------------------------
# SVG 변환
# ---------------------------------------------------------------------------

_STYLE_RE = re.compile(r"<style[^>]*>(.*?)</style>", re.DOTALL)
_CUSTOM_PROP_RE = re.compile(r"(--[\w-]+)\s*:\s*([^;]*?(?:\([^)]*\)[^;]*?)*);")
_IMPORT_RE = re.compile(r"@import\s+url\([^)]*\)\s*;", re.IGNORECASE)
# <style> 본문 안에서 마크업으로 넘어가지 않도록 "<"에서 멈춘다.
_FONT_FAMILY_RE = re.compile(r"font-family\s*:\s*[^;}<]+")
# 큰따옴표 style="..." 속성 안에서는 닫는 따옴표에서 멈춘다.
_ATTR_FONT_FAMILY_RE = re.compile(r"font-family\s*:\s*[^;\"]+")
_STYLE_ATTR_RE = re.compile(r'(\sstyle=")([^"]*)(")')


def _collect_raw_defs(svg: str, overrides: dict[str, str]) -> dict[str, str]:
    """SVG root style과 style의 svg 규칙에서 사용자 속성을 모은 뒤 역할별 값을 적용한다."""
    raw: dict[str, str] = {}
    m = re.search(r"<svg\b[^>]*\bstyle=\"([^\"]*)\"", svg)
    if m:
        for prop in m.group(1).split(";"):
            if ":" in prop:
                k, v = prop.split(":", 1)
                k = k.strip()
                if k.startswith("--"):
                    raw[k] = v.strip()
    for sm in _STYLE_RE.finditer(svg):
        for pm in _CUSTOM_PROP_RE.finditer(sm.group(1)):
            raw[pm.group(1)] = pm.group(2).strip()
    raw.update(overrides)  # Kami palette wins
    return raw


def _resolve_functions(text: str, resolver: _Resolver) -> str:
    """가장 안쪽부터 var와 color-mix를 정적 색으로 해석한다. 최우측 여는 괄호부터 처리해 중첩 함수를 보존한다."""
    while True:
        starts = [m.start() for m in re.finditer(r"\b(?:var|color-mix)\(", text)]
        if not starts:
            break
        # 가장 오른쪽 여는 괄호 뒤에는 중첩 var/color-mix가 없다.
        start = max(starts)
        open_paren = text.index("(", start)
        close = _match_paren(text, open_paren)
        expr = text[start:close + 1]
        hexval = resolver.hex_of(expr)
        if hexval is None:
            raise ValueError(
                f"could not resolve {expr!r} to a color; the input may not be "
                "beautiful-mermaid output or uses an unsupported structure"
            )
        text = text[:start] + hexval + text[close + 1:]
    return text


def _assert_beautiful_mermaid(svg: str) -> None:
    """루트 색상 역할이 없는 SVG를 거부한다. 임의 SVG나 브라우저 전용 차트를 이 정규화 경로로 통과시키지 않는다."""
    m = re.search(r"<svg\b[^>]*\bstyle=\"([^\"]*)\"", svg)
    style = m.group(1) if m else ""
    if "--bg" not in style or "--fg" not in style:
        raise ValueError(
            "input does not look like beautiful-mermaid output: the root <svg> is "
            "missing the --bg/--fg color roles (verified against v1.1.3)"
        )


def normalize(svg: str, theme: dict[str, str] | None = None,
              font_stack: str | None = None) -> str:
    """Kami 색상·서체를 적용해 WeasyPrint에 넣을 수 있는 SVG를 반환한다."""
    if theme is None or font_stack is None:
        default_colors, default_font = _load_theme()
        theme = theme or default_colors
        font_stack = font_stack or default_font

    _assert_beautiful_mermaid(svg)
    raw_defs = _collect_raw_defs(svg, theme)
    resolver = _Resolver(raw_defs)

    out = _resolve_functions(svg, resolver)
    out = _IMPORT_RE.sub("", out)
    # font-family는 <style> 본문(아래 _clean_style)과 style="..." 속성 안에서만
    # 바꾼다. 속성 안에서는 서체 목록의 큰따옴표가 속성을 일찍 닫으므로
    # 서체 이름을 작은따옴표로 감싼다.
    attr_stack = f"font-family: {font_stack.replace(chr(34), chr(39))}"
    out = _STYLE_ATTR_RE.sub(
        lambda m: m.group(1) + _ATTR_FONT_FAMILY_RE.sub(attr_stack, m.group(2)) + m.group(3),
        out,
    )

    # The derived custom props were inlined into presentation attributes, so the
    # <style> svg{} rules and the root role decls are now dead. Strip them, keeping
    # only live rules (e.g. the rewritten font-family).
    def _clean_style(m: re.Match[str]) -> str:
        body = _FONT_FAMILY_RE.sub(f"font-family: {font_stack}", m.group(1))
        body = re.sub(r"--[\w-]+\s*:\s*#[0-9a-fA-F]{3,8}\s*;", "", body)
        body = re.sub(r"[\w*.#-]+\s*\{\s*(?:/\*.*?\*/\s*)?\}", "", body, flags=re.DOTALL)
        body = re.sub(r"\n\s*\n+", "\n", body).strip()
        return f"<style>\n  {body}\n</style>" if body else ""

    out = _STYLE_RE.sub(_clean_style, out)

    def _clean_root_style(m: re.Match[str]) -> str:
        kept = [d.strip() for d in m.group(1).split(";")
                if d.strip() and not d.strip().startswith("--")]
        return f' style="{";".join(kept)}"' if kept else ""

    out = re.sub(r'\s+style="([^"]*)"', _clean_root_style, out, count=1)
    return out


def main(argv: list[str]) -> int:
    if len(argv) == 1:
        print(__doc__)
        return 0

    parser = argparse.ArgumentParser(
        description="Re-theme a beautiful-mermaid SVG into a Kami, WeasyPrint-safe SVG.",
    )
    parser.add_argument("src", help="Input SVG path, or '-' to read from stdin")
    parser.add_argument("-o", "--output", help="Output SVG path (default: stdout)")
    args = parser.parse_args(argv[1:])

    try:
        raw = sys.stdin.read() if args.src == "-" else Path(args.src).read_text(encoding="utf-8")
        result = normalize(raw)
        if args.output:
            Path(args.output).write_text(result, encoding="utf-8")
            print(f"OK: wrote {args.output}")
        else:
            sys.stdout.write(result)
    except (OSError, ValueError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
