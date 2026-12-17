"""Resolve report references before converting individual Pandoc math nodes."""
import re

# Consume escaped characters before scanning braces and row separators.
TOKEN = re.compile(r"\\(label|tag\*?|eqref|ref|begin|end)\s*\{([^{}]*)\}|\\.|%[^\n]*|[{}]")
REFERENCE = re.compile(r"\\(eqref|ref)\s*\{([^{}]*)\}")


def math_nodes(node):
    if isinstance(node, list):
        for child in node:
            yield from math_nodes(child)
    elif isinstance(node, dict):
        kind = node.get("t")
        if kind == "Math":
            yield node
        elif kind in ("RawInline", "RawBlock") and node["c"][0] in ("tex", "latex"):
            yield node
        elif kind not in ("CodeBlock", "Code"):
            for child in node.values():
                yield from math_nodes(child)


def formula(node):
    mode, text = node["c"]
    if node["t"] == "Math":
        return dict(tex=text, display=mode["t"] == "DisplayMath")
    if mode in ("tex", "latex") and text.lstrip().startswith(r"\begin{"):
        return dict(tex=text, display=True)
    return None


def declarations(text, index):
    row = {}
    depth = 0
    environments = []
    for match in TOKEN.finditer(text):
        command, value = match.groups()
        token = match[0]
        if command == "begin":
            environments.append(value)
        elif command == "end" and environments:
            environments.pop()
        elif token == "{":
            depth += 1
        elif token == "}":
            depth -= 1
        elif token == r"\\" and not depth and environments in (
                ["align"], ["align*"], ["gather"], ["gather*"], ["alignat"], ["alignat*"]):
            yield row
            row = {}
        elif command in ("label", "tag", "tag*"):
            key = command.rstrip("*")
            if key in row or not value.strip():
                raise ValueError(f"formula {index}: duplicate or empty {key}")
            row[key] = value
    yield row


def resolve_formulas(formulas):
    labels = {}
    for index, item in enumerate(formulas, 1):
        for row in declarations(item["tex"], index):
            if "label" in row:
                key = row["label"]
                if key in labels:
                    raise ValueError(f"formula {index}: duplicate label {key}")
                labels[key] = row.get("tag")

    def literal(match):
        command, key = match.groups()
        tag = labels.get(key)
        if not tag or not re.fullmatch(r"[\w.:+-]+", tag):
            raise ValueError(f"unresolved reference {key}: expected explicit literal tag")
        return f"({tag})" if command == "eqref" else tag

    def math_text(match):
        command, value = match.groups()
        if command in ("eqref", "ref"):
            text = literal(match).replace("_", r"\_")
            return r"{\text{" + text + "}}"
        if command in ("tag", "tag*") and re.fullmatch(r"[\w.:+-]+", value):
            return match[0].replace("_", r"\_")
        return match[0]

    return [dict(item, tex=TOKEN.sub(math_text, item["tex"])) for item in formulas], literal


def resolve_blocks(blocks):
    from report_algorithm import expand
    expand(blocks)
    nodes = list(math_nodes(blocks))
    resolved, replace = resolve_formulas([item for node in nodes if (item := formula(node))])
    items = iter(resolved)
    for node in nodes:
        if formula(node):
            tex = next(items)["tex"]
            if node["t"] == "RawBlock":
                node.update(t="Para", c=[{"t": "Math", "c": [{"t": "DisplayMath"}, tex]}])
            else:
                node["c"][1] = tex
        elif node["t"] == "RawInline" and (match := REFERENCE.fullmatch(node["c"][1])):
            node.update(t="Str", c=replace(match))
    return resolved
