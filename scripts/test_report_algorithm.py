"""Run with runtime/.venv/bin/python -B scripts/test_report_algorithm.py."""
import copy
import json
import unittest
from unittest.mock import Mock

from report_algorithm import parse
from report_facts import report_blocks
from report_math import resolve_blocks


class Algorithms(unittest.TestCase):
    def test_condition_and_return(self):
        raw = r"""\begin{algorithmic}[1]
\REQUIRE $n$
\For{$i=1$}
\If{$x$}
\State \Return $\frac{x_{i}}{2}$
\Else
\STATE 0
\EndIf
\ENDFOR
\end{algorithmic}"""
        rows = parse(dict(algorithm="algorithmic", source=raw), 3)
        self.assertEqual(rows, [[0, "Algorithm 3"], [0, "Require: $n$"],
                                [0, "1. for $i=1$ do"], [1, "2. if $x$ then"],
                                [2, r"3. return $\frac{x_{i}}{2}$"], [1, "4. else"],
                                [2, "5. 0"], [1, "6. end if"], [0, "7. end for"]])
        blocks = [dict(t="RawBlock", c=["tex", raw])]
        self.assertEqual(resolve_blocks(blocks)[-1]["tex"], r"\frac{x_{i}}{2}")
        self.assertEqual(blocks[0]["t"], "Div")

    def test_state_text_is_not_control_flow(self):
        raw = r"""\begin{algorithm}
\begin{algorithmic}
\If{$x$}
\State Function value is $x$
\State end if
\State Algorithm 2 설명
\State Require: 조건
\EndIf
\end{algorithmic}
\end{algorithm}"""
        self.assertEqual(parse(dict(algorithm="tex", source=raw), 1), [
            [0, "Algorithm 1"], [0, "1. if $x$ then"], [1, "2. Function value is $x$"],
            [1, "3. end if"], [1, "4. Algorithm 2 설명"], [1, "5. Require: 조건"],
            [0, "6. end if"]])

    def test_escaped_dollar(self):
        rows = parse(dict(algorithm="algpseudocode", source=r"\State \$5"), 1)
        self.assertEqual(rows[1], [0, r"1. \$5"])

    def test_latex_boundaries(self):
        for body, error in [
            ("\\If{$x$}\n\\State end if", "incomplete block"),
            ("\\If{x}\n\\begin{algorithmic}\n\\EndIf\n\\end{algorithmic}", "unmatched"),
            ("\\begin{algorithmic}\n\\If{x}\n\\end{algorithmic}\n\\EndIf", "environment mismatch"),
            (r"\State $x$ \Unknown{y}", "unsupported command"),
            (r"\State \(x\)", "unsupported command"),
            (r"\State \[x\]", "unsupported command"),
            (r"\State \;", "unsupported command"),
            (r"\State \If{x}", "unsupported command"),
            (r"\Require $x$ \Comment{y}" + "\n" + r"\State y", "unsupported command"),
            (r"\caption{합 \Unknown{x}}" + "\n" + r"\State y", "unsupported command"),
        ]:
            with self.subTest(body=body), self.assertRaisesRegex(ValueError, error):
                parse(dict(algorithm="algpseudocode", source=body), 1)

    def test_reject(self):
        for body in ["if x\n  y\nend for", "if x\ny\nend", "else", "if x", "return $x",
                     "if x\nelse\nelse\nend if", "return $$", "if x\n  y\n   z\nend"]:
            with self.subTest(body=body), self.assertRaises(ValueError):
                parse(dict(algorithm="pseudocode", source="Algorithm 1 합\n"+body), 1)
        for body in [r"\Unknown{x}", "\\If{x}\n\\EndFor", "\\begin{algorithmic}\n\\State y"]:
            with self.subTest(body=body), self.assertRaises(ValueError):
                parse(dict(algorithm="algpseudocode", source=body), 1)

    def test_original_and_visible_rows(self):
        raw = "Algorithm 8 합\nfor i\n    값\nend"
        ref = dict(algorithm="pseudocode", source=raw,
                   rows=[[0, "Algorithm 8 합"], [0, "1. for i"], [1, "2. 값"], [0, "3. end"]])
        path = Mock()
        blocks = [dict(t="CodeBlock", c=[["", [kind], []], text])
                  for kind, text in [("pseudocode", raw), ("python", "  y")]]
        path.read_text.return_value = json.dumps({"blocks": blocks, "pandoc-api-version": [1]})
        item = dict(text=[ref, {"code": "  y"}], visuals=[])
        self.assertEqual(report_blocks(item, path, str)[0][2], ["2. 값"])
        for key, value in (("source", raw.replace("8", "9")), ("algorithm", "tex"),
                           ("source", raw.replace("값", "$x$"))):
            bad = copy.deepcopy(item)
            bad["text"][0][key] = value
            with self.assertRaises(ValueError):
                report_blocks(bad, path, str)
        for row in [[0, "2. 값"], [1, "3. 값"], [1, "2. $x$"]]:
            bad = copy.deepcopy(item)
            bad["text"][0]["rows"][2] = row
            with self.assertRaises(ValueError):
                report_blocks(bad, path, str)
        item["text"][1]["code"] = " y"
        with self.assertRaises(ValueError):
            report_blocks(item, path, str)


if __name__ == "__main__":
    unittest.main()
