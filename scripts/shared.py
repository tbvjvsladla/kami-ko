"""두 문서 모드의 템플릿·스키마·색상 토큰과 공통 경로를 관리한다."""
from __future__ import annotations

import functools
import json
import os
import sys
from pathlib import Path
from typing import Any, NamedTuple


class TemplateSpec(NamedTuple):
    """두 모드 템플릿의 파일명과 예시 페이지 상한이다. 0은 제한 없음이다."""
    source: str
    build_max_pages: int

ROOT = Path(__file__).resolve().parent.parent
# In a repository checkout the skill lives at <repo>/skills/kami and the
# website at <repo>/site; an installed skill has neither. Use repository tooling
# as the marker so a missing site cannot silently disable repository checks.
REPO_ROOT = (
    ROOT.parent.parent
    if ROOT.parent.name == "skills"
    and (ROOT.parent.parent / "scripts" / "package-skill.sh").is_file()
    else None
)
SITE_ROOT = REPO_ROOT / "site" if REPO_ROOT else None
TEMPLATES = ROOT / "assets" / "templates"
DIAGRAMS = ROOT / "assets" / "diagrams"
EXAMPLES = ROOT / "assets" / "examples"
TOKENS_FILE = ROOT / "references" / "tokens.json"
CHECKS_THRESHOLDS_FILE = ROOT / "references" / "checks_thresholds.json"
SCHEMAS_DIR = ROOT / "references" / "schemas"

# Canonical parchment background color, kept here so build/density
# checks share one source of truth instead of redefining the RGB triple.
PARCHMENT_RGB = (0xF5, 0xF4, 0xED)

_HOMEBREW_PREFIXES = (Path("/opt/homebrew"), Path("/usr/local"))


def _default_cache_dir() -> Path:
    """호출자가 지정한 프로젝트 fontconfig 캐시 경로를 반환한다."""
    if sys.platform == "darwin":
        return Path("/private/tmp/kami-fontconfig-cache")
    xdg = os.environ.get("XDG_CACHE_HOME")
    if xdg:
        return Path(xdg)
    return Path.home() / ".cache"


def configure_weasyprint_runtime() -> None:
    """네이티브 라이브러리 검색 경로를 준비한다. Linux는 시스템 로더와 프로젝트 fontconfig를 따른다."""
    if sys.platform != "darwin":
        return

    os.environ.setdefault("XDG_CACHE_HOME", str(_default_cache_dir()))

    brew_lib = next(
        (p / "lib" for p in _HOMEBREW_PREFIXES if (p / "lib" / "libgobject-2.0.dylib").exists()),
        None,
    )
    if brew_lib is None:
        return

    existing = os.environ.get("DYLD_FALLBACK_LIBRARY_PATH", "")
    paths = [path for path in existing.split(":") if path]
    brew_lib_str = str(brew_lib)
    if brew_lib_str in paths:
        return

    os.environ["DYLD_FALLBACK_LIBRARY_PATH"] = ":".join([brew_lib_str, *paths])

# Cool / neutral gray hex values that violate the "warm undertone only" rule.
COOL_GRAY_BLOCKLIST = {
    "#888", "#888888", "#666", "#666666", "#999", "#999999",
    "#ccc", "#cccccc", "#ddd", "#dddddd", "#eee", "#eeeeee",
    "#111", "#111111", "#222", "#222222", "#333", "#333333",
    "#444", "#444444", "#555", "#555555", "#777", "#777777",
    "#aaa", "#aaaaaa", "#bbb", "#bbbbbb",
    # Tailwind 계열 차가운 회색
    "#6b7280", "#9ca3af", "#d1d5db", "#e5e7eb", "#f3f4f6",
    "#4b5563", "#374151", "#1f2937", "#111827",
    # Bootstrap 계열 중립 회색
    "#f8f9fa", "#e9ecef", "#dee2e6", "#ced4da", "#adb5bd",
    "#6c757d", "#495057", "#343a40", "#212529",
}


# ---------------------------------------------------------------------------
# 두 모드 템플릿 등록부
#
# Single source of truth for HTML targets used by build.py.
# 필드의 의미는 TemplateSpec을 참고한다.
# ---------------------------------------------------------------------------
HTML_TEMPLATES: dict[str, TemplateSpec] = {
    "long-doc-ko": TemplateSpec("long-doc-ko.html",0),
    "long-doc-en": TemplateSpec("long-doc-en.html",0),
    "slides-weasy-ko": TemplateSpec("slides-weasy-ko.html",0),
    "slides-weasy-en": TemplateSpec("slides-weasy-en.html",0),
}
SCREEN_TEMPLATES = {}
MARP_TEMPLATES = {}
PPTX_TEMPLATES = {"slides-ko":"slides-en.py","slides-en":"slides-en.py"}
DIAGRAM_TEMPLATES = {
    "diagram-architecture":       "architecture.html",
    "diagram-architecture-board": "architecture-board.html",
    "diagram-flowchart":     "flowchart.html",
    "diagram-quadrant":      "quadrant.html",
    "diagram-bar-chart":     "bar-chart.html",
    "diagram-line-chart":    "line-chart.html",
    "diagram-donut-chart":   "donut-chart.html",
    "diagram-state-machine": "state-machine.html",
    "diagram-timeline":      "timeline.html",
    "diagram-swimlane":      "swimlane.html",
    "diagram-tree":          "tree.html",
    "diagram-layer-stack":   "layer-stack.html",
    "diagram-venn":          "venn.html",
    "diagram-candlestick":   "candlestick.html",
    "diagram-waterfall":     "waterfall.html",
    # Mermaid 원문에서 만든 다이어그램 예시
    "diagram-sequence":      "sequence.html",
    "diagram-class":         "class.html",
    "diagram-er":            "er.html",
    "diagram-radar": "radar.html",
}

