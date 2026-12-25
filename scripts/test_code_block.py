"""Unit and integration tests for VS Code Light+/Dark+ highlighting, D2Coding embedding, and DOCX Source Code formatting."""
from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS_DIR = Path(__file__).resolve().parent
SKILL_ROOT = SCRIPTS_DIR.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

from docx import Document  # noqa: E402
from lxml import etree  # noqa: E402
from PIL import ImageFont  # noqa: E402
import pymupdf  # noqa: E402
import pypandoc  # noqa: E402

import code_block  # noqa: E402
import highlight  # noqa: E402
import vscode_theme  # noqa: E402


CORE_SAMPLES: dict[str, tuple[str, tuple[str, ...]]] = {
    "bash": (
        '# 배포 스크립트\nexport ENV="prod"\ncurl -fsSL --retry 3 "https://example.com/$ENV" | jq ".status"\n'
        'if [ -n "$ENV" ]; then echo "ok"; fi',
        ("bash", "sh", "shell", "zsh"),
    ),
    "powershell": (
        '# 환경 점검\n$env:KAMI_MODE = "prod"\n'
        'Get-ChildItem -Path C:\\workspace -Recurse | Where-Object { $_.Length -gt 0 }',
        ("powershell", "pwsh", "ps1"),
    ),
    "python": (
        '@dataclass\nclass Report:\n    """한글 요약."""\n    count: int = 42\n\n'
        'async def build(items: list[str]) -> int:\n    if not items:\n        return len(items)\n'
        '    return sum(1 for item in items)',
        ("python", "py"),
    ),
    "rust": (
        "#[derive(Debug)]\npub struct Build<'a> {\n    pub name: &'a str,\n}\n\n"
        "pub fn run(b: &Build<'_>) -> usize {\n    println!(\"run: {}\", b.name);\n"
        "    match b.name.len() {\n        0 => 0,\n        n => n,\n    }\n}",
        ("rust", "rs"),
    ),
    "typescript": (
        "export interface Config {\n  readonly retries: number;\n  name: string;\n}\n\n"
        "export async function deploy(cfg: Config): Promise<boolean> {\n"
        "  if (cfg.retries > 0) {\n    console.log(`deploy ${cfg.name}`);\n    return true;\n  }\n"
        "  return false;\n}",
        ("typescript", "ts"),
    ),
}

BUILTIN_SAMPLES: dict[str, str] = {
    "json": '{\n  "version": "1.22.0-ko.1",\n  "count": 55,\n  "ready": true\n}',
    "yaml": "# 설정\nname: kami-ko\nretries: 3\nenabled: true",
    "toml": '[package]\nname = "kami-ko"\nversion = "1.22.0"',
    "sql": "SELECT id, name FROM reports WHERE count >= 10 ORDER BY id DESC;",
    "diff": "--- a/file.txt\n+++ b/file.txt\n@@ -1 +1 @@\n-old\n+new",
}


def _find_kami_binary() -> Path | None:
    exe = "kami-ko.exe" if os.name == "nt" else "kami-ko"
    for base in (SKILL_ROOT / "target", SKILL_ROOT / "rust" / "kami-ko" / "target"):
        for profile in ("release", "debug"):
            candidate = base / profile / exe
            if candidate.is_file():
                return candidate
    return None


class VscodeThemeTests(unittest.TestCase):
    def test_wcag_aa_contrast_all_themes_tokens_prompts_and_ui(self) -> None:
        for theme_name in vscode_theme.VALID_THEMES:
            theme = vscode_theme.get_theme(theme_name)
            for bg_label, bg in (
                ("background", theme["ui"]["background"]),
                ("highlight_line_bg", theme["ui"]["highlight_line_bg"]),
            ):
                for role, fg in theme["tokens"].items():
                    ratio = vscode_theme.contrast_ratio(fg, bg)
                    self.assertGreaterEqual(
                        ratio,
                        4.5,
                        f"{theme_name} token {role!r} ({fg} on {bg_label} {bg}) contrast {ratio:.2f} < 4.5",
                    )

                for ui_key in vscode_theme.READABLE_UI_KEYS:
                    fg = theme["ui"][ui_key]
                    ratio = vscode_theme.contrast_ratio(fg, bg)
                    self.assertGreaterEqual(
                        ratio,
                        4.5,
                        f"{theme_name} ui {ui_key!r} ({fg} on {bg_label} {bg}) contrast {ratio:.2f} < 4.5",
                    )

                for shell_name, prompt_map in theme["prompts"].items():
                    for part, fg in prompt_map.items():
                        ratio = vscode_theme.contrast_ratio(fg, bg)
                        self.assertGreaterEqual(
                            ratio,
                            4.5,
                            f"{theme_name} prompt {shell_name}.{part} ({fg} on {bg_label} {bg}) contrast {ratio:.2f} < 4.5",
                        )

    def test_theme_normalization_and_prompt_shells(self) -> None:
        self.assertEqual(vscode_theme.normalize_theme(None), "light")
        self.assertEqual(vscode_theme.normalize_theme(""), "light")
        self.assertEqual(vscode_theme.normalize_theme("LIGHT"), "light")
        self.assertEqual(vscode_theme.normalize_theme("dark"), "dark")
        self.assertEqual(vscode_theme.normalize_theme("kami-code-dark"), "dark")
        with self.assertRaises(ValueError):
            vscode_theme.normalize_theme("solarized")

        for theme_name in vscode_theme.VALID_THEMES:
            prompts = vscode_theme.get_theme(theme_name)["prompts"]
            self.assertIn("ubuntu-bash", prompts)
            self.assertIn("powershell", prompts)


