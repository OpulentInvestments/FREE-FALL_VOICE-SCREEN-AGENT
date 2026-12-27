"""A first draft of the constants of a Python module as Rust, so that nobody has to retype a pattern or a word.

    python -X utf8 -B migration/draft.py ROOT/ffdrive/tongues.py [NAME ...]

Prints every assignment on the top level (or only these names). What it cannot turn into Rust it leaves as a comment.
Functions are written by hand."""

import ast
import importlib
import re
import sys
from pathlib import Path


class Cannot(Exception):
    pass


def literal(text):
    if re.search(r"(?:[\u0600-\u06ff\u0900-\u0dff\u1c50-\uffff]-[\u0600-\u06ff\u0900-\u0dff\u1c50-\uffff]){2}", text):
        return 'r"' + "".join(c if ord(c) < 128 else f"\\u{ord(c):04x}" for c in text) + '"'
    if "\\" in text or '"' in text:
        if "\r" in text or any(ord(c) < 32 and c not in "\n\t" for c in text):
            return plain(text)
        marks = "#" * next(n for n in range(5) if '"' + "#" * n not in text)
        return f'r{marks}"{text}"{marks}'
    return plain(text)


def plain(text):
    out = ""
    for c in text:
        n = ord(c)
        if c in '\\"':
            out += "\\" + c
        elif c == "\n":
            out += "\\n"
        elif c == "\t":
            out += "\\t"
        elif n < 32 or n == 127 or 0x200B <= n <= 0x200F or 0x2028 <= n <= 0x202E or n == 0xA0 or n == 0xFEFF:
            out += f"\\u{{{n:x}}}"
        else:
            out += c
    return f'"{out}"'


class Swap(ast.NodeTransformer):
    """Puts what a comprehension goes through in the place of its names."""

    def __init__(self, names):
        self.bound = names

    def visit_Name(self, node):
        return self.bound.get(node.id, node)


def rendered(value):
    """A value of the running module, when its source cannot be turned into Rust. (Rust, type, const)"""
    if isinstance(value, bool):
        return str(value).lower(), "bool", True
    if isinstance(value, int):
        return str(value), "i64", True
    if isinstance(value, float):
        return repr(value), "f64", True
    if isinstance(value, str):
        return literal(value), "&str", True
    if isinstance(value, re.Pattern):
        flags = "".join(c for bit, c in ((re.I, "i"), (re.M, "m"), (re.S, "s"), (re.X, "x")) if value.flags & bit)
        return f'Re::new({literal(value.pattern)}, "{flags}")', "Re", False
    if isinstance(value, (set, frozenset)):
        value = sorted(value)
    if isinstance(value, dict):
        pairs = [(rendered(k), rendered(v)) for k, v in value.items()]
        kinds = {(k[1], v[1]) for k, v in pairs}
        if len(kinds) != 1:
            raise Cannot("mixed dict")
        body, (k, v), const = ", ".join(f"({a[0]}, {b[0]})" for a, b in pairs), kinds.pop(), all(a[2] and b[2] for a, b in pairs)
        return (f"&[{body}]", f"&[({k}, {v})]", True) if const else (f"vec![{body}]", f"Vec<({k}, {v})>", False)
    if isinstance(value, (list, tuple)):
        items = [rendered(v) for v in value]
        kinds = {k for _, k, _ in items}
        const = all(c for *_, c in items)
        if len(kinds) == 1 and not (isinstance(value, tuple) and len(value) < 4 and not const):
            body = ", ".join(v for v, *_ in items)
            return (f"&[{body}]", f"&[{kinds.pop()}]", True) if const else (f"vec![{body}]", f"Vec<{kinds.pop()}>", False)
        if isinstance(value, tuple):
            return f"({', '.join(v for v, *_ in items)})", f"({', '.join(k for _, k, _ in items)})", const
    raise Cannot(type(value).__name__)


