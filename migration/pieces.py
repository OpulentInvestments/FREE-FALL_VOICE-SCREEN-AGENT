"""Pictures of the pieces that float over everything, made by the Python app: python migration/pieces.py ROOT OUT [plain] [reference]

Like scenes.py, but whole pieces in certain moments: the pill with its words, the field while something is typed, an answer that is being
written, something that is drawn. The clock is set by hand, the desk behind them is invented, and no window is opened.

`reference`: the moments of the pictures in port-reference, one file for each, in the folder OUT, with the letters of the real app.
"""

import json
import os
import sys
from types import SimpleNamespace as NS

os.environ["QT_QPA_PLATFORM"] = "windows"
ROOT, OUT = sys.argv[1], sys.argv[2]
sys.path.insert(0, ROOT)

from PySide6.QtCore import QPoint, QPointF, QRect, QRectF, Qt  # noqa: E402
from PySide6.QtGui import QColor, QImage, QPainter, QRegion  # noqa: E402
from PySide6.QtWidgets import QApplication, QWidget  # noqa: E402

app = QApplication([])
from ffdesk import caption, field, glass, overlay, status, theme  # noqa: E402

if "plain" in sys.argv[3:]:
    theme.family = lambda: ""


class Clock:
    now = 100.0

    @staticmethod
    def monotonic():
        return Clock.now


class Screen:
    """A screen of this size, in steps of Qt."""

    def __init__(self, k, g=None):
        self.g, self.bar = g or QRect(0, 0, round(1920 * k), round(1080 * k)), 0 if g else 48

    def geometry(self):
        return self.g

    def availableGeometry(self):
        return self.g.adjusted(0, 0, 0, -self.bar)


class Screens:
    now = Screen(1.0)
    screenAt = staticmethod(lambda at: Screens.now)
    primaryScreen = staticmethod(lambda: Screens.now)


for module in (status, caption, overlay, glass):
    module.time = Clock
caption.QApplication = overlay.QApplication = Screens
status.Status.screen_ = staticmethod(lambda: Screens.now)
status.protect = caption.protect = overlay.protect = lambda window: None
# Not one window may appear, whatever the code below does
for kind in (caption.Caption, field.Field, status.Status, status.Stop, status.Catch, overlay.Surface):
    kind.show = kind.raise_ = kind.activateWindow = lambda self: None
scenes = []


def scene(piece, name, k=1.0, ratio=1.0, **more):
    scenes.append(dict(piece=piece, name=f"{piece} {name}", k=k, ratio=ratio, **more))


for ratio in (1.0, 1.25, 1.5):
    for look, words in (("listening", "Listening"), ("hearing", "Open my calendar and"), ("working", "Clicking Save"), ("waiting", "Waiting for you"), ("asleep", "Asleep"), ("error", "No internet")):
        if ratio == 1.0 or look in ("working", "hearing"):
            scene("pill", f"{look} {ratio}", ratio=ratio, says=[[words, look, 0.0]], at=0.9)
    for shape in ("rest", "open", "ask"):
        scene("field", f"{shape} {ratio}", ratio=ratio, shape=shape)
    scene("caption", f"short {ratio}", ratio=ratio, text="Saved for Thursday, 21 January at 1:30 AM.", at=2.0)
scene("pill", "large", k=1.3334, says=[["Clicking Save", "working", 0.0]], at=0.9)
scene("pill", "changes at once", says=[["Clicking Save", "working", 0.0]], at=0.05)
scene("pill", "changes later", says=[["Clicking Save", "working", 0.0]], at=0.2)
scene("pill", "over something", says=[["Clicking Save", "working", 0.0]], at=0.9, behind=True)
scene("pill", "long words", says=[["Reading what this very long page says about the weather", "working", 0.0]], at=0.9)
scene("pill", "heard a lot", says=[["please open my calendar and write that I will be", "hearing", 0.0]], at=0.9)
scene("pill", "heard in Tamil", says=[["நாளைக்கு காலையில meeting", "hearing", 0.0]], at=0.9)
scene("pill", "keys", says=[["Working", "working", 0.0]], keys="Shift", at=0.9)
scene("pill", "away", says=[["Clicking Save", "working", 0.0]], at=0.9, away=True)
scene("field", "large", k=1.3334, shape="open")
scene("field", "typed", shape="open", text="Open my mail and read the newest one")
scene("field", "typed in Tamil", shape="open", text="நாளைக்கு meeting வை")
scene("field", "typed a lot", shape="open", text="Write to Asha that I am coming at half past five, and that she should bring the papers")
scene("field", "chosen", shape="open", text="Open my mail", chosen=[5, 12])
scene("field", "answer", shape="open", hint="Your answer")
for t in (0.2, 0.55):
    scene("field", f"opens {t}", shape="open", was="rest", way=t)
    scene("field", f"comes {t}", shape="rest", was="", way=t)
