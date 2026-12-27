"""Lets the live Python app run small programs (program.py), and writes down what each one prints, what is wrong with it and why it ended:

    python -B migration/programs.py ROOT > migration/fixtures/programs.json

ROOT is the folder of the Python app. The programs lie in `migration/programs/`: whole ones, and lines that are tried one by one. Some hundred more are
made by chance, always the same ones. The Rust test gives them the same functions and compares.
"""

import json
import os
import random
import re
import subprocess
import sys
import time
import types
import warnings
from pathlib import Path

sys.path.insert(0, sys.argv[1])
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
warnings.simplefilter("ignore")

from ffdrive import program  # noqa: E402
from ffdrive.program import Halt, Program, Wrong  # noqa: E402

HERE = Path(__file__).resolve().parent / "programs"
PLACE = re.compile(r"\b0x[0-9A-F]{16}\b")  # where something lies in the memory


class Color(tuple):
    __slots__ = ()
    r, g, b = (property(lambda own, n=n: own[n]) for n in range(3))
    name = property(lambda own: "red" if own[0] > own[1] else "green")

    def __eq__(self, other):
        if isinstance(other, str):
            return other == self.name
        return (
            isinstance(other, (tuple, list)) and len(other) == 3 and max(abs(a - b) for a, b in zip(self, other)) <= 24
        )

    def __ne__(self, other):
        return not self == other

    __hash__ = tuple.__hash__

    def __repr__(self):
        return f"{self.name} #{self[0]:02x}{self[1]:02x}{self[2]:02x}"

    __str__ = __repr__


class Spot:
    __slots__ = ("x", "y", "w", "h")

    def __init__(self, x, y, w, h):
        self.x, self.y, self.w, self.h = x, y, w, h

    size = property(lambda own: own.w * own.h)
    box = property(lambda own: (own.x, own.y, own.x + own.w, own.y + own.h))
    color = property(lambda own: Color((own.x, own.y, own.w)))

    @property
    def text(self):
        raise RuntimeError("nothing can be read here")

    def __iter__(self):
        return iter((self.x, self.y))

    def __getitem__(self, n):
        return (self.x, self.y)[n]

    def __len__(self):
        return 2

    def __eq__(self, other):
        return isinstance(other, Spot) and abs(self.x - other.x) <= 6

    def __hash__(self):
        return 0

    def __repr__(self):
        return f"({self.x},{self.y} {self.w}x{self.h})"


class Reflex:
    """The senses and hands, as simple as they can be."""

    def __init__(self):
        self.said, self.now = [], 0.0

    def print(self, *words, sep=" ", end="\n"):
        self.said.append(str(sep).join(str(one) for one in words))

    def stop(self, *why):
        raise Halt(" ".join(str(one) for one in why) or "stop")

    def spot(self, x, y=2, w=3, h=4):
        return Spot(*(max(-10000, min(10000, int(one))) for one in (x, y, w, h)))

    def color(self, *where):
        return Color(int(one) & 255 for one in where)

    def wait(self, seconds=0.05):
        self.now += float(seconds)

    def until(self, test, seconds=10):
        end = self.now + float(seconds)
        while True:
            if came := test():
                return came
            self.now += 0.25
            if self.now > end:
                return None

    def click(self, *where, hold=0.0, button="left", times=1):
        if len(where) != 2:
            raise ValueError("two numbers are needed")
        self.said.append(f"click {float(where[0])!r} {float(where[1])!r} {button} {int(times)}")


class Clock:
    """A function of the module `time`, with a time of its own."""

    def __init__(self, name, now):
        self.name, self.now = name, now

    def __call__(self, *all):
        if all:
            raise TypeError(f"time.{self.name}() takes no arguments ({len(all)} given)")
        return self.now()

    def __repr__(self):
        return f"<built-in function {self.name}>"


Reflex.__module__ = "ffdrive.reflex"
for _one in vars(Reflex).values():
    if isinstance(_one, types.FunctionType):
        _one.__module__ = "ffdrive.reflex"
