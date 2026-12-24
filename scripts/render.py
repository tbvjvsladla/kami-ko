"""최신 Kami의 공통 HTML→PDF 전문 렌더 경로. 수식·코드·메타데이터·문서 구조를 보존한다."""
from __future__ import annotations

import functools
import os
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

from highlight import highlight_code_blocks
from math_render import MathRenderError, render_latex_in_html
from optional_deps import (
    MissingDepError,
    require_pypdf_reader,
    require_pypdf_writer,
    require_weasyprint_html,
)

PDF_LINK_SCHEMES = ("http:", "https:", "mailto:", "tel:")


@functools.lru_cache(maxsize=1)
def infer_author() -> str:
    """git 설정, KAMI_AUTHOR, 기본값 순서로 PDF의 미지정 메타데이터 작성자를 찾고 캐시한다."""
    try:
        result = subprocess.run(
            ["git", "config", "user.name"],
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode == 0 and result.stdout.strip():
            return result.stdout.strip()
    except FileNotFoundError:
        pass

    if env_author := os.environ.get("KAMI_AUTHOR"):
        return env_author

    return "Kami"


def set_pdf_metadata(pdf_path: Path, author: str | None = None) -> None:
    """pypdf로 placeholder 메타데이터를 갱신한다. 문서 outline·목적지·언어를 보존한다."""
    try:
        PdfReader = require_pypdf_reader()
        PdfWriter = require_pypdf_writer()
    except MissingDepError:
        return

    if not pdf_path.exists():
        return

    reader = PdfReader(str(pdf_path))

    existing = reader.metadata or {}
    needs_update = False
    metadata = dict(existing)

    if author and existing.get("/Author"):
        author_value = str(existing["/Author"])
        if "{{" in author_value and "}}" in author_value:
            metadata["/Author"] = author
            needs_update = True

    if metadata.get("/Producer") != "Kami":
        metadata["/Producer"] = "Kami"
        needs_update = True
    if metadata.get("/Creator") != "Kami":
        metadata["/Creator"] = "Kami"
        needs_update = True

    if not needs_update:
        return

    # Clone the whole document catalog, not only its pages. WeasyPrint writes
    # useful document-level structures such as outlines, named destinations,
    # and /Lang; rebuilding from add_page() silently discards those while the
    # page count and pixels still look correct.
    writer = PdfWriter()
    writer.clone_document_from_reader(reader)
    writer.add_metadata(metadata)

    with open(pdf_path, "wb") as f:
        writer.write(f)


def render_pdf(src: Path, out: Path) -> int:
    """TeX 렌더·코드 강조·WeasyPrint·메타데이터·페이지 파싱을 수행한다. 의존성·수식·최종 파일 검증 실패를 호출자에게 전달한다."""
    HTML = require_weasyprint_html()
    PdfReader = require_pypdf_reader()

    out.parent.mkdir(parents=True, exist_ok=True)
    html_text = src.read_text(encoding="utf-8")
    html_text = render_latex_in_html(html_text)
    html_text = highlight_code_blocks(html_text)
    # Build and validate beside the destination, then atomically replace it.
    # Metadata stamping and the final page read can still fail after WeasyPrint
    # succeeds; writing straight to `out` would destroy the last good artifact
    # before the caller learns that the render failed.
    with tempfile.TemporaryDirectory(
        dir=out.parent,
        prefix=f".{out.name}-",
    ) as staging_dir:
        candidate = Path(staging_dir) / out.name
        document = HTML(string=html_text, base_url=str(src.parent)).render()
        for page in document.pages:
            # WeasyPrint turns a link to a file into an absolute address. It would show the author's
            # folders and lead nowhere on another computer, so only the text of the link stays.
            page.links = [
                link for link in page.links
                if link[0] == "internal" or link[1].lower().startswith(PDF_LINK_SCHEMES)
            ]
        document.write_pdf(str(candidate))
        set_pdf_metadata(candidate, author=infer_author())
        page_count = len(PdfReader(str(candidate)).pages)
        os.replace(candidate, out)
    return page_count