long = "Barcelona has two matches. " * 9
for name, text, at in (
    ("begins", "Saved for Thursday, 21 January at 1:30 AM.", 0.12),
    ("writes", "Saved for Thursday, 21 January at 1:30 AM.", 0.5),
    ("ends", "Saved for Thursday, 21 January at 1:30 AM.", 0.87),
    ("long", long, 2.0),
    ("long writes", long, 0.6),
    ("two lines", "First this happened.\nThen that: https://example.com/a/b", 2.0),
    ("Tamil", "நாளைக்கு காலை 10 மணிக்கு meeting இருக்கு.", 2.0),
    ("middle", "You have a meeting with Asha at ten, and another one with the people from the bank at half past three.", 2.0),
):
    scene("caption", name, text=text, at=at)
scene("caption", "list", lines=["1. Example one", "2. Example two", "3. Example three"], at=2.0)
scene("caption", "large", k=1.3334, text=long, at=2.0)
scene("caption", "goes", text="Saved.", at=2.0, gone=0.1)
scene("caption", "larger", text="Saved for Thursday.", at=2.0, size=24)
word = dict(kind="text", name="a", x=240, y=60, text="Look here", size=30, color="red")
for name, thing, at in (
    ("words", word, 5.0),
    ("words begin", word, 0.1),
    ("words bold", dict(word, bold=True, color="navy", size=22), 5.0),
    ("words leaning", dict(word, italic=True, color="teal", size=22), 5.0),
    ("words of Georgia", dict(word, font="Georgia", size=26), 5.0),
    ("two lines", dict(word, text="One\nand two", size=20), 5.0),
    ("capsule", dict(word, capsule=True, color="white", size=20), 5.0),
    ("capsule begins", dict(word, capsule=True, color="white", size=20), 0.12),
    ("point", dict(word, text="- A long point of a list that needs a second line because it does not fit into this one at all", size=14), 5.0),
    ("line", dict(kind="line", name="a", points=[[40, 90], [160, 20], [300, 100], [440, 40]], color="blue", width=5), 5.0),
    ("line begins", dict(kind="line", name="a", points=[[40, 90], [160, 20], [300, 100], [440, 40]], color="blue", width=5), 0.12),
    ("arrow", dict(kind="arrow", name="a", points=[[60, 90], [400, 30]], color="green", width=4), 5.0),
    ("circle", dict(kind="circle", name="a", x=240, y=60, radius=45, color="orange", width=4), 5.0),
    ("circle begins", dict(kind="circle", name="a", x=240, y=60, radius=45, color="orange", width=4), 0.06),
    ("disc", dict(kind="circle", name="a", x=240, y=60, radius=45, color="#ff8a1f", filled=True), 5.0),
    ("box", dict(kind="box", name="a", x=240, y=60, w=200, h=80, color="purple", width=3), 5.0),
):
    scene("thing", name, thing=thing, at=at)
scene("thing", "another colour", before=dict(word, capsule=True, color="white", size=20), thing=dict(word, capsule=True, color="yellow", size=20), at=0.15)
scene("thing", "larger", before=dict(word, size=20), thing=dict(word, size=34), at=0.12)
scene("thing", "one more word", before=dict(word), thing=dict(word, text="Look here now"), at=0.12)
scene("thing", "goes", thing=dict(word), at=5.0, gone=0.1)
scene("thing", "at 1.5", ratio=1.5, thing=dict(word, x=360, y=90, size=45), at=5.0)
if "reference" in sys.argv[3:]:
    scenes.clear()
    # Qt without Windows has a screen of 800 x 800, and takes the pill itself for what lies under its glass
    for look, words in (("listening", "Listening"), ("hearing", "Open my calendar and"), ("working", "Clicking Save"), ("waiting", "Waiting for you"), ("asleep", "Asleep"), ("error", "No internet")):
        scene("pill", look, ratio=2, says=[[words, look, 0.0]], at=0.9, own=True)
    for shape in ("rest", "open", "ask"):
        scene("field", shape, ratio=2, shape=shape)
    scene("caption", "short", ratio=2, text="Saved for Thursday, 21 January at 1:30 AM.", at=1.9)
    scene("caption", "long", ratio=2, text=long, at=1.9)
    scene("caption", "list", ratio=2, lines=["1. Example one", "2. Example two", "3. Example three"], at=1.9)


def behind():
    image = QImage(14, 4, QImage.Format_RGB32)
    for x in range(14):
        for y in range(4):
            image.setPixelColor(x, y, QColor(20 + 16 * x, 90 + 30 * y, 200 - 9 * x))
    return image


def desk():
    d = NS(
        listener=NS(active=False, wanted=False),
        task=None,
        plan=NS(busy=True, thinking=False, asked=None),
        theme=NS(reduce=False),
        overlay=NS(away=False),
        s={},
        preview=False,
        closing=False,
        asks=lambda: False,
        busy_window=lambda: False,
        pending_q=None,
    )
    d.handsfree = NS(panel=caption.Caption(d))
    d.pill = status.Status(d)
    return d


def image(wide, high, ratio):
    one = QImage(round(wide * ratio), round(high * ratio), QImage.Format_ARGB32_Premultiplied)
    one.fill(Qt.transparent)
    p = QPainter(one)
    p.scale(ratio, ratio)
    return one, p