NAMES = "print stop spot color wait until click".split()


def run(code, seconds=3.0):
    """(what it said, what is wrong, why it is over)"""
    reflex, last = Reflex(), time.monotonic() + seconds

    def alive():
        if time.monotonic() > last:
            raise Halt("its time is up")

    given = {name: getattr(reflex, name) for name in NAMES}
    ticks = [Clock(name, lambda: reflex.now) for name in ("perf_counter", "monotonic", "perf_counter")]
    clock = types.SimpleNamespace(time=ticks[0], monotonic=ticks[1], perf_counter=ticks[2], sleep=reflex.wait)
    wrong = over = ""
    try:
        Program(code, {**given, "time": clock}).run(alive)
    except Wrong as problem:
        wrong = str(problem)
    except Halt as why:
        over = str(why)
    except RecursionError:
        wrong = "(too deep for Python)"
    return reflex.said, wrong, over


# ---- lines that are tried one by one

TRY = """def t(f):
    try:
        print(repr(f()))
    except Exception as e:
        print(repr(e))
"""


def tried(lines):
    """Programs that try so many lines each."""
    out, now = [], []
    for line in lines:
        now.append(f"t(lambda: ({line}))")
        if sum(map(len, now)) > 9000:
            out.append(TRY + "\n".join(now))
            now = []
    return out + [TRY + "\n".join(now)] * bool(now)


# ---- programs by chance

VALUES = """0 1 -1 2 7 -3 10 255 True False None 0.0 -0.0 0.5 2.5 -1.5 3.0 1e16 1e-7 1e300 float('inf') float('nan') 2**70 -2**65 '' 'a' 'abc' 'Ab␣c' 'ß' 'தமிழ்' '12' '␣7␣' '1.5'
() (1,) (1,2) (1,2,3) ('a',1) [] [1] [1,2,3] [3,1,2] ['b','a'] [[1],[2]] {} {1:2} {'a':1,'b':2} {(1,2):3} set() {1,2} {2,3} {1.0,'a'} frozenset({1}) range(3) range(5,0,-2)
2j spot(1) spot(3,4) color(9,8,7) len int str ValueError ValueError('x') collections.deque([1,2]) collections.Counter('aab') collections.Counter({1:-1,2:3}) collections.defaultdict(int)
collections.OrderedDict(a=1) {1:2}.keys() {1:2}.items() {1:2}.values() slice(1) slice(None,None,-1) slice(0,2) re.search('b','abc') iter([1]) enumerate('ab') zip([1],[2]) math (lambda␣x:x) ...""".split()
VALUES = [one.replace("␣", " ") for one in VALUES]
BINARY = "+ - * / // % ** @ & | ^ << >> == != < <= > >= in is and or".split() + ["not in", "is not"]
PLAIN = """abs(X) all(X) any(X) bool(X) dict(X) divmod(X,Y) list(enumerate(X)) list(filter(None,X)) float(X) frozenset(X) int(X) int(X,Y) isinstance(X,Y) list(iter(X)) len(X) list(X) list(map(str,X)) max(X) max(X,Y) min(X)
min(X,Y) next(X) next(X,Y) list(reversed(X)) round(X) round(X,Y) set(X) slice(X) sorted(X) sorted(X,reverse=True) str(X) sum(X) sum(X,Y) tuple(X) list(zip(X,Y)) chr(X) ord(X) repr(X) bin(X) hex(X) list(range(X)) list(range(X,Y))
X[Y] X[Y:] X[:Y] X[::Y] -X +X ~X (not(X)) f'{X}' f'{X!r:>12}' (lambda*a:a)(*X) (lambda**a:a)(**X) [*X] {*X} {**X} [X,Y]==[Y,X] (X,)<(Y,) X.index(Y) X.count(Y) X.pop() X.pop(Y) X.copy() X.real X.get(Y) X.join(Y) X.split(Y) X.find(Y)
X.union(Y) X.intersection(Y) X.difference(Y) X.symmetric_difference(Y) X.issubset(Y) X.isdisjoint(Y) X.append(Y) X.extend(Y) X.insert(Y,X) X.remove(Y) X.update(Y) X.add(Y) X.start X.items() X.most_common(Y) X.rotate(Y) X.sort() X.replace(Y,Y) X.startswith(Y)
math.sqrt(X) math.hypot(X,Y) math.floor(X) math.ceil(X) math.atan2(X,Y) math.log(X) math.log(X,Y) math.gcd(X,Y) math.dist(X,Y) math.comb(X,Y) math.factorial(X) math.isclose(X,Y) math.prod(X) math.copysign(X,Y) math.exp(X) math.degrees(X) math.trunc(X) math.isqrt(X) math.log2(X)
list(itertools.product(X,Y)) list(itertools.permutations(X)) list(itertools.combinations(X,2)) list(itertools.chain(X,Y)) list(itertools.islice(X,Y)) list(itertools.accumulate(X)) list(itertools.pairwise(X)) list(itertools.batched(X,Y)) list(itertools.zip_longest(X,Y))
[(k,list(g))for(k,g)in(itertools.groupby(X))] collections.Counter(X) collections.deque(X,Y) collections.OrderedDict(X) heapq.nlargest(2,X) heapq.nsmallest(Y,X) heapq.heappushpop(X,Y) re.findall(X,Y) re.split(X,Y) re.sub(X,Y,'abcab')
[random.seed(3),random.choice(X)] [random.seed(3),random.sample(X,Y)] [random.seed(3),random.randint(X,Y)] [random.seed(3),random.uniform(X,Y)] '%s'%X '%d'%X '%5.1f'%X X%Y click(X,Y) spot(X) color(X,Y,1)""".split()
SPECS = "d s f .2f .0f e .3e g .3g % .1% 5 <5 >8 ^9 08 08.2f +d +.1f , _ ,.2f 010, x #x X b #b o c n = =8 *^7 .3 5.2 -5 z.1f #.0f #g 020_b r 1.1s E G F 5d5 ,, ,_ .f 0 00 +s ' <6'".split(" ")


