"""Translate report algorithms to editable Pandoc paragraphs."""
import re

OPEN = {"for", "while", "if", "procedure", "function"}
KEYWORD = re.compile(r"^(end(?: (?:for|while|if|procedure|function))?|else if|else|for|while|if|procedure|function|return|Require:|Ensure:)(?= |$)", re.I)
ENV = re.compile(r"\\(begin|end)\{(algorithm|algorithmic|algpseudocode)\}(?:\[[^\]]*\])?")


def source(node):
    if node.get("t") == "CodeBlock":
        attr, text = node["c"]
        if attr[1] and attr[1][0] in ("pseudocode", "algorithmic", "algpseudocode"):
            return {"algorithm": attr[1][0], "source": text}
    if node.get("t") == "RawBlock":
        fmt, text = node["c"]
        if fmt in ("tex", "latex") and ENV.match(text.lstrip()):
            return {"algorithm": fmt, "source": text}


def latex_line(line):
    cmd = re.fullmatch(r"\\([a-zA-Z]+)(.*)", line)
    if not cmd:
        raise ValueError("expected LaTeX command")
    name, arg = cmd[1].lower(), cmd[2].strip()
    if name in ("procedure", "function"):
        pair = re.fullmatch(r"\{([^{}]+)\}\{(.*)\}", arg)
        if pair:
            return name, f"{name} {pair[1]}({pair[2]})"
    if arg.startswith("{") and arg.endswith("}"):
        arg = arg[1:-1].strip()
    if name in ("require", "ensure", "state", "return") and arg:
        if name == "state":
            if re.match(r"\\return(?![a-z])", arg, re.I):
                return latex_line(arg)
            return name, arg
        if name == "return":
            return name, "return " + arg
        return name + ":", name.title() + ": " + arg
    if name in ("for", "if", "while", "elsif", "elseif") and arg:
        keyword = "else if" if name in ("elsif", "elseif") else name
        return keyword, keyword + " " + arg + (" then" if keyword.endswith("if") else " do")
    if not arg and name.startswith("end") and name[3:] in OPEN:
        keyword = "end " + name[3:]
        return keyword, keyword
    if not arg and name in ("else", "return"):
        return name, name
    raise ValueError(f"unsupported command or arguments: {line}")


def parts(text, *, latex=False):
    pieces = re.split(r"(?<!\\)\$", text)
    if len(pieces) % 2 == 0:
        raise ValueError("unclosed inline math")
    for index, piece in enumerate(pieces):
        if index % 2:
            if not piece.strip():
                raise ValueError("empty inline math")
            yield {"tex": piece, "display": False}
        elif piece:
            if latex and (command := re.search(r"\\(?:[A-Za-z]+|[^$]|$)", piece)):
                raise ValueError(f"unsupported command: {command[0]}")
            yield piece.replace(r"\$", "$")


