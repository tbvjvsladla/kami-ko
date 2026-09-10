"""프로젝트 문서 전문 라이브러리를 가져오고 누락 시 uv 설치와 네이티브 의존성을 안내한다."""
from __future__ import annotations

import importlib
import importlib.metadata
import shutil
import struct
import subprocess
import sys
from pathlib import Path

from math_render import probe_mathjax
from shared import ROOT, configure_weasyprint_runtime, kami_version

# On Linux, WeasyPrint links against cairo / pango / harfbuzz at runtime; a bare
# `pip install weasyprint` succeeds but then fails to load with a cryptic
# "cannot load library 'libgobject-2.0'" until the native libs are present. Spell
# them out so the error message is actionable on a fresh Linux box.
_LINUX_NATIVE_LIBS = (
    "Linux also needs native libs: "
    "sudo apt-get install -y libcairo2 libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz0b "
    "(Debian/Ubuntu), or `sudo dnf install cairo pango harfbuzz` (Fedora/RHEL)"
)

WEASYPRINT_INSTALL_HINT = "패키지 root에서 scripts/setup.sh 또는 scripts/setup.ps1"
if sys.platform.startswith("linux"):
    WEASYPRINT_INSTALL_HINT = f"{WEASYPRINT_INSTALL_HINT}. {_LINUX_NATIVE_LIBS}"
PYMUPDF_INSTALL_HINT = "패키지 root에서 scripts/setup.sh 또는 scripts/setup.ps1"


class MissingDepError(RuntimeError):
    """요청한 전문 문서 의존성을 사용할 수 없을 때 발생한다."""


def require_weasyprint_html():
    """네이티브 환경을 준비한 뒤 weasyprint.HTML을 가져온다."""
    configure_weasyprint_runtime()
    try:
        from weasyprint import HTML
        return HTML
    except ImportError as exc:
        raise MissingDepError(
            f"missing weasyprint. {WEASYPRINT_INSTALL_HINT}"
        ) from exc


def _require_pypdf_attr(name: str):
    try:
        import pypdf
    except ImportError as exc:
        raise MissingDepError(
            f"missing pypdf. {WEASYPRINT_INSTALL_HINT}"
        ) from exc
    return getattr(pypdf, name)


def require_pypdf_reader():
    """pypdf.PdfReader를 가져온다."""
    return _require_pypdf_attr("PdfReader")


def require_pypdf_writer():
    """pypdf.PdfWriter를 가져온다."""
    return _require_pypdf_attr("PdfWriter")


def require_pymupdf():
    """fitz 이름의 PyMuPDF 모듈을 가져온다."""
    try:
        import fitz
        return fitz
    except ImportError as exc:
        raise MissingDepError(
            f"missing PyMuPDF. {PYMUPDF_INSTALL_HINT}"
        ) from exc