def by_chance(rng):
    """Lines with values that nobody would put together."""
    out = []
    for _ in range(3600):
        a, b = rng.choice(VALUES), rng.choice(VALUES)
        kind = rng.random()
        if kind < 0.42:
            out.append(f"({a}) {rng.choice(BINARY)} ({b})")
        elif kind < 0.9:
            out.append(re.sub(r"\b[XY]\b", lambda m: a if m[0] == "X" else b, rng.choice(PLAIN)))
        elif kind < 0.96:
            spec = rng.choice(SPECS)
            out.append(f'f"{{({a}):{spec}}}"' if '"' not in a + spec else a)
        else:
            out.append(f"'%{rng.choice(['', '5', '-5', '05', '+', '.2', '#', ' ', '8.3'])}{rng.choice('dsfxeEgGrcoiXa%y')}' % ({a})")
    return out


INTO = "+= -= *= /= //= %= &= |= ^= @= >>=".split()


def into(rng):
    """`a += b`, also seen from a second name of the same value."""
    out = []
    for _ in range(260):
        a, b, op = rng.choice(VALUES), rng.choice(VALUES), rng.choice(INTO)
        out.append(f"try:\n    a = b = {a}\n    a {op} {b}\n    print(a, b, a is b if isinstance(a, (list, dict, set)) else '')\nexcept Exception as e:\n    print(repr(e))")
    return ["\n".join(out[n : n + 65]) for n in range(0, len(out), 65)]


