"""Regression checks for long papers with inline math."""
from pathlib import Path
from types import SimpleNamespace
import os
import unittest
from unittest.mock import patch
from xml.etree import ElementTree

from facts import report_body
from math_render import _render_svg


class PaperLayout(unittest.TestCase):
    def test_running_titles_do_not_interrupt_body(self):
        box = SimpleNamespace(content_box_y=lambda: 80, height=800)
        pages = [[(0, 80, 30, 93, "다음"), (0, 710, 30, 723, "9 · 제목")],
                 [(0, 20, 30, 33, "제목"), (0, 80, 30, 93, "단어")]]
        self.assertEqual("".join(report_body(p, box) for p in pages), "다음단어")

    def test_inequality_and_slanted_accent(self):
        runtime = Path(__file__).resolve().parents[1] / "runtime"
        node = runtime / ("node/node.exe" if os.name == "nt" else "node/bin/node")
        with patch.dict(os.environ, KAMI_RUNTIME_ROOT=str(runtime), KAMI_NODE=str(node)):
            comparison, accent = _render_svg([dict(tex=t, display=False) for t in ("k<n", r"\tilde f")])
        self.assertEqual(ElementTree.fromstring(comparison).find(".//*[@data-latex]").get("data-latex"), "k<n")
        svg = ElementTree.fromstring(accent)[0]
        left, _, width, _ = map(float, svg.get("viewBox").split())
        self.assertLess(left, 0)
        self.assertGreater(left + width, 600)


if __name__ == "__main__":
    unittest.main()
