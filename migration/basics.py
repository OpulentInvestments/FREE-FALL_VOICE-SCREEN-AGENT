"""What Python's own text functions give, for crates/py. python -X utf8 -B migration/basics.py ROOT OUT MANY

Run it with the interpreter that the Python app ships: another version knows other letters."""

import difflib
import json
import random
import sys
import unicodedata
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
dice = random.Random(11)


def texts(root):
    import ast
    import re

    out = set()
    for file in [*root.glob("tests/benchmark/*.py"), *root.glob("ffdrive/*.py")]:
        for node in ast.walk(ast.parse(file.read_text("utf-8"))):
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and 0 < len(node.value) < 160:
                out.add(node.value)
    for line in (root / "HANDS-FREE.md").read_text("utf-8").splitlines():
        out.update(part for part in re.split(r"[|·]", line) if 1 < len(part) < 160)
    return sorted(out)


def main(root, out, many):
    many = int(many)
    some = dice.sample(texts(Path(root)), many)
    odd = ["", " ", "\x1c a \x85", "ΑΣ ΟΔΥΣΣΕΎΣ Σ", "ǅungla ǆ", "ŉ ß ẞ ﬁ İstanbul ı", "a\r\nb\rc\x0bd\u2028e\x1cf\n", "'x' \"y\"", "'x'", "\u200b\x07\xad\U000e0001", "٣٤ ² ① ½", "-5", "+12", "பாட்டு கேள்", "हिंदी में", "don't STOP they're", "A.B.C-d_e 3rd"]
    letters = [chr(n) for n in range(0x30000) if chr(n).isalpha() and (chr(n).lower() != chr(n) or chr(n).upper() != chr(n) or chr(n).casefold() != chr(n))]
    odd += ["".join(letters[n : n + 60]) for n in range(0, len(letters), 60)]
    strings = []
    for t in [*odd, *some]:
        a, b = sorted(dice.randrange(-9, 14) for _ in range(2))
        part = t[len(t) // 2 : len(t) // 2 + dice.randrange(1, 3)] or " "
        strings.append(
            dict(
                t=t, casefold=t.casefold(), lower=t.lower(), upper=t.upper(), title=t.title(), capitalize=t.capitalize(), strip=t.strip(), split=t.split(), split2=t.split(None, 2), splitlines=t.splitlines(),
                part=part, partition=t.partition(part), rpartition=t.rpartition(part), count=t.count(part), find=t.find(part), rfind=t.rfind(part), a=a, b=b, cut=t[a:b], head=t[:a], tail=t[b:], repr=repr(t), zfill=t.zfill(7),
                kinds=[t.isspace(), t.isalpha(), t.isalnum(), t.isdecimal(), t.isdigit(), t.isprintable(), t.isupper(), t.islower()],
                nfkd=unicodedata.normalize("NFKD", t), nfc=unicodedata.normalize("NFC", t), stripped=t.strip("a.' \"-"),
            )
        )  # fmt: skip
    pairs = []
    for _ in range(many):
        a = dice.choice(some)
        b = "".join(c for c in a if dice.random() > 0.15) + dice.choice(["", " x", "s"]) if dice.random() < 0.6 else dice.choice(some)
        if dice.random() < 0.05:
            a, b = a * 3, b * 4
        m, exact = difflib.SequenceMatcher(None, a, b), difflib.SequenceMatcher(None, a, b, autojunk=False)
        pairs.append(dict(a=a, b=b, ratio=m.ratio(), quick=m.quick_ratio(), exact=exact.ratio(), blocks=[list(x) for x in m.get_matching_blocks()], codes=[list(x) for x in m.get_opcodes()]))
    numbers = []
    values = [0.0, -0.0, 0.5, 1.5, 2.5, 0.125, 0.375, 2.675, 1e16, 1e15, 123456789012345680.0, 1e-4, 1e-5, 1.0, 100.0, 1e22, 5e-324, 0.1 + 0.2, 1 / 3, 12.0, 99.95, 0.05, 0.25, 0.35, 1234567.0, 1e6, 999999.5]
    values += [dice.uniform(-1000, 1000) for _ in range(many)] + [dice.randrange(-4000, 4000) / 8 for _ in range(many)] + [round(dice.uniform(0, 50), dice.randrange(4)) for _ in range(many)]
    for x in values:
        numbers.append([x, repr(x), f"{x:g}", f"{x:.3g}", f"{x:.0f}", f"{x:.1f}", f"{x:.2f}", round(x), round(x, 1), round(x, 2), f"{int(x):,}"])
    values = [None, True, 3, -1.5, 1e20, 0.1, "a\"b\\c\n\t\x08\x0c\x01\x7f é ப 😀", [], {}, [1, [2, []], {"k": "ü", "a": [None]}], {"b": 1, "a": {"z": 1.0, "y": "“”"}}]
    values += [dict(text=t, n=n, deep=[t, {"x": t}]) for n, t in enumerate(some[: many // 4])]
    dumped = [dict(v=v, plain=json.dumps(v), letters=json.dumps(v, ensure_ascii=False), tight=json.dumps(v, separators=(",", ":")), indent=json.dumps(v, indent=1, ensure_ascii=False), sorted=json.dumps(v, sort_keys=True)) for v in values]
    Path(out).write_text(json.dumps(dict(strings=strings, pairs=pairs, numbers=numbers, dumped=dumped), ensure_ascii=False), "utf-8", newline="\n")
    print(len(strings), len(pairs), len(numbers), len(dumped), Path(out).stat().st_size // 1024, "KB")


main(*sys.argv[1:])
