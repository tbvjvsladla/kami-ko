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
import pymupdf  # noqa: E402
import pypandoc  # noqa: E402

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
            bg = theme["ui"]["background"]

            for role, fg in theme["tokens"].items():
                ratio = vscode_theme.contrast_ratio(fg, bg)
                self.assertGreaterEqual(
                    ratio,
                    4.5,
                    f"{theme_name} token {role!r} ({fg} on {bg}) contrast {ratio:.2f} < 4.5",
                )

            for ui_key in vscode_theme.READABLE_UI_KEYS:
                fg = theme["ui"][ui_key]
                ratio = vscode_theme.contrast_ratio(fg, bg)
                self.assertGreaterEqual(
                    ratio,
                    4.5,
                    f"{theme_name} ui {ui_key!r} ({fg} on {bg}) contrast {ratio:.2f} < 4.5",
                )

            for shell_name, prompt_map in theme["prompts"].items():
                for part, fg in prompt_map.items():
                    ratio = vscode_theme.contrast_ratio(fg, bg)
                    self.assertGreaterEqual(
                        ratio,
                        4.5,
                        f"{theme_name} prompt {shell_name}.{part} ({fg} on {bg}) contrast {ratio:.2f} < 4.5",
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


if __name__ == "__main__":
    unittest.main()