class Draft:
    def __init__(self, tree, module):
        self.names, self.kinds, self.module = {}, {}, module
        every = {t.id for n in tree.body if isinstance(n, ast.Assign) for t in n.targets if isinstance(t, ast.Name)}
        for name in every:
            bare = name.lstrip("_")
            self.names[name] = bare if bare == name or bare not in every else bare + "_"

    def name(self, name):
        return self.names.get(name, name)

    def text(self, node):
        """An expression that is a text. (Rust, whether it is a constant)"""
        if isinstance(node, ast.Constant) and isinstance(node.value, str):
            return literal(node.value), True
        if isinstance(node, ast.Name):
            return (self.name(node.id), True) if self.kinds.get(node.id) == "text" else (f"&{self.name(node.id)}", False)
        if isinstance(node, ast.JoinedStr):
            out = self.joined(node.values)
            return out, not out.startswith("format!")
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            out = self.joined(self.parts(node))
            return out, not out.startswith("format!")
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and len(node.args) == 1 and isinstance(node.args[0], ast.Starred):
            return f"{node.func.id.lstrip('_').lower()}![{', '.join(self.text(a)[0] for a in node.args[0].value.elts)}]", False
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
            return f"{node.func.id.lstrip('_').lower()}({', '.join(self.text(a)[0] for a in node.args)})", False
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.attr == "join" and isinstance(node.func.value, ast.Constant):
            what, kind, _ = self.value(node.args[0])
            what = f"keys({what})" if kind.startswith("&[(") else what
            return f"{what}.join({literal(node.func.value.value)})", False
        if isinstance(node, ast.Attribute) and node.attr == "pattern":
            return f"{self.name(node.value.id)}.pattern()", False
        raise Cannot(ast.unparse(node)[:80])

    def parts(self, node):
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
            return self.parts(node.left) + self.parts(node.right)
        if isinstance(node, ast.JoinedStr):
            return node.values
        return [node]

    def joined(self, values):
        out, named, loose = "", {}, []
        for v in values:
            if isinstance(v, ast.FormattedValue):
                v = v.value
            if isinstance(v, ast.Constant) and isinstance(v.value, str):
                out += v.value.replace("{", "{{").replace("}", "}}")
            elif isinstance(v, ast.Name) and self.kinds.get(v.id) == "text":
                out += "{" + self.name(v.id) + "}"
            elif isinstance(v, ast.Name):
                out += "{" + self.name(v.id) + "}"
                named[self.name(v.id)] = f"*{self.name(v.id)}"
            elif isinstance(v, ast.Attribute) and v.attr == "pattern":
                out += "{" + self.name(v.value.id) + "}"
                named[self.name(v.value.id)] = f"{self.name(v.value.id)}.pattern()"
            else:
                out += "{}"
                loose.append(self.text(v)[0])
        if not named and not loose and not re.search(r"(?<!\{)\{[A-Z_]+\}", out):
            return literal(out.replace("{{", "{").replace("}}", "}"))
        return f"format!({literal(out)}{''.join(', ' + x for x in loose)}{''.join(f', {k} = {v}' for k, v in named.items())})"

    def flags(self, nodes):
        out = ""
        for n in nodes:
            for bit in re.findall(r"re\.([A-Z]+)", ast.unparse(n)):
                out += {"I": "i", "M": "m", "S": "s", "X": "x", "IGNORECASE": "i", "MULTILINE": "m", "DOTALL": "s", "VERBOSE": "x"}[bit]
        return out

    def value(self, node):
        """(Rust, type, whether it can be a const)"""
        if isinstance(node, ast.Constant):
            v = node.value
            if isinstance(v, bool):
                return str(v).lower(), "bool", True
            if isinstance(v, int):
                return f"{v:#x}" if v > 9999 and v % 16 == 0 else str(v), "i64", True
            if isinstance(v, float):
                return repr(v), "f64", True
            if v is None:
                return "None", "Option<&str>", True
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub):
            v = self.value(node.operand)
            return "-" + v[0], v[1], v[2]
        if isinstance(node, ast.Call) and ast.unparse(node.func) == "re.compile":
            pattern, const = self.text(node.args[0])
            pattern = pattern if const or pattern.startswith("&") or not pattern.startswith("format!") else "&" + pattern
            if not const and not pattern.startswith("&"):
                pattern = "&" + pattern
            return f'Re::new({pattern}, "{self.flags([*node.args[1:], *(k.value for k in node.keywords)])}")', "Re", False
        if isinstance(node, ast.ListComp) and len(node.generators) == 1 and isinstance(node.generators[0].iter, (ast.Tuple, ast.List)):
            loop, made = node.generators[0], []
            import copy

            for one in loop.iter.elts:
                names = [t.id for t in loop.target.elts] if isinstance(loop.target, ast.Tuple) else [loop.target.id]
                made.append(Swap(dict(zip(names, one.elts if isinstance(loop.target, ast.Tuple) else [one]))).visit(copy.deepcopy(node.elt)))
            return self.value(ast.List(made))
        if isinstance(node, ast.Tuple) and node.elts and isinstance(node.elts[0], ast.Call) and isinstance(node.elts[0].func, ast.Name):
            text = self.text(node.elts[0])[0]
            rest = [self.value(e) for e in node.elts[1:]]
            return f"({text}, {', '.join(v for v, *_ in rest)})", f"(Re, {', '.join(k for _, k, _ in rest)})", False
        if isinstance(node, (ast.List, ast.Tuple, ast.Set)):
            items = [self.value(e) for e in node.elts]
            kinds = {k for _, k, _ in items}
            if isinstance(node, ast.Tuple) and len(kinds) > 1:
                return f"({', '.join(v for v, *_ in items)})", f"({', '.join(k for _, k, _ in items)})", all(c for *_, c in items)
            kind = kinds.pop() if len(kinds) == 1 else "&str" if not kinds else None
            if kind is None:
                raise Cannot("mixed: " + ", ".join(sorted({k for _, k, _ in items}))[:80])
            if all(c for *_, c in items):
                return f"&[{', '.join(v for v, *_ in items)}]", f"&[{kind}]", True
            return f"vec![{', '.join(v for v, *_ in items)}]", f"Vec<{kind}>", False
        if isinstance(node, ast.Call) and ast.unparse(node.func) == "dict" and node.keywords and not node.args:
            return self.value(ast.Dict([ast.Constant(k.arg) for k in node.keywords], [k.value for k in node.keywords]))
        if isinstance(node, ast.Dict):
            pairs = [(self.value(k), self.value(v)) for k, v in zip(node.keys, node.values)]
            kinds = {(k[1], v[1]) for k, v in pairs}
            if len(kinds) != 1:
                raise Cannot("mixed dict")
            (k, v) = kinds.pop()
            const = all(a[2] and b[2] for a, b in pairs)
            body = ", ".join(f"({a[0]}, {b[0]})" for a, b in pairs)
            return (f"&[{body}]", f"&[({k}, {v})]", True) if const else (f"vec![{body}]", f"Vec<({k}, {v})>", False)
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.attr == "split" and isinstance(node.func.value, ast.Constant) and not node.args:
            return f"&[{', '.join(literal(w) for w in node.func.value.value.split())}]", "&[&str]", True
        if isinstance(node, ast.Name) and self.kinds.get(node.id) not in (None, "text", "String"):
            return self.name(node.id), self.kinds[node.id], self.kinds[node.id].startswith("&")
        text, const = self.text(node)
        return (text, "&str", True) if const else (text, "String", False)

    def item(self, node):
        target = node.targets[0]
        if not isinstance(target, ast.Name):
            raise Cannot("several names")
        value, kind, const = self.value(node.value)
        name = self.name(target.id)
        if const:
            self.kinds[target.id] = "text" if kind == "&str" else kind
            return f"pub const {name}: {kind} = {value};"
        self.kinds[target.id] = kind
        return f"pub static {name}: LazyLock<{kind}> = LazyLock::new(|| {value});"

    def live(self, node, why):
        out = []
        for target in node.targets[0].elts if isinstance(node.targets[0], ast.Tuple) else node.targets:
            if not isinstance(target, ast.Name) or not hasattr(self.module, target.id):
                raise Cannot(why)
            value, kind, const = rendered(getattr(self.module, target.id))
            self.kinds[target.id] = "text" if kind == "&str" else kind
            name = self.name(target.id)
            out.append(f"pub const {name}: {kind} = {value};" if const else f"pub static {name}: LazyLock<{kind}> = LazyLock::new(|| {value});")
        return "\n".join(out)