class Writer:
    """Writes programs as somebody would who has never seen one: every statement, one in the other. They all come to an end."""

    def __init__(self, rng):
        self.rng, self.deep, self.loops, self.functions, self.count = rng, 0, 0, [], 0

    def name(self):
        return self.rng.choice("abcdn")

    def value(self, deep=0):
        pick = self.rng.random()
        if deep > 2 or pick < 0.35:
            return self.rng.choice([self.name(), self.name(), str(self.rng.randint(-3, 9)), "'ab'", "[1, 2]", "2.5", "None", "()"])
        a, b = self.value(deep + 1), self.value(deep + 1)
        name = self.name()
        return self.rng.choice(
            [
                f"({a} {self.rng.choice('+-*%')} {b})",
                f"({a} {self.rng.choice(['<', '==', 'in', 'and', 'or', 'is'])} {b})",
                f"({a} if {b} else {name})",
                f"[{a}, {b}]",
                f"({a}, {b})",
                "{" + f"{a}: {b}" + "}",
                f"[{name} for {name} in {a}]",
                f"[({name}, d) for {name} in {a} if {b}]",
                f"sum({name} for {name} in {a} if {name})",
                f"(lambda {name}, k={a}: {b})({self.name()})",
                f"({name} := {a})" if self.rng.random() < 0.2 else a,
                f"str({a})",
                f"len({a})",
                f"f'{{{name}!r}}<{{{a}}}>'" if "'" not in a else a,
                f"{a}[{b}]",
                f"{self.rng.choice(self.functions)}({a})" if self.functions else a,
                f"-{a}",
                f"(not {a})",
                f"{{{name} for {name} in {a}}}",
                f"next(({name} for {name} in {a}), {b})",
            ]
        )

    def block(self, inside=False):
        self.deep += 1
        lines = [line for _ in range(self.rng.randint(1, 3)) for line in self.stmt(inside)]
        self.deep -= 1
        return ["    " + line for line in lines]

    def stmt(self, inside):
        kinds = ["set"] * 5 + ["print"] * 3 + ["into", "two", "at"]
        if self.deep < 4:
            kinds += ["if"] * 2 + ["for", "while", "try", "finally", "def"]
        if self.loops:
            kinds += ["break", "continue"]
        if inside:
            kinds += ["return"]
        kind, name = self.rng.choice(kinds), self.name()
        self.count += 1
        if kind == "set":
            return [f"{name} = {self.value()}"]
        if kind == "print":
            return [f"print({self.count}, {self.value()})"]
        if kind == "into":
            return [f"{name} {self.rng.choice(['+=', '-=', '*='])} {self.value()}"]
        if kind == "two":
            return [self.rng.choice([f"a, b = {self.value()}", f"a, *b = {self.value()}", f"(c, d), a = b, {self.value()}", f"del {name}"])]
        if kind == "at":
            return [f"{name}[{self.value()}] = {self.value()}"]
        if kind == "if":
            out = [f"if {self.value()}:", *self.block(inside)]
            return out + (["else:", *self.block(inside)] if self.rng.random() < 0.5 else [])
        if kind in ("for", "while"):
            self.loops += 1
            body = self.block(inside)
            self.loops -= 1
            head = f"for {name} in {self.rng.choice(['range(3)', self.value()])}:" if kind == "for" else f"while {name} != {self.count}:"
            tail = [] if kind == "for" else [f"    {name} = {self.count}"]
            return [head, *tail, *body] + (["else:", *self.block(inside)] if self.rng.random() < 0.3 else [])
        if kind == "try":
            return ["try:", *self.block(inside), f"except {self.rng.choice(['Exception', 'TypeError', '(ValueError, IndexError)', 'NameError', 'KeyError'])} as {self.rng.choice('ed')}:"] + (
                self.block(inside) + ["    print(repr(e))"] * (self.rng.random() < 0.7) + (["else:", *self.block(inside)] if self.rng.random() < 0.3 else [])
            )
        if kind == "finally":
            return ["try:", *self.block(inside), "finally:", *self.block(inside)]
        if kind == "def":
            loops, self.loops = self.loops, 0
            body = self.block(True)
            self.loops = loops
            called = f"f{self.count}"
            self.functions.append(called)
            other = self.rng.choice("abcdn")
            say = f"    {'nonlocal' if self.deep and inside else 'global'} {other}" if other != name and self.rng.random() < 0.4 else ""
            given = self.rng.choice([name, f"{name}=1", f"*{name}", f"{name}, k=2"])
            return [f"def {called}({given}):"] + [say] * bool(say) + body
        return ["return " + self.value() if kind == "return" else kind]


