"""What becomes of the drawings of the AI: where each one is, how large, in which colour, how its lines are broken, and what the AI is told about it.

    python migration/inks.py ROOT OUT [SEED:MANY]

ROOT is a copy of the live app. The orders are those that the recorded pieces have sent to the desk, and some made at random. The screens are
invented, with 100, 125 and 150 %, alone and beside each other. Nothing is shown: only the numbers are compared. See crates/float/tests/inks.rs.
"""

import json
import os
import random
import sys
from pathlib import Path
from types import SimpleNamespace as NS

os.environ["QT_QPA_PLATFORM"] = "windows"  # letters as wide as in the app
ROOT, OUT = sys.argv[1], sys.argv[2]
SEED, MANY = map(int, (sys.argv[3] if len(sys.argv) > 3 else "1:60").split(":"))
sys.path.insert(0, ROOT)

from PySide6.QtCore import QObject, QPoint, QPointF, QRect, QRectF  # noqa: E402
from PySide6.QtGui import QGuiApplication  # noqa: E402

app = QGuiApplication([])
from ffdesk import overlay, theme  # noqa: E402

theme.family = lambda: ""  # without the bought typeface, as in the fixtures of this repository

# Left, top, right, bottom in pixels, and how much larger everything is
ALONE = {"100": [[[0, 0, 1920, 1080], 1.0]], "125": [[[0, 0, 2400, 1350], 1.25]], "150": [[[0, 0, 2880, 1620], 1.5]]}
BESIDE = {"100 and 150": [[[0, 0, 1920, 1080], 1.0], [[1920, 0, 4800, 1620], 1.5]], "150 and 125": [[[0, 0, 2880, 1620], 1.5], [[-2400, 200, 0, 1550], 1.25]]}
SCREENS = ALONE | BESIDE
# What the pill covers there at rest, without these pixels. The test looks whether that is so
COVER = [875.0, 3.0, 168.0, 84.0]
CLOCK = [100.0]
STEP = 0.016


class Screen:
    def __init__(self, whole, k):
        l, t, r, b = whole
        self.area, self.k = QRect(l, t, round((r - l) / k), round((b - t) / k)), k

    def geometry(self):
        return self.area

    def devicePixelRatio(self):
        return self.k


class Screens:
    all = []

    screens = staticmethod(lambda: Screens.all)
    primaryScreen = staticmethod(lambda: Screens.all[0])
    screenAt = staticmethod(lambda at: next((one for one in Screens.all if one.area.contains(at)), None))


class Desk(QObject):
    preview = True  # no windows
    task = confirmation = None

    def __init__(self, cover, drawing):
        super().__init__()
        self.s, self.theme = dict(buddy=True, drawing=drawing), NS(reduce=False)
        x, y, w, h = cover
        self.pill = NS(cover=lambda: QRectF(x, y, w, h), isVisible=lambda: True, centre=lambda: QPointF(x + w / 2, y + h / 2))
        self.handsfree = NS(panel=NS(lend=lambda only_look=False: None, clear=lambda: None, taken=lambda name: None, present=lambda *a: None))

    def send(self, message):
        pass


overlay.QApplication = Screens
overlay.QCursor = NS(pos=lambda: QPoint(300, 400))
overlay._user = NS(GetAsyncKeyState=lambda key: 0, SetCursorPos=lambda *at: None)
overlay.cursors = NS(dress=lambda *a: False, undress=lambda **k: None)
overlay.time = NS(monotonic=lambda: CLOCK[0])


def thing(one):
    """Everything about it that is seen."""
    if one is None:
        return None
    near = lambda *all_: [round(value, 2) for value in all_]
    four = lambda r: near(r.x(), r.y(), r.width(), r.height())
    words = one.kind == "text"
    first, rest, path, tip = one.first(), overlay.Overlay.rest(one), None if words else one.path(), None
    if one.kind == "arrow":
        tip = overlay.glass.head(one.points[-1], path.pointAtPercent(max(0.0, 1 - 14 / max(15.0, path.length()))), one.width * 3.6 + 5).boundingRect()
    return dict(
        kind=one.kind, name=one.name, at=near(one.at.x(), one.at.y()), points=[near(q.x(), q.y()) for q in one.points], lines=one.text, size=round(one.size, 3), ink=one.ink.name(), width=round(one.width, 3),
        filled=one.filled, capsule=one.capsule, radius=round(one.radius, 3), wide=round(one.wide, 3), high=round(one.high, 3), bold=one.bold, italic=one.italic, font=one.font,
        box=four(one.box() if words else path.boundingRect()), tip=tip and four(tip), first=near(first.x(), first.y()), rest=near(rest.x(), rest.y()),
    )  # fmt: skip


def play(screens, steps, drawing=True):
    Screens.all, CLOCK[0] = [Screen(*one) for one in SCREENS[screens]], 100.0
    glass, out = overlay.Overlay(Desk(COVER, drawing)), []
    glass.d.preview = False  # but for the windows it is the real one
    for what, more in steps:
        made = None
        if what == "ink":
            made = glass.thing(more) if more.get("do") != "erase" else None
            glass.ink(more)
        elif what == "draw":
            glass.draw(more)
        elif what == "wipe":
            glass.wipe()
        elif what == "wait":
            for _ in range(round(more / STEP)):
                CLOCK[0] += STEP
                glass.step()
        out.append(dict(made=thing(made), told=glass.told()))
    return dict(screens=screens, cover=COVER, drawing=drawing, steps=steps, out=out)