def parse(item, ordinal):
    plain = item["algorithm"] == "pseudocode"
    title = None
    rows, stack = [], []
    unit = None
    number = 0
    for line_no, raw in enumerate(item["source"].splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        try:
            key = None
            if not plain:
                if match := ENV.fullmatch(line):
                    if match[1] == "begin":
                        stack.append(match[2])
                    elif not stack or stack.pop() != match[2]:
                        raise ValueError("environment mismatch")
                    continue
                if caption := re.fullmatch(r"\\caption\{(.+)\}", line, re.I):
                    line = caption[1]
                    if not re.match(r"Algorithm \d+ ", line):
                        line = f"Algorithm {ordinal} {line}"
                elif line.startswith("\\"):
                    key, line = latex_line(line)
            if key is None and re.fullmatch(r"Algorithm \d+ .+", line):
                if title or rows:
                    raise ValueError("misplaced title")
                title = line
                list(parts(title, latex=not plain))
                continue
            if plain and not title:
                raise ValueError("expected Algorithm N title")
            if key is None:
                match = KEYWORD.match(line)
                key = match[1].lower() if match else ""
            if key.startswith(("end", "else")):
                expected = "if" if key.startswith("else") else key[4:]
                if key.startswith("end") and line.lower() != key:
                    raise ValueError("invalid closing statement")
                allowed = {"if", "else"} if key == "end if" else {expected}
                if key == "end":
                    allowed = OPEN | {"else"}
                if not stack or stack[-1] not in allowed:
                    raise ValueError("unmatched " + key)
                stack.pop()
            depth = sum(frame in OPEN or frame == "else" for frame in stack)
            if plain:
                indent = len(raw) - len(raw.lstrip(" "))
                if depth and unit is None:
                    unit = indent
                if "\t" in raw or indent != depth * (unit or 1):
                    raise ValueError("incorrect indentation")
            if key in OPEN:
                stack.append(key)
            elif key.startswith("else"):
                stack.append("else" if key == "else" else "if")
            if key in ("require:", "ensure:"):
                if depth or not line[len(key):].strip():
                    raise ValueError("expected top-level precondition or result")
            else:
                number += 1
                line = f"{number}. {line}"
            list(parts(line, latex=not plain))
            rows.append([depth, line])
        except ValueError as error:
            raise ValueError(f"algorithm {ordinal} line {line_no}: {error}") from error
    if stack or not number or not re.match(r"\d+\. ", rows[-1][1]):
        raise ValueError(f"algorithm {ordinal}: incomplete block {stack}")
    return [[0, title or f"Algorithm {ordinal}"], *rows]


def style(index, depth, text, count):
    role = ("title" if not index else "last" if index == count - 1 else
            "body" if re.match(r"\d+\. ", text) else "given")
    return f"KamiAlgorithm-{role}-{depth}"


def paragraph(index, depth, text, count):
    name = style(index, depth, text, count)
    indent = 30 + 14 * depth if re.match(r"\d+\.", text) else 0
    attr = ["", ["kami-algorithm", name.split("-")[1]],
            [["custom-style", name], ["style", f"padding-left:{indent}pt"]]]
    inline = []
    if index and (num := re.match(r"\d+\.", text)):
        margin = f"margin-left:-{indent}pt;margin-right:{indent-27}pt"
        number = ["", ["line-number"], [["style", margin]]]
        inline.append({"t": "Span", "c": [number, [{"t": "Str", "c": num[0]}]]})
        inline.append({"t": "Space"})
        text = text[num.end()+1:]
    keyword = KEYWORD.match(text)
    if keyword:
        inline.append({"t": "Strong", "c": [{"t": "Str", "c": keyword[0]}]})
        text = text[keyword.end():]
    for part in parts(text):
        if isinstance(part, str):
            inline.append({"t": "Str", "c": part})
        else:
            inline.append({"t": "Math", "c": [{"t": "InlineMath"}, part["tex"]]})
    if not index:
        inline = [{"t": "Strong", "c": inline}]
    return {"t": "Div", "c": [attr, [{"t": "Para", "c": inline}]]}


# Reserve space for wrapping and borders within roughly 700 pt of A4 body.
# At about 20 pt per row, 30 rows leave 100 pt for that allowance.
SHORT_ROWS = 30


def expand(blocks):
    ordinal = 0
    for node in blocks:
        if item := source(node):
            ordinal += 1
            rows = parse(item, ordinal)
            layout = [["style", "break-inside:avoid"]] if len(rows) <= SHORT_ROWS else []
            node.update(t="Div", c=[["", ["kami-algorithm-block"], layout], [
                paragraph(i, depth, text, len(rows)) for i, (depth, text) in enumerate(rows)]])


def format_docx(doc):
    from docx.oxml import OxmlElement
    from docx.oxml.ns import qn
    from docx.shared import Pt

    block = []
    for p in doc.paragraphs:
        if not p.style.name.startswith("KamiAlgorithm-"):
            continue
        _, role, depth = p.style.name.split("-")
        fmt = p.paragraph_format
        fmt.keep_together = True
        fmt.keep_with_next = role in ("title", "given")
        block.append(fmt)
        if role == "last":
            if len(block) <= SHORT_ROWS:
                for previous in block[:-1]:
                    previous.keep_with_next = True
            block.clear()
        fmt.space_before = Pt(8 if role == "title" else 0)
        fmt.space_after = Pt(8 if role == "last" else 2)
        if role in ("body", "last"):
            indent = Pt(30 + 14 * int(depth))
            fmt.left_indent = indent
            fmt.first_line_indent = -indent
            fmt.tab_stops.add_tab_stop(indent)
            if p.runs[1].text != " ":
                raise ValueError("missing algorithm number separator")
            p.runs[1].text = "\t"
        if role in ("title", "last"):
            border = OxmlElement("w:pBdr")
            for side in ("top", "bottom") if role == "title" else ("bottom",):
                rule = OxmlElement("w:" + side)
                for key, value in (("val", "single"), ("sz", "6"), ("space", "3")):
                    rule.set(qn("w:" + key), value)
                border.append(rule)
            p._p.get_or_add_pPr().insert_element_before(border, "w:tabs", "w:spacing", "w:ind")
