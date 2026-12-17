"""Run with the package Python from the project root."""
import unittest

from docx.oxml.ns import qn

from office_math import office_math
from report_math import resolve_blocks, resolve_formulas


class ReportMath(unittest.TestCase):
    def test_rows_and_code(self):
        tex = (r"\begin{align}x&=\begin{matrix}1\\2\end{matrix}\label{x}\tag{1}\\"
               r"y&=\eqref{x}\tag{B.2}\label{y}\end{align}")
        nodes = [
            {"t": "RawInline", "c": ["tex", r"\eqref{y}"]},
            {"t": "RawBlock", "c": ["latex", tex]},
            {"t": "Math", "c": [{"t": "InlineMath"}, r"\eqref{x}"]},
            {"t": "Code", "c": [[], r"\eqref{unknown}"]},
        ]
        resolved = resolve_blocks(nodes)
        self.assertEqual(nodes[0], {"t": "Str", "c": "(B.2)"})
        self.assertIn(r"y&={\text{(1)}}\tag{B.2}", resolved[0]["tex"])
        self.assertEqual(resolved[1]["tex"], r"{\text{(1)}}")
        self.assertEqual(nodes[-1]["c"][1], r"\eqref{unknown}")

    def test_rejected_references(self):
        for sources in [(r"\eqref{x}",), (r"\label{x}", r"\eqref{x}"),
                        (r"a\tag{1}\label{x}", r"b\label{x}\tag{2}"),
                        (r"x\tag{1}\tag{2}",), (r"x\label{x}\label{y}",)]:
            with self.subTest(sources=sources), self.assertRaises(ValueError):
                resolve_formulas([dict(tex=s, display=True) for s in sources])

    def test_pandoc_math_and_warning(self):
        version = (1, 23, 1, 1)
        equation, reason = office_math(dict(tex=r"\frac{a}{b}\tag{A.2}\label{f}", display=True),
                                       version, 10.5)
        self.assertIsNone(reason)
        self.assertEqual(equation.tag, qn("m:oMathPara"))
        self.assertIsNotNone(equation.find(".//" + qn("m:f")))
        self.assertEqual("".join(equation.itertext()), "ab\u2003(A.2)")
        equation, reason = office_math(dict(tex=r"\ce{H2O}", display=False), version, 10.5)
        self.assertIsNone(equation)
        self.assertIn("warning", reason)


if __name__ == "__main__":
    unittest.main()