class HighlightTests(unittest.TestCase):
    def test_three_tier_language_support_and_verbatim_preservation(self) -> None:
        for theme_name in vscode_theme.VALID_THEMES:
            default_color = vscode_theme.token_color("default", theme_name)

            # Tier 1: Core 5 languages and aliases
            for canonical, (code, aliases) in CORE_SAMPLES.items():
                for alias in aliases:
                    spans = highlight.tokenize_code(code, alias, theme_name)
                    self.assertEqual("".join(text for text, _ in spans), code)
                    distinct_colors = {color for text, color in spans if text.strip()}
                    self.assertGreaterEqual(
                        len(distinct_colors),
                        4,
                        f"Tier 1 {canonical} ({alias}, {theme_name}) had too few colors: {distinct_colors}",
                    )

            # Tier 2: Pygments built-in languages
            for lang, code in BUILTIN_SAMPLES.items():
                spans = highlight.tokenize_code(code, lang, theme_name)
                self.assertEqual("".join(text for text, _ in spans), code)
                distinct_colors = {color for text, color in spans if text.strip()}
                self.assertGreaterEqual(
                    len(distinct_colors),
                    2,
                    f"Tier 2 {lang} ({theme_name}) had too few colors: {distinct_colors}",
                )

            # Tier 3: Plain text / empty / unregistered -> monochrome verbatim
            plain = "한글 원문 보존\n  indented line 123"
            for lang in (None, "", "text", "not-a-real-lang-xyz"):
                spans = highlight.tokenize_code(plain, lang, theme_name)
                self.assertEqual(spans, [(plain, default_color)])

    def test_pre_and_code_class_parsing_theme_priority_and_idempotency(self) -> None:
        raw_html = (
            '<pre class="python"><code># 한글 주석\ndef f(x):\n    return x + 1</code></pre>\n'
            '<pre class="bash dark"><code>echo &quot;hello&quot;</code></pre>\n'
            '<pre><code class="language-rust light">pub fn main() {}</code></pre>\n'
            '<pre><code>plain text</code></pre>\n'
            '<p>인라인 <code>keep_pretendard()</code> 유지</p>'
        )

        # Default light
        light_out = highlight.highlight_code_blocks(raw_html, default_theme="light")
        self.assertIn('class="python kami-code-light" data-kami-highlighted="1"', light_out)
        self.assertIn('class="bash dark kami-code-dark" data-kami-highlighted="1"', light_out)
        self.assertIn('class="kami-code-light" data-kami-highlighted="1"><code class="language-rust light">', light_out)
        self.assertIn('class="kami-code-light" data-kami-highlighted="1"><code>plain text</code>', light_out)
        # No italic styling on comments
        self.assertNotIn("font-style:italic", light_out.lower())
        self.assertNotIn("font-style: italic", light_out.lower())
        # Inline code untouched
        self.assertIn("<p>인라인 <code>keep_pretendard()</code> 유지</p>", light_out)
        # Light+ comment color on python block, Dark+ function/string color on bash block
        self.assertIn(vscode_theme.token_color("comment", "light"), light_out)
        self.assertIn(vscode_theme.token_color("string", "dark"), light_out)

        # Idempotent even when re-invoked with opposite default_theme
        self.assertEqual(
            highlight.highlight_code_blocks(light_out, default_theme="dark"),
            light_out,
        )

        # Default dark with per-block .light override
        dark_out = highlight.highlight_code_blocks(raw_html, default_theme="dark")
        self.assertIn('class="python kami-code-dark" data-kami-highlighted="1"', dark_out)
        self.assertIn('class="kami-code-light" data-kami-highlighted="1"><code class="language-rust light">', dark_out)
        self.assertIn('class="kami-code-dark" data-kami-highlighted="1"><code>plain text</code>', dark_out)

    def test_existing_inline_html_in_code_not_double_escaped(self) -> None:
        raw = '<pre class="python"><code><span class="custom">x</span> = 1</code></pre>'
        out = highlight.highlight_code_blocks(raw)
        self.assertIn('<span class="custom">x</span> = 1', out)
        self.assertNotIn("&lt;span", out)
        self.assertIn('data-kami-highlighted="1"', out)