def draw(one):
    Clock.now, Screens.now = 100.0, Screen(one["k"], QRect(0, 0, 800, 800) if "reference" in sys.argv[3:] else None)
    ratio, d = one["ratio"], desk()
    if one["piece"] == "pill":
        s = d.pill
        s.scale()
        for words, look, _ in one["says"]:
            if "keys" in one:
                s.sign(one["keys"])
            s.say(words, look)
        s.wide, s.behind, d.overlay.away = s.aim, behind() if one.get("behind") else None, one.get("away", False)
        Clock.now += one["at"]
        for _ in range(3 if one.get("own") else 0):
            made, p = image(s.width(), s.height(), 1)
            s.draw(p, Clock.now)
            p.end()
            part = made.copy(s.pill().toAlignedRect().adjusted(-6, -6, 6, 6))
            s.behind = part.scaled(14, 4, Qt.IgnoreAspectRatio, Qt.SmoothTransformation)
        made, p = image(s.width(), s.height(), ratio)
        s.draw(p, Clock.now)
    elif one["piece"] == "field":
        s, f = d.pill, d.pill.field
        s.scale()
        s.wide = s.aim
        if "way" in one:
            if one["was"]:
                f.take(one["was"])
            f.fit()
            f.shape = one["shape"]
            pill = s.pill()
            if not one["was"]:
                f.wide, f.high, f.solid = max(pill.width(), 60 * f.k), pill.height(), 0.0
            size = f.SIZE[f.shape]
            f.from_, f.to = (f.wide, f.high, f.solid), (size[0] * f.k, size[1] * f.k, 1.0)
            f.step(1 + (one["way"] - 1) ** 3)
        else:
            f.hint = one.get("hint") or f.hint
            f.entry.setPlaceholderText(f.hint)
            f.take(one["shape"])
        f.entry.setText(one.get("text", ""))
        if "chosen" in one:
            f.entry.setSelection(one["chosen"][0], one["chosen"][1] - one["chosen"][0])
        f.place_parts()
        made, p = image(f.width(), f.height(), ratio)
        f.render(p, QPoint(0, 0), QRegion(), QWidget.RenderFlag.DrawChildren)
    elif one["piece"] == "caption":
        c = d.handsfree.panel
        c.tune(one.get("size", 15))
        c.present(one.get("lines") or one["text"], True)
        Clock.now += one["at"]
        if "gone" in one:
            c.gone = Clock.now - one["gone"]
        made, p = image(c.width(), c.height(), ratio)
        c.draw(p, Clock.now)
        one["area"] = [c.x(), c.y(), c.width(), c.height()]
        one["broken"] = c.lines
    else:
        o = overlay.Overlay.__new__(overlay.Overlay)
        o.d = d
        d.pill.move(-5000, 0)
        overlay.ratio = lambda at: ratio
        overlay.logical = lambda x, y: QPointF(x / ratio, y / ratio)
        thing = o.thing(one["thing"])
        if "before" in one:
            thing.same(o.thing(one["before"]))
        thing.begin(Clock.now)
        Clock.now += one["at"]
        if "gone" in one:
            thing.gone = Clock.now - one["gone"]
        made, p = image(480, 120, ratio)
        p.setRenderHint(QPainter.Antialiasing)
        end = thing.draw(p, Clock.now)
        one["end"] = [end.x(), end.y()] if end else None
        one["area"] = list(thing.area().getRect())
        one["words"] = thing.text
        one["long"] = thing.long
    p.end()
    return made


pictures = [draw(one) for one in scenes]
if "reference" in sys.argv[3:]:
    for one, made in zip(scenes, pictures):
        ground = QImage(made.size(), QImage.Format_RGB32)
        ground.fill(QColor("#6f7f95"))
        p = QPainter(ground)
        p.drawImage(0, 0, made)
        p.end()
        ground.save(f"{OUT}/{one['name'].replace('caption', 'answer').replace(' ', '-')}.png")
    print(len(pictures), "pictures with", theme.family() or "the typeface of Windows")
    sys.stdout.flush()
    os._exit(0)
WIDE, x, y, line = 1600, 0, 0, 0
for one, made in zip(scenes, pictures):
    w, h = made.width(), made.height()
    if x + w > WIDE:
        x, y, line = 0, y + line + 2, 0
    one["cell"] = [x, y, w, h]
    x, line = x + w + 2, max(line, h)
sheet = QImage(WIDE, y + line, QImage.Format_ARGB32_Premultiplied)
sheet.fill(Qt.transparent)
p = QPainter(sheet)
p.setCompositionMode(QPainter.CompositionMode_Source)
for one, made in zip(scenes, pictures):
    p.drawImage(one["cell"][0], one["cell"][1], made)
p.end()
sheet.convertToFormat(QImage.Format_ARGB32).save(OUT + ".png")
open(OUT + ".json", "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in scenes) + "\n]\n")
print(len(scenes), "moments,", sheet.width(), "x", sheet.height(), "with", theme.family() or "the typeface of Windows")
sys.stdout.flush()
os._exit(0)