def main(file, *only):
    source = Path(file).read_text("utf-8")
    tree, lines = ast.parse(source), source.splitlines()
    for n, node in enumerate(tree.body):
        if isinstance(node, ast.AnnAssign) and node.value is not None:
            tree.body[n] = ast.copy_location(ast.Assign([node.target], node.value), node)
    path = Path(file).resolve()
    sys.path.insert(0, str(path.parents[1]))
    module = importlib.import_module(f"{path.parent.name}.{path.stem}")
    draft = Draft(tree, module)
    for node in tree.body:
        if not isinstance(node, ast.Assign):
            continue
        names = [ast.unparse(t) for t in node.targets]
        comment = []
        n = node.lineno - 2
        while n >= 0 and lines[n].startswith("#") and not lines[n].startswith("# ----"):
            comment.insert(0, "///" + lines[n][1:])
            n -= 1
        tail = re.search(r"\s{2}# (.+)$", lines[node.end_lineno - 1])
        if tail:
            comment.append("/// " + tail[1])
        try:
            text = draft.item(node)
        except (Cannot, KeyError, AttributeError, IndexError) as why:
            try:
                text = draft.live(node, why)
            except Cannot as why:
                text = f"// PYTHON ({why}): " + ast.unparse(node).replace("\n", "\n// ")
        if not only or set(only) & set(names):
            print("\n".join([*comment, text]))


main(*sys.argv[1:])