class DocxFormatTests(unittest.TestCase):
    def _run_docx_format(self, html_body: str, payload: dict | None) -> Document:
        pandoc = Path(pypandoc.__file__).parent / "files" / ("pandoc.exe" if os.name == "nt" else "pandoc")
        env = dict(os.environ, KAMI_RUNTIME_ROOT=str(SKILL_ROOT / "runtime"))
        with tempfile.TemporaryDirectory() as tmp:
            docx_path = Path(tmp) / "sample.docx"
            (Path(tmp) / "document.json").write_text(
                json.dumps({"pandoc-api-version": [1, 23, 1], "meta": {}, "blocks": []}),
                encoding="utf-8",
            )
            subprocess.run(
                [str(pandoc), "-f", "html", "-t", "docx", "-o", str(docx_path)],
                input=f"<!doctype html><html><body>{html_body}</body></html>".encode("utf-8"),
                check=True,
            )
            proc = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    str(SCRIPTS_DIR / "library_adapter.py"),
                    "docx-format",
                    str(SKILL_ROOT),
                    str(docx_path),
                    "ko",
                ],
                input=json.dumps(payload).encode("utf-8") if payload is not None else b"",
                capture_output=True,
                env=env,
                check=False,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr.decode("utf-8", errors="replace"))
            return Document(docx_path)

    def test_docx_source_code_preserves_style_text_and_applies_d2coding_shading_colors(self) -> None:
        py_code = '# 한글 주석\ndef run(n: int) -> int:\n    return n + 1'
        bash_code = 'export MODE="prod"\necho "$MODE"'
        html_body = (
            "<p>본문 문단 <code>inline_fn()</code></p>"
            f'<pre class="python"><code>{py_code}</code></pre>'
            f'<pre class="bash dark"><code>{bash_code}</code></pre>'
        )
        payload = {
            "code_theme": "light",
            "code_blocks": [
                {"language": "python", "theme": "light", "code": py_code},
                {"language": "bash", "theme": "dark", "code": bash_code},
            ],
        }
        doc = self._run_docx_format(html_body, payload)

        # Normal body stays Pretendard
        body_para = doc.paragraphs[0]
        self.assertNotEqual(body_para.style.name, "Source Code")
        body_fonts = set(body_para._p.xpath(".//w:rFonts/@w:eastAsia"))
        self.assertEqual(body_fonts, {"Pretendard"})

        # Source Code paragraphs preserve style name and verbatim text
        sc_paras = [p for p in doc.paragraphs if p.style.name == "Source Code"]
        self.assertEqual(len(sc_paras), 2)
        self.assertEqual(sc_paras[0].text, py_code)
        self.assertEqual(sc_paras[1].text, bash_code)

        # Light+ paragraph: D2Coding, #FAF9F5 shading, border, distinct Light+ colors
        light_shd = sc_paras[0]._p.xpath("./w:pPr/w:shd/@w:fill")
        self.assertEqual(light_shd, ["FAF9F5"])
        self.assertTrue(sc_paras[0]._p.xpath("./w:pPr/w:pBdr"))
        self.assertEqual(set(sc_paras[0]._p.xpath(".//w:rFonts/@w:eastAsia")), {"D2Coding"})
        light_colors = set(sc_paras[0]._p.xpath(".//w:rPr/w:color/@w:val"))
        self.assertIn("006B00", light_colors)  # comment
        self.assertIn("0000C8", light_colors)  # def keyword
        self.assertIn("9B009B", light_colors)  # return control keyword
        self.assertFalse(any(r.font.italic for r in sc_paras[0].runs))

        # Dark+ paragraph: D2Coding, #1E1E1E shading, distinct Dark+ colors
        dark_shd = sc_paras[1]._p.xpath("./w:pPr/w:shd/@w:fill")
        self.assertEqual(dark_shd, ["1E1E1E"])
        self.assertEqual(set(sc_paras[1]._p.xpath(".//w:rFonts/@w:eastAsia")), {"D2Coding"})
        dark_colors = set(sc_paras[1]._p.xpath(".//w:rPr/w:color/@w:val"))
        self.assertIn("CE9178", dark_colors)  # string
        self.assertIn("9CDCFE", dark_colors)  # variable

    def test_docx_without_code_blocks_records_no_d2coding(self) -> None:
        doc = self._run_docx_format("<p>코드블록 없는 본문 <code>inline</code></p>", None)
        fonts = sorted(set(doc.element.xpath(".//w:rFonts/@w:eastAsia")))
        self.assertEqual(fonts, ["Pretendard"])