def written(rng):
    writer = Writer(rng)
    lines = ["a, b, c, d, n = 1, [2, 3], 'xy', {}, 0"]
    for _ in range(rng.randint(3, 9)):
        # Each for itself, so that all of them get their turn
        lines += ["try:", *("    " + line for line in writer.stmt(False)), "except Exception as x:", "    print(repr(x))"]
    return "\n".join(lines + ["print(a, b, c, d, n)"])


def results(codes, seed):
    """What becomes of these programs in a process of their own, in which texts lie in sets in an order of its own."""
    child = subprocess.run(
        [sys.executable, "-B", __file__, sys.argv[1], "run"],
        input=json.dumps(codes),
        env={**os.environ, "PYTHONHASHSEED": str(seed)},
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=True,
    )
    return json.loads(child.stdout)


def main():
    if sys.argv[2:] == ["run"]:
        out = []
        for code in json.loads(sys.stdin.read()):
            said, wrong, over = run(code)
            out.append([[PLACE.sub("0x", one) for one in said], PLACE.sub("0x", wrong), over])
        return print(json.dumps(out))
    rng = random.Random(int(os.environ.get("XENODE_SEED", 27)))
    lines, whole = [("chance", by_chance(rng))], [("into", into(rng))]
    for path in sorted(HERE.glob("*.txt")):
        text = path.read_text("utf-8")
        if path.stem.startswith("lines-"):
            lines.append((path.stem, [line for line in text.splitlines() if line.strip() and not line.startswith("##")]))
        else:  # whole programs, with a line of ---- between them
            whole.append((path.stem, re.split(r"(?m)^----.*\n", text)))
    whole.append(("written", [code for code in (written(rng) for _ in range(700)) if len(code) < 3000]))
    # Nobody can compare what depends on the order of texts in a set
    codes = [code for _, all in whole for code in all] + [code for _, all in lines for code in tried(all)]
    same = {code: one if one == other else None for code, one, other in zip(codes, results(codes, 1), results(codes, 2))}
    cases, more = [], []

    def add(title, n, code, result):
        said, wrong, over = result
        case = {"title": f"{title} {n + 1}", "code": code, "said": said}
        cases.append({**case, **({"wrong": wrong} if wrong else {}), **({"over": over} if over else {})})

    for title, all in whole:
        for n, code in enumerate(all):
            result = same[code]
            if title == "written" and (not result or len(result[0]) < 4 or result[2] or sum(one["title"].startswith(title) for one in cases) >= 300):
                continue
            if not result:
                print(f"{title} {n + 1} is another one each time", file=sys.stderr)
                continue
            add(title, n, code, result)
    for title, all in lines:
        kept, wrong = [], []
        for code in tried(all):
            if same[code] and not same[code][1]:
                kept += code.splitlines()[TRY.count("\n") :]
                continue
            tries = [TRY + line for line in code.splitlines()[TRY.count("\n") :]]
            for line, one, other in zip(tries, results(tries, 1), results(tries, 2)):
                if one == other and one[1]:  # it cannot even be read, or it breaks off
                    wrong.append((line, one))
                elif one == other:
                    kept.append(line[len(TRY) :])
                elif title != "chance":
                    print(f"another one each time: {line[len(TRY):]}", file=sys.stderr)
        more.append((title, tried([line[len("t(lambda: (") : -2] for line in kept])))
        for n, (code, result) in enumerate(wrong[:40]):
            add(f"{title} alone", n, code, result)
    codes = [code for _, all in more for code in all]
    done = dict(zip(codes, results(codes, 1)))
    for title, all in more:
        for n, code in enumerate(all):
            add(title, n, code, done[code])
    print(json.dumps(cases, ensure_ascii=False, indent=0))


main()
