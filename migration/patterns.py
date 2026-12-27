"""All patterns of the Python app with texts, and what Python's `re` finds in them.

    PYTHON -X utf8 -B migration/patterns.py ROOT OUT PART OF [TEST ...]

Imports every module, runs these tests, notes every pattern that is compiled on the way and every text that the tests hold.
Then each pattern is tried on the texts it fits, on some that it does not, and on changed ones. PART OF: only a share of the patterns."""

import ast
import contextlib
import importlib
import io
import json
import os
import random
import re
import sys
import tempfile
import unittest
from pathlib import Path

EMPTY = tempfile.mkdtemp(prefix="port-patterns-")
os.environ.update(LOCALAPPDATA=EMPTY, APPDATA=EMPTY, QT_QPA_PLATFORM="offscreen")
found, real = {}, re._compile


def compiled(pattern, flags):
    made = real(pattern, flags)
    if isinstance(pattern, str):
        found.setdefault((pattern, made.flags & (re.I | re.M | re.S | re.X)), made)
    elif isinstance(pattern, re.Pattern) and isinstance(pattern.pattern, str):
        found.setdefault((pattern.pattern, pattern.flags & (re.I | re.M | re.S | re.X)), pattern)
    return made


def texts(root):
    out = set()
    files = [*root.glob("tests/benchmark/*.py"), *root.glob("ffd*/*.py")]
    for file in files:
        for node in ast.walk(ast.parse(file.read_text("utf-8"))):
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and 0 < len(node.value) < 400:
                out.add(node.value)
    for line in (root / "HANDS-FREE.md").read_text("utf-8").splitlines():
        out.update(part.strip(' "“”|*') for part in re.split(r"[|·]|\"", line) if 1 < len(part) < 300)
    return sorted(out)


SIGNS = [" ", "\n", ".", ",", "'", "’", "“", "-", "_", "0", "7", "a", "I", "İ", "ı", "ſ", "K", "é", "ß", "ப", "ண்", "ு", "हि", "ा", "\u200d", "\xa0", "\u2028", "\x1c", "²", "٣", "…", "#", ":", "%"]


def changed(text, dice):
    at = dice.randrange(len(text) + 1)
    way = dice.randrange(7)
    if way == 0:
        return text[:at] + dice.choice(SIGNS) + text[at:]
    if way == 1:
        return text[:at] + text[at + 1 :]
    if way == 2:
        return text.upper()
    if way == 3:
        return text + dice.choice(["\n", " ", "\n\n", ".", "!"])
    if way == 4:
        return dice.choice([" ", "\n", "x", "ப"]) + text
    if way == 5:
        return text[:at]
    return text.swapcase()


def spans(m):
    return m and [list(m.span(n)) for n in range(m.re.groups + 1)]


def main(root, out, part, of, *tests):
    root, out, part, of = Path(root).resolve(), Path(out).resolve(), int(part), int(of)
    os.chdir(root)
    sys.path[:0] = [str(root), str(root / "tests/benchmark")]
    re._compile = compiled
    noise = io.StringIO()
    with contextlib.redirect_stdout(noise), contextlib.redirect_stderr(noise):
        for folder in ("ffdrive", "ffdesk"):
            for file in sorted((root / folder).glob("*.py")):
                with contextlib.suppress(Exception, SystemExit):
                    importlib.import_module(f"{folder}.{file.stem}")
        for name in tests:
            with contextlib.suppress(Exception):
                unittest.TextTestRunner(stream=noise, verbosity=0).run(unittest.defaultTestLoader.loadTestsFromName(f"test_{name}"))
    re._compile = real
    own = {source for source, _ in found}
    # The patterns of Python's own library are not ours.
    mine = []
    code = "\n".join(f.read_text("utf-8") for f in root.glob("ffd*/*.py"))
    library = {p.pattern for name, module in list(sys.modules.items()) if not name.startswith(("ffd", "test_", "__main__")) for p in vars(module).values() if isinstance(p, re.Pattern)}
    for (source, flags), made in sorted(found.items()):
        if source not in library:
            mine.append((source, flags, made))
    all_texts, dice = texts(root), random.Random(7)
    with out.open("w", encoding="utf-8", newline="\n") as file:
        count = 0
        for source, flags, made in mine[part::of]:
            some = dice.sample(all_texts, min(len(all_texts), 1500))
            fits = [t for t in some if made.search(t)][:14]
            other = dice.sample(all_texts, 6)
            tries = [*fits, *other, "", "\n", *(changed(dice.choice(fits or other), dice) for _ in range(12))]
            cases = []
            for text in dict.fromkeys(tries):
                cases.append([text, spans(made.search(text)), spans(made.match(text)), spans(made.fullmatch(text)), [spans(m) for m in made.finditer(text)][:30], made.sub("<>", text), made.split(text)])
            count += len(cases)
            file.write(json.dumps([source, flags, cases], ensure_ascii=False) + "\n")
    print(len(own), "patterns seen,", len(mine), "of the app, here", len(mine[part::of]), "with", count, "texts")
    sys.stdout.flush()
    os._exit(0)


main(*sys.argv[1:])