class ReportPipelineTests(unittest.TestCase):
    def test_conditional_d2coding_embedding_and_end_to_end_report(self) -> None:
        binary = _find_kami_binary()
        if binary is None:
            self.skipTest("kami-ko binary not built yet")

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)

            # 1) Document WITH code blocks (light default + dark override + landscape code)
            md_with = tmp_path / "with_code.md"
            md_with.write_text(
                "---\n"
                "title: 코드블록 검증\n"
                "author: 테스터\n"
                "date: 2026-12-25\n"
                "no_visuals_reason: 단위 테스트용 최소 문서\n"
                "---\n\n"
                "# 코드블록 확인\n\n"
                "인라인 `inline_token()`은 Pretendard를 유지합니다.\n\n"
                "```python\n"
                "# 한글 주석\n"
                "def solve(x: int) -> int:\n"
                "    return x * 2\n"
                "```\n\n"
                "```bash {.dark}\n"
                "export APP=\"kami\"\n"
                "echo \"$APP\"\n"
                "```\n\n"
                "::: {.kami-landscape}\n"
                "```rust\n"
                "pub fn greet() {\n"
                "    println!(\"hello\");\n"
                "}\n"
                "```\n"
                ":::\n",
                encoding="utf-8",
            )
            out_with = tmp_path / "out_with"
            proc_with = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "report", str(md_with), str(out_with)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(proc_with.returncode, 0, proc_with.stderr)

            html_with = (out_with / "report.html").read_text(encoding="utf-8")
            self.assertIn("font-family:D2Coding", html_with)
            self.assertIn("kami-code-light", html_with)
            self.assertIn("kami-code-dark", html_with)
            self.assertIn('data-kami-highlighted="1"', html_with)
            self.assertIn(vscode_theme.token_color("comment", "light"), html_with)
            self.assertIn(vscode_theme.token_color("string", "dark"), html_with)
            # Landscape rust block also highlighted
            self.assertIn(vscode_theme.token_color("decorator", "light"), html_with)
            # Inline code remains styled with Pretendard
            self.assertIn("code{font-family:Pretendard,sans-serif}", html_with)

            docx_with = Document(out_with / "report.docx")
            sc_paras = [p for p in docx_with.paragraphs if p.style.name == "Source Code"]
            self.assertEqual(len(sc_paras), 3)
            self.assertEqual(sc_paras[0]._p.xpath("./w:pPr/w:shd/@w:fill"), ["FAF9F5"])
            self.assertEqual(sc_paras[1]._p.xpath("./w:pPr/w:shd/@w:fill"), ["1E1E1E"])
            self.assertEqual(sc_paras[2]._p.xpath("./w:pPr/w:shd/@w:fill"), ["FAF9F5"])
            self.assertEqual(
                sorted(set(docx_with.element.xpath(".//w:rFonts/@w:eastAsia"))),
                ["D2Coding", "Pretendard"],
            )
            with pymupdf.open(out_with / "report.pdf") as pdf_with:
                pdf_fonts_with = {str(font[3]) for page in pdf_with for font in page.get_fonts()}
            self.assertTrue(
                any("D2Coding" in name for name in pdf_fonts_with),
                f"Expected D2Coding in PDF fonts, got {pdf_fonts_with}",
            )

            # 2) Document WITHOUT fenced code blocks (only inline code) -> no D2Coding embedded
            md_without = tmp_path / "without_code.md"
            md_without.write_text(
                "---\n"
                "title: 코드없는 문서\n"
                "author: 테스터\n"
                "date: 2026-12-25\n"
                "no_visuals_reason: 단위 테스트용 최소 문서\n"
                "---\n\n"
                "# 본문\n\n"
                "펜스 코드블록이 없고 인라인 `inline_only`만 있습니다.\n",
                encoding="utf-8",
            )
            out_without = tmp_path / "out_without"
            proc_without = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "report", str(md_without), str(out_without)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(proc_without.returncode, 0, proc_without.stderr)

            html_without = (out_without / "report.html").read_text(encoding="utf-8")
            self.assertNotIn("@font-face{font-family:D2Coding", html_without)
            docx_without = Document(out_without / "report.docx")
            self.assertEqual(
                sorted(set(docx_without.element.xpath(".//w:rFonts/@w:eastAsia"))),
                ["Pretendard"],
            )
            with pymupdf.open(out_without / "report.pdf") as pdf_without:
                pdf_fonts_without = {str(font[3]) for page in pdf_without for font in page.get_fonts()}
            self.assertFalse(
                any("D2Coding" in name for name in pdf_fonts_without),
                f"Unexpected D2Coding in code-less PDF fonts: {pdf_fonts_without}",
            )

            # 3) Document with frontmatter code_theme: dark + {.light} block override
            md_dark = tmp_path / "dark_default.md"
            md_dark.write_text(
                "---\n"
                "title: 다크 기본 검증\n"
                "author: 테스터\n"
                "date: 2026-12-25\n"
                "code_theme: dark\n"
                "no_visuals_reason: 단위 테스트용 최소 문서\n"
                "---\n\n"
                "# 다크 테마\n\n"
                "```typescript\n"
                "export const count: number = 7;\n"
                "```\n\n"
                "```powershell {.light}\n"
                "Get-ChildItem -Path C:\\work\n"
                "```\n",
                encoding="utf-8",
            )
            out_dark = tmp_path / "out_dark"
            proc_dark = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "report", str(md_dark), str(out_dark)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(proc_dark.returncode, 0, proc_dark.stderr)
            html_dark = (out_dark / "report.html").read_text(encoding="utf-8")
            self.assertIn('class="typescript kami-code-dark" data-kami-highlighted="1"', html_dark)
            self.assertIn('class="powershell light kami-code-light" data-kami-highlighted="1"', html_dark)
            docx_dark = Document(out_dark / "report.docx")
            sc_dark = [p for p in docx_dark.paragraphs if p.style.name == "Source Code"]
            self.assertEqual(len(sc_dark), 2)
            self.assertEqual(sc_dark[0]._p.xpath("./w:pPr/w:shd/@w:fill"), ["1E1E1E"])
            self.assertEqual(sc_dark[1]._p.xpath("./w:pPr/w:shd/@w:fill"), ["FAF9F5"])