PUBLIC_DOCUMENT_TEMPLATE_KINDS = {"long-doc","slides"}

def public_template_kind(name: str) -> str:
    """언어별 템플릿 이름을 long-doc 또는 slides 모드에 대응한다."""
    for suffix in ("-en", "-ko"):
        if name.endswith(suffix):
            name = name[: -len(suffix)]
            break
    if name.startswith("slides-weasy"):
        return "slides"
    return name


def public_document_template_kinds() -> set[str]:
    """HTML registry에서 실제 문서 모드 집합을 계산해 추가 모드 유입을 검사할 수 있게 한다."""
    return {
        public_template_kind(name)
        for name in HTML_TEMPLATES
    }


def public_document_template_count() -> int:
    return len(public_document_template_kinds())


def rel_to_root(path: Path) -> Path:
    """가능하면 스킬 root 기준 상대 경로, 아니면 원래 경로를 반환한다."""
    return path.relative_to(ROOT) if path.is_relative_to(ROOT) else path


def default_example_pdfs() -> list[str]:
    """예시 PDF의 목록을 반환한다."""
    return [str(p) for p in sorted(EXAMPLES.glob("*.pdf"))]


def iter_template_files(
    *,
    include_py: bool = False,
    include_diagrams: bool = False,
    include_marp_css: bool = False,
) -> list[Path]:
    """지정한 템플릿과 다이어그램 파일을 일관된 순서로 모은다."""
    targets: list[Path] = list(TEMPLATES.glob("*.html"))
    if include_py:
        targets.extend(TEMPLATES.glob("*.py"))
    if include_diagrams and DIAGRAMS.exists():
        targets.extend(DIAGRAMS.glob("*.html"))
    if include_marp_css:
        marp_dir = TEMPLATES / "marp"
        if marp_dir.exists():
            targets.extend(marp_dir.glob("*.css"))
    return sorted(targets)


@functools.lru_cache(maxsize=1)
def kami_version() -> str:
    """VERSION 파일의 스킬 버전을 읽어 캐시한다."""
    return (ROOT / "VERSION").read_text(encoding="utf-8").strip()


@functools.lru_cache(maxsize=1)
def load_tokens() -> dict[str, str]:
    return json.loads(TOKENS_FILE.read_text(encoding="utf-8"))


def token_value(name: str) -> str:
    key = name if name.startswith("--") else f"--{name}"
    return load_tokens()[key]


def build_targets() -> dict[str, tuple[str, int]]:
    """템플릿 이름과 파일·페이지 상한의 대응표를 반환한다."""
    return {name: (spec.source, spec.build_max_pages) for name, spec in HTML_TEMPLATES.items()}


def screen_targets() -> dict[str, str]:
    """화면 전용 템플릿 목록을 반환한다. kami-ko에서는 비어 있다."""
    return dict(SCREEN_TEMPLATES)


def pptx_targets() -> dict[str, str]:
    """한·영 PPTX helper의 경로를 반환한다."""
    return dict(PPTX_TEMPLATES)


def marp_targets() -> dict[str, str]:
    """Marp 템플릿 목록을 반환한다. kami-ko에서는 비어 있다."""
    return dict(MARP_TEMPLATES)


def diagram_targets() -> dict[str, str]:
    """다이어그램 예시의 경로를 반환한다."""
    return dict(DIAGRAM_TEMPLATES)


@functools.lru_cache(maxsize=1)
def load_checks_thresholds() -> dict[str, Any]:
    """원본의 리듬·밀도·고아줄 검토 기본값을 읽는다."""
    if CHECKS_THRESHOLDS_FILE.exists():
        return json.loads(CHECKS_THRESHOLDS_FILE.read_text(encoding="utf-8"))
    return {
        "rhythm": {"max_content_run": 5, "divider_min_deck_size": 12},
        "density": {"warn_pct": 0.25, "sparse_pct": 0.50, "dpi": 36},
        "resume_balance": {
            "min_fill_pct": 0.83,
            "max_fill_pct": 0.95,
            "max_gap_pct": 0.12,
            "dpi": 36,
        },
        "orphan": {"max_words": 2, "max_chars": 15},
        "visual": {"dpi": 110},
    }


def content_schema_types() -> list[str]:
    """실제 존재하는 두 내용 schema의 이름을 반환한다."""
    if not SCHEMAS_DIR.exists():
        return []
    return sorted(p.stem for p in SCHEMAS_DIR.glob("*.json"))