def recorded():
    """The orders of the tasks that were recorded, each task for itself."""
    seen = set()
    for file in sorted((Path(__file__).parent / "fixtures").glob("plays-*.json")):
        for one in json.loads(file.read_text("utf-8")):
            some = [line[2] for line in one["log"] if line[:2] == ["emit", "ink"]]
            if some and (key := json.dumps(some)) not in seen:
                seen.add(key)
                yield some


WORDS = "Click here|XII|3|Hello, வணக்கம்!|नमस्ते Asha|two\nlines|- one point that is rather long, so that its line has to be broken somewhere in the middle of it\n- and a second one|12. The twelfth point of a long list goes on below its own words and not below its number|https://planner.example/a/very/long/address/without/a/single/space/in/it/that/goes/on/and/on/and/on/for/ever|Naïve €5 “quoted”|  spaces  in   between |😀 smile|".split("|")
WORDS.append(" ".join(["Many words that fill the whole screen, one after the other."] * 40))
WORDS.append("\n".join(f"{n}. line of a list" for n in range(1, 60)))
COLOURS = "red|blue|green|yellow|black|white|orange|purple|grey|gray|pink|#1467d8|#ABC|#12345678|crimson|Dark Green|nothing|transparent| Red |".split("|")


def order(dice, all_):
    left, top = min(one[0][0] for one in all_), min(one[0][1] for one in all_)
    right, bottom = max(one[0][2] for one in all_), max(one[0][3] for one in all_)

    def at():
        near = dice.random()
        x, y = dice.randint(left, right - 1), dice.randint(top, bottom - 1)
        if near < 0.15:
            x, y = dice.choice([left, left + 1, right - 1, right, x]), dice.choice([top, top + 1, bottom - 1, bottom, y])
        elif near < 0.25:  # under the pill
            x, y = (all_[0][0][0] + all_[0][0][2]) // 2 + dice.randint(-80, 80), dice.randint(0, 60)
        return x, y or int(x == 0)  # in the very corner Python breaks off: that place counts as none there

    kind = dice.choice(["text", "text", "text", "line", "arrow", "circle", "box"])
    one = dict(kind=kind, name=dice.choice(["box1", "box1-words", "mark", "Mark", "a", "answer", "mark-2", ""]))
    if kind in ("line", "arrow"):
        one["points"] = [list(at()) for _ in range(dice.choice([2, 2, 2, 3, 5, 12, 1]))]
    else:
        one["x"], one["y"] = at()
    if kind == "text":
        one.update(text=dice.choice(WORDS), size=dice.choice([0, 5, 12, 18, 22, 30, 30, 47, 90, 400]))
    if kind == "circle":
        one["radius"] = dice.choice([4, 20, 55.5, 300])
    if kind == "box":
        one.update(w=dice.randint(1, 900), h=dice.randint(1, 500))
    for name, some in dict(color=COLOURS, width=[0, 1, 2, 4, 9.5], capsule=[True, False], filled=[True, False], bold=[True, False], italic=[True, False], font=["", "Georgia", "Consolas"]).items():
        if dice.random() < 0.4:
            one[name] = dice.choice(some)
    return one


# Whoever draws within a quarter of a second after something was erased gets the erased thing back, and not the new one: in `Overlay.step` the
# name `one` means another thing by the time the pen has arrived. Rust draws the new one. So here everybody waits a moment
GONE = ["wait", 0.32]


def chance(seed):
    dice = random.Random(seed)
    screens = dice.choice(list(SCREENS))
    steps = []
    for _ in range(dice.randint(2, 7)):
        steps.append(["ink", order(dice, SCREENS[screens])])
        roll = dice.random()
        if roll < 0.45:
            steps.append(["wait", 12.0])  # until all of it is there
        elif roll < 0.55:
            steps += [["wait", 12.0], ["ink", dict(do="erase", name=dice.choice(["box1", "mark", "all", "", "a", "MARK", "nobody", "everything"]))], GONE]
        elif roll < 0.6:
            steps += [["wait", 12.0], ["wipe", None], GONE]
        elif roll < 0.68:
            x, y = dice.randint(0, 1500), dice.randint(0, 900)
            steps.append(["draw", dict(shape=dice.choice(["box", "arrow", "number"]), x=x, y=y, w=dice.randint(5, 200), h=dice.randint(5, 100), reverse_x=dice.random() < 0.5, number=dice.randint(1, 20))])
    return play(screens, steps, drawing=dice.random() > 0.03)


out = []
for n, some in enumerate(recorded()):
    for screens in ALONE:
        steps = []
        for one in some:
            steps += [["ink", one], *([["wait", 12.0]] if n % 2 else [])]
        out.append(play(screens, [*steps, ["wait", 12.0]]))
tasks = len(out)
# For a typeface that nobody has Tahoma stands in. Only short words: Qt puts some of its letters closer together, which adds up to 5 pixels in a long line
out.append(play("125", [["ink", dict(kind="text", name="odd", x=700, y=500, text=text, size=30, bold=bold, font="No such typeface")] for text in ("XII", "Click here", "3") for bold in (False, True)]))
out += [chance(1000 * SEED + n) for n in range(MANY)]
Path(OUT).write_text("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in out) + "\n]\n", "utf-8", newline="\n")
print(tasks, "of recorded tasks,", len(out), "in all")