class CodeBlockVisualTests(unittest.TestCase):
    SVG_NS = "{http://www.w3.org/2000/svg}"

    def _parse_svg(self, svg_text: str) -> etree._Element:
        parser = etree.XMLParser(resolve_entities=False, no_network=True)
        return etree.fromstring(svg_text.encode("utf-8"), parser=parser)

    def _assert_pure_svg_contract(self, svg_text: str, min_font_size: float = 18.0) -> etree._Element:
        root = self._parse_svg(svg_text)
        self.assertEqual(root.tag, f"{self.SVG_NS}svg")
        self.assertEqual(root.get("role"), "img")
        self.assertEqual(root.get("aria-labelledby"), "title desc")
        self.assertEqual(root.get("data-kami-code-block"), "1")
        self.assertTrue(root.get("data-kami-code-spec"))
        # Non-collision with chart markers
        self.assertIsNone(root.get("data-kami-chart"))
        self.assertIsNone(root.get("data-kami-spec"))
        self.assertNotIn("data-kami-spec=", svg_text)
        self.assertNotIn("data-kami-chart=", svg_text)
        # Accessibility title/desc
        title_el = root.find(f"{self.SVG_NS}title")
        desc_el = root.find(f"{self.SVG_NS}desc")
        self.assertIsNotNone(title_el)
        self.assertIsNotNone(desc_el)
        self.assertEqual(title_el.get("id"), "title")
        self.assertEqual(desc_el.get("id"), "desc")
        self.assertTrue((title_el.text or "").strip())
        self.assertTrue((desc_el.text or "").strip())
        # Pure presentation attributes only, no italic
        for el in root.iter():
            local = etree.QName(el).localname
            self.assertNotIn(local, ("style", "script", "foreignObject", "image"))
            self.assertNotIn("style", el.attrib)
            self.assertNotEqual(el.get("font-style"), "italic")
        # All <text> elements inside viewBox and >= min_font_size
        dims = [float(v) for v in root.get("viewBox", "").split()]
        self.assertEqual(len(dims), 4)
        for text_el in root.findall(f".//{self.SVG_NS}text"):
            x = float(text_el.get("x", "0"))
            y = float(text_el.get("y", "0"))
            self.assertTrue(dims[0] <= x <= dims[0] + dims[2], f"x={x} outside viewBox {dims}")
            self.assertTrue(dims[1] <= y <= dims[1] + dims[3], f"y={y} outside viewBox {dims}")
            family = next(
                (p.get("font-family") for p in [text_el, *text_el.iterancestors()] if p.get("font-family")),
                "",
            )
            size = float(
                next(
                    (p.get("font-size") for p in [text_el, *text_el.iterancestors()] if p.get("font-size")),
                    "0",
                )
            )
            families = [part.strip().strip("'\"") for part in family.split(",")]
            self.assertTrue(
                any(name in ("Pretendard", "D2Coding") for name in families),
                f"disallowed font family: {family}",
            )
            self.assertGreaterEqual(size, min_font_size)
        return root

    def test_languages_themes_sizes_and_determinism(self) -> None:
        # Tier 1 core 5 languages
        for lang, (code, _) in CORE_SAMPLES.items():
            for theme_name in vscode_theme.VALID_THEMES:
                spec = {
                    "code": code,
                    "language": lang,
                    "theme": theme_name,
                    "title": f"{lang} 예제",
                    "line_numbers": True,
                    "highlight_lines": [1],
                }
                res1 = code_block.render_code_block(spec)
                res2 = code_block.render_code_block(spec)
                self.assertEqual(res1["svg"], res2["svg"])
                root = self._assert_pure_svg_contract(res1["svg"], min_font_size=18.0)
                self.assertEqual(res1["width"], 960.0)
                self.assertIn(vscode_theme.get_theme(theme_name)["ui"]["background"], res1["svg"])
                # Re-rendering embedded spec matches identically
                embedded = json.loads(root.get("data-kami-code-spec"))
                self.assertEqual(code_block.render_code_block(embedded)["svg"], res1["svg"])
                code_block.check_code_block_svg(res1["svg"])

        # Tier 2 built-in language + Tier 3 monochrome + compact size
        for lang, code in (("json", BUILTIN_SAMPLES["json"]), ("text", "한글 단색 코드\n  들여쓰기 유지")):
            res = code_block.render_code_block({"code": code, "language": lang, "size": "compact"})
            self.assertEqual(res["width"], 720.0)
            self.assertEqual(res["theme"], "dark")  # default theme for code-block visual
            self._assert_pure_svg_contract(res["svg"], min_font_size=18.0)
            code_block.check_code_block_svg(res["svg"])

    def test_terminal_frames_ubuntu_bash_and_powershell(self) -> None:
        # Ubuntu bash with explicit prompt + Light+
        ubuntu_res = code_block.render_code_block({
            "code": '# 서비스 기동\ndocker compose up -d\ndocker compose ps',
            "language": "bash",
            "mode": "terminal",
            "shell": "ubuntu-bash",
            "prompt": "ash@ash:~$",
            "theme": "light",
            "title": "운영 서버 배포",
        })
        ubuntu_root = self._assert_pure_svg_contract(ubuntu_res["svg"])
        circles = ubuntu_root.findall(f".//{self.SVG_NS}circle")
        self.assertEqual(len(circles), 3)
        self.assertIn("Ubuntu · bash", ubuntu_res["svg"])
        self.assertIn("ash@ash", ubuntu_res["svg"])
        self.assertIn(vscode_theme.get_theme("light")["prompts"]["ubuntu-bash"]["user_host"], ubuntu_res["svg"])
        code_block.check_code_block_svg(ubuntu_res["svg"])

        # PowerShell with inline prompt + output lines (no duplicate prompt on output)
        pwsh_res = code_block.render_code_block({
            "code": (
                "PS C:\\workspace> Get-ChildItem -Path . -Filter *.md\n"
                "Mode   LastWriteTime   Name\n"
                "-a---  2026-12-25      README.md"
            ),
            "mode": "terminal",
            "shell": "powershell",
            "theme": "dark",
            "title": "PowerShell 점검",
        })
        pwsh_root = self._assert_pure_svg_contract(pwsh_res["svg"])
        self.assertIn("PowerShell", pwsh_res["svg"])
        pwsh_code_texts = [
            "".join(el.itertext())
            for el in pwsh_root.find(f"{self.SVG_NS}g").findall(f"{self.SVG_NS}text")
        ]
        self.assertEqual(sum(1 for t in pwsh_code_texts if t.startswith("PS ")), 1)
        self.assertIn(vscode_theme.get_theme("dark")["prompts"]["powershell"]["prefix"], pwsh_res["svg"])
        code_block.check_code_block_svg(pwsh_res["svg"])

        # Default terminal shell & default prompt when omitted
        default_term = code_block.render_code_block({
            "code": "uname -a",
            "mode": "terminal",
        })
        self._assert_pure_svg_contract(default_term["svg"])
        self.assertIn("user@ubuntu", default_term["svg"])

    def test_long_line_wrapping_and_right_aligned_korean_annotations_no_overlap(self) -> None:
        long_code = (
            'def build_report(source_path: str, output_dir: str, template_name: str = "long-doc-ko") -> dict[str, int]:\n'
            '    result = run_pipeline(source_path, output_dir, template=template_name, verify_fonts=True, strict_mode=True)\n'
            '    return result'
        )
        spec = {
            "code": long_code,
            "language": "python",
            "theme": "dark",
            "size": "compact",
            "line_numbers": True,
            "highlight_lines": [2],
            "annotations": [
                {"line": 1, "text": "함수 시그니처"},
                {"line": 2, "text": "파이프라인 실행 및 폰트 검증"},
                {"line": 3, "text": "결과 반환"},
            ],
        }
        res = code_block.render_code_block(spec)
        self.assertGreater(res["wrapped_lines"], res["lines"])
        root = self._assert_pure_svg_contract(res["svg"])
        code_block.check_code_block_svg(res["svg"])

        d2_reg = ImageFont.truetype(str(SKILL_ROOT / "assets/fonts/D2Coding-Regular.ttf"), round(18 * 4))
        code_group = root.find(f"{self.SVG_NS}g")
        self.assertIsNotNone(code_group)
        text_nodes = code_group.findall(f"{self.SVG_NS}text")

        ann_nodes = [el for el in text_nodes if "".join(el.itertext()).startswith("→ ")]
        self.assertEqual(len(ann_nodes), 3)
        # All `→` arrows share the exact same right-aligned column x
        ann_xs = {float(el.get("x")) for el in ann_nodes}
        self.assertEqual(len(ann_xs), 1)
        ann_col_x = next(iter(ann_xs))

        # Verify no code text overlaps annotation column and no text overflows card right edge
        code_xs: list[float] = []
        for el in text_nodes:
            if el.get("text-anchor") == "end":
                continue  # line number gutter
            txt = "".join(el.itertext())
            x = float(el.get("x"))
            measured_w = float(d2_reg.getlength(txt)) / (4.0 * 0.95)
            self.assertLessEqual(x + measured_w, res["width"] - 19.5, f"overflow: {txt!r}")
            if not txt.startswith("→ ") and x < ann_col_x:
                code_xs.append(x)
                self.assertLess(x + measured_w, ann_col_x, f"code overlaps annotation: {txt!r}")
        # Continuation wrapped lines are indented further right than the base code column
        self.assertGreater(max(code_xs), min(code_xs))

    def test_spec_validation_rejects_invalid_inputs(self) -> None:
        invalid_specs: list[dict] = [
            {"code": "   "},
            {"code": "x = 1", "unknown_key": True},
            {"code": "x = 1", "theme": "monokai"},
            {"code": "x = 1", "mode": "editor"},
            {"code": "x = 1", "mode": "code", "shell": "ubuntu-bash"},
            {"code": "x = 1", "mode": "code", "prompt": "$"},
            {"code": "x = 1", "mode": "terminal", "shell": "fish"},
            {"code": "x = 1", "size": "huge"},
            {"code": "x = 1", "line_numbers": 1},
            {"code": "x = 1", "highlight_lines": [2]},
            {"code": "x = 1", "highlight_lines": [0]},
            {"code": "x = 1", "annotations": [{"line": 2, "text": "범위 외"}]},
            {"code": "x = 1", "annotations": [{"line": 1, "text": "   "}]},
            {"code": "x = 1", "annotations": [{"line": 1, "text": "a"}, {"line": 1, "text": "b"}]},
            {"code": "x = 1", "annotations": [{"line": 1, "text": "a", "extra": 1}]},
        ]
        for bad in invalid_specs:
            with self.assertRaises(ValueError, msg=f"expected rejection for {bad!r}"):
                code_block.render_code_block(bad)

    def test_drift_detection_unit(self) -> None:
        res = code_block.render_code_block({
            "code": 'export ENV="prod"\necho "$ENV"',
            "language": "bash",
            "title": "환경 변수",
        })
        svg = res["svg"]
        self.assertTrue(code_block.check_code_block_svg(svg)["ok"])

        # Tampered text inside SVG body (leaving embedded spec intact) must fail
        open_tag, sep, body = svg.partition(">")
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(open_tag + sep + body.replace("환경 변수", "조작 제목"))

        # Tampered color inside SVG body must fail
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(open_tag + sep + body.replace("#1e1e1e", "#000000"))

        # Tampered viewBox must fail
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(svg.replace('width="960"', 'width="980"', 1))

        # Missing marker must fail
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(svg.replace('data-kami-code-block="1"', 'data-kami-code-block="0"', 1))

        # b1 regression: deleting or expanding whitespace between <tspan> tokens in xml:space="preserve" must fail
        self.assertIn("</tspan> <tspan", body)
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(open_tag + sep + body.replace("</tspan> <tspan", "</tspan><tspan", 1))
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(open_tag + sep + body.replace("</tspan> <tspan", "</tspan>    <tspan", 1))

        # b1 regression: adding extraneous root <svg> attribute must fail
        with self.assertRaises(ValueError):
            code_block.check_code_block_svg(svg.replace("<svg ", '<svg opacity="0.1" ', 1))

        # Benign indentation change strictly between container tags still passes
        reformatted = svg.replace("\n<rect ", "\n    <rect ", 1)
        self.assertTrue(code_block.check_code_block_svg(reformatted)["ok"])

    def test_annotation_no_float_orphan_wrap(self) -> None:
        # b2 regression: exact-fit Korean annotations must stay on a single row without float-epsilon orphan wrapping
        for size in ("normal", "compact"):
            for ann_text in ("가나다라마바사아자차카타파하", "파이프라인 실행 및 폰트 검증"):
                res = code_block.render_code_block({
                    "code": "run_pipeline()",
                    "language": "python",
                    "size": size,
                    "annotations": [{"line": 1, "text": ann_text}],
                })
                self.assertEqual(
                    res["wrapped_lines"],
                    1,
                    f"unexpected orphan wrap for {ann_text!r} ({size}): wrapped_lines={res['wrapped_lines']}",
                )
                self.assertTrue(code_block.check_code_block_svg(res["svg"])["ok"])

    def test_cli_code_block_visual_drift_and_chart_non_collision(self) -> None:
        binary = _find_kami_binary()
        if binary is None:
            self.skipTest("kami-ko binary not built yet")

        help_proc = subprocess.run(
            [str(binary), "--help"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=True,
        )
        self.assertIn("code-block SPEC.json OUTPUT.svg", help_proc.stdout)

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)

            # 1) Generate code-block SVG via CLI
            spec_path = tmp_path / "code.spec.json"
            svg_path = tmp_path / "code.svg"
            spec_path.write_text(
                json.dumps({
                    "code": 'export ENV="prod"\ncurl -fsSL "https://example.com/$ENV" | jq ".status"',
                    "language": "bash",
                    "mode": "terminal",
                    "shell": "ubuntu-bash",
                    "prompt": "ash@ash:~$",
                    "theme": "dark",
                    "title": "배포 상태 확인",
                    "line_numbers": True,
                    "highlight_lines": [2],
                    "annotations": [{"line": 2, "text": "상태 JSON 추출"}],
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            gen_proc = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "code-block", str(spec_path), str(svg_path)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(gen_proc.returncode, 0, gen_proc.stderr)
            gen_meta = json.loads(gen_proc.stdout)
            self.assertEqual(gen_meta["kind"], "code-block")
            self.assertEqual(gen_meta["width"], 960.0)
            self.assertTrue(svg_path.is_file())

            # 2) Contract as visual kind="code-block" -> succeeds & creates .print.svg + .png
            contract_path = tmp_path / "code.contract.json"
            contract_data = {
                "kind": "code-block",
                "svg": "code.svg",
                "caption": "운영 배포 상태 확인 터미널",
                "reason": "셸 명령과 우측 한글 주석을 고정폭 D2Coding으로 제시",
                "facts": [
                    {
                        "source": "배포 매뉴얼",
                        "statement": "운영 환경 변수를 지정해 상태 JSON을 조회한다",
                        "represented_at": "터미널 1~2행 및 우측 주석",
                    }
                ],
                "labels": ["배포 상태 확인", "Ubuntu · bash", "→ 상태 JSON 추출"],
            }
            contract_path.write_text(json.dumps(contract_data, ensure_ascii=False), encoding="utf-8")
            dest_svg = tmp_path / "prepared.svg"
            vis_proc = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(contract_path), str(dest_svg)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(vis_proc.returncode, 0, vis_proc.stderr)
            self.assertTrue(dest_svg.is_file())
            self.assertTrue(dest_svg.with_suffix(".print.svg").is_file())
            self.assertTrue(dest_svg.with_suffix(".png").is_file())

            # 3) Tampered SVG body rejected by drift check in `kami-ko visual`
            raw_svg = svg_path.read_text(encoding="utf-8")
            open_tag, sep, body = raw_svg.partition(">")
            tampered_svg = tmp_path / "tampered.svg"
            tampered_svg.write_text(
                open_tag + sep + body.replace("상태 JSON 추출", "수동 변조 주석"),
                encoding="utf-8",
            )
            tampered_contract = dict(contract_data, svg="tampered.svg", labels=["배포 상태 확인", "수동 변조 주석"])
            tampered_contract_path = tmp_path / "tampered.contract.json"
            tampered_contract_path.write_text(json.dumps(tampered_contract, ensure_ascii=False), encoding="utf-8")
            drift_proc = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(tampered_contract_path), str(tmp_path / "bad1.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertNotEqual(drift_proc.returncode, 0)
            self.assertIn("drift", drift_proc.stderr.lower())

            # 4) Wrong visual kind for generated code-block SVG rejected
            wrong_kind = dict(contract_data, kind="architecture")
            wrong_kind_path = tmp_path / "wrong_kind.contract.json"
            wrong_kind_path.write_text(json.dumps(wrong_kind, ensure_ascii=False), encoding="utf-8")
            wrong_proc = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(wrong_kind_path), str(tmp_path / "bad2.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertNotEqual(wrong_proc.returncode, 0)
            self.assertIn("code-block", wrong_proc.stderr)

            # 5) Hand-drawn SVG without code-block markers rejected when kind == "code-block"
            hand_svg = tmp_path / "hand.svg"
            hand_svg.write_text(
                '<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="title desc" '
                'width="400" height="100" viewBox="0 0 400 100">'
                '<title id="title">hand</title><desc id="desc">hand drawn</desc>'
                '<text x="20" y="50" font-family="D2Coding" font-size="20" fill="#141413">manual</text>'
                '</svg>',
                encoding="utf-8",
            )
            hand_contract = dict(contract_data, svg="hand.svg", labels=["manual"])
            hand_contract_path = tmp_path / "hand.contract.json"
            hand_contract_path.write_text(json.dumps(hand_contract, ensure_ascii=False), encoding="utf-8")
            hand_proc = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(hand_contract_path), str(tmp_path / "bad3.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertNotEqual(hand_proc.returncode, 0)
            self.assertIn("data-kami-code-block", hand_proc.stderr)

            # 6) Chart non-collision: `kami-ko chart` + `kami-ko visual` (kind="bar") unaffected
            chart_spec = tmp_path / "bar.spec.json"
            chart_svg = tmp_path / "bar.svg"
            chart_spec.write_text(
                json.dumps({
                    "type": "bar",
                    "title": "분기 실적",
                    "unit": "건",
                    "categories": ["1분기", "2분기"],
                    "series": [{"name": "완료", "values": [12, 18]}],
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            cgen = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "chart", str(chart_spec), str(chart_svg)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(cgen.returncode, 0, cgen.stderr)
            chart_text = chart_svg.read_text(encoding="utf-8")
            self.assertIn("data-kami-spec=", chart_text)
            self.assertNotIn("data-kami-code-spec=", chart_text)
            chart_contract = tmp_path / "bar.contract.json"
            chart_contract.write_text(
                json.dumps({
                    "kind": "bar",
                    "svg": "bar.svg",
                    "caption": "분기 완료 건수",
                    "reason": "차트 비충돌 확인",
                    "facts": [{"source": "집계", "statement": "1분기 12건, 2분기 18건", "represented_at": "막대"}],
                    "labels": ["1분기", "2분기"],
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            cvis = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(chart_contract), str(tmp_path / "bar_out.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(cvis.returncode, 0, cvis.stderr)

            # 7) b3 regression: code body containing data-kami-spec="{}" data-kami-chart="bar" passes `kami-ko visual`
            lit_spec = tmp_path / "literal_marker.spec.json"
            lit_svg = tmp_path / "literal_marker.svg"
            lit_spec.write_text(
                json.dumps({
                    "code": 'const sample = \'data-kami-spec="{}" data-kami-chart="bar"\';\nconsole.log(sample);',
                    "language": "typescript",
                    "title": "마커 문자열 리터럴",
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            lit_gen = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "code-block", str(lit_spec), str(lit_svg)],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(lit_gen.returncode, 0, lit_gen.stderr)
            lit_contract = tmp_path / "literal_marker.contract.json"
            lit_contract.write_text(
                json.dumps({
                    "kind": "code-block",
                    "svg": "literal_marker.svg",
                    "caption": "차트 마커 문자열을 포함한 코드블록",
                    "reason": "본문 문자열이 XML 요소 속성과 충돌하지 않음을 검증",
                    "facts": [{"source": "회귀 테스트", "statement": "코드 리터럴 보존", "represented_at": "1행"}],
                    "labels": ["마커 문자열 리터럴", "TypeScript"],
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            lit_vis = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(lit_contract), str(tmp_path / "lit_out.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(lit_vis.returncode, 0, lit_vis.stderr)

            # 8) b3 regression: non-code-block SVG mentioning data-kami-code-spec= in <text> is not falsely flagged
            arch_svg = tmp_path / "arch_text.svg"
            arch_svg.write_text(
                '<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="title desc" '
                'width="640" height="120" viewBox="0 0 640 120">'
                '<title id="title">속성 설명 도식</title><desc id="desc">data-kami-code-spec 문자열 언급</desc>'
                '<rect x="1" y="1" width="638" height="118" fill="#f5f4ed" stroke="#b8b7b0"/>'
                '<text x="24" y="68" font-family="Pretendard, sans-serif" font-size="18" fill="#141413">'
                '참고: data-kami-code-spec="{}"</text>'
                '</svg>',
                encoding="utf-8",
            )
            arch_contract = tmp_path / "arch_text.contract.json"
            arch_contract.write_text(
                json.dumps({
                    "kind": "architecture",
                    "svg": "arch_text.svg",
                    "caption": "일반 도식의 텍스트 언급",
                    "reason": "텍스트 노드의 속성명 문자열 오탐 방지 검증",
                    "facts": [{"source": "회귀 테스트", "statement": "일반 도식 통과", "represented_at": "본문 텍스트"}],
                    "labels": ['참고: data-kami-code-spec="{}"'],
                }, ensure_ascii=False),
                encoding="utf-8",
            )
            arch_vis = subprocess.run(
                [str(binary), "--root", str(SKILL_ROOT), "visual", str(arch_contract), str(tmp_path / "arch_out.svg")],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
            self.assertEqual(arch_vis.returncode, 0, arch_vis.stderr)


if __name__ == "__main__":
    unittest.main()
