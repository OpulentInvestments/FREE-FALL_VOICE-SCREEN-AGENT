"""Pictures of every painted shape, made by the Python app, to hold the Rust ones against.

    python migration/scenes.py ROOT OUT [plain]

ROOT is a copy of the Python app. All pictures lie side by side in OUT.png, and OUT.json says where each one is and how it was painted.
`plain`: without the bought typeface, as in the fixtures of this repository. Everything is painted in memory: no window is opened.
"""

import json
import os
import sys

os.environ["QT_QPA_PLATFORM"] = "windows"  # letters as the app draws them, not as an offscreen Qt does
ROOT, OUT = sys.argv[1], sys.argv[2]
sys.path.insert(0, ROOT)

from PySide6.QtCore import QPointF, QRectF, Qt  # noqa: E402
from PySide6.QtGui import QColor, QGuiApplication, QImage, QPainter, QPen  # noqa: E402

app = QGuiApplication([])
from ffdesk import glass, theme  # noqa: E402

if "plain" in sys.argv[3:]:
    theme.family = lambda: ""

HELLO = "Open my calendar and write to Asha at 12:30"
SPEECH = "நாளைக்கு meeting வை at 5, नमस्ते"
scenes = []


def scene(name, wide, high, *draws, scale=1.0, ground=""):
    scenes.append(dict(name=name, wide=wide, high=high, scale=scale, ground=ground, draws=[dict(do=do, **more) for do, more in draws]))


def blossom(at, size, look, now=1.0, **more):
    return "blossom", dict(at=at, size=size, look=look, now=now, **more)


for look in ("listening", "hearing", "working", "waiting", "asleep", "error"):
    for scale in (1.0, 1.5):
        scene(f"blossom {look} {scale}", 84, 84, blossom([42, 42], 50, look, 12.3), scale=scale)
scene("blossom 1.25", 84, 84, blossom([42, 42], 50, "working", 3.0), scale=1.25)
scene("blossom loud", 84, 84, blossom([42, 42], 50, "hearing", 7.7, level=0.8), scale=2.0)
scene("blossom changes", 84, 84, blossom([42, 42], 50, "working", 5.0, before="listening", share=0.4), scale=1.0)
scene("blossom away", 84, 84, blossom([42, 42], 50, "listening", 5.0, away=True), scale=1.0)
scene("blossom large", 160, 160, blossom([80, 80], 104, "working", 1.0, still=True), scale=1.0)
scene("blossom huge", 160, 160, blossom([80, 80], 104, "working", 20.0), scale=1.5)
for name in glass.colours.SETS:
    scene(f"dot {name}", 42, 42, blossom([21, 21], 27, "working", 1.0, still=True, name=name), scale=1.0)
for scale in (1.0, 1.5):
    scene(f"pill {scale}", 220, 48, ("frosted", dict(rect=[10, 8, 200, 28])), scale=scale)
    scene(f"pill over something {scale}", 220, 48, ("frosted", dict(rect=[10, 8, 200, 28], behind=True)), scale=scale)
    scene(f"stop {scale}", 24, 24, ("stop", dict(at=[12, 12], size=17)), scale=scale)
    scene(f"capsule {scale}", 230, 70, ("capsule", dict(rect=[20, 16, 190, 34])), scale=scale)
scene("stop hot", 24, 24, ("stop", dict(at=[12, 12], size=17, hot=True)))
scene("capsule soft", 230, 110, ("capsule", dict(rect=[20, 16, 190, 76], radius=21)))
scene("capsule faint", 230, 70, ("capsule", dict(rect=[20, 16, 190, 34], alpha=0.5)))
scene("drip near", 230, 70, ("capsule", dict(rect=[20, 16, 160, 34])), ("drip", dict(rect=[20, 16, 160, 34], at=[182, 33], radius=6.1)), ("pen", dict(at=[182, 33], radius=6.1, ink="#ffffff")))
scene("drip far", 230, 70, ("capsule", dict(rect=[20, 16, 150, 34])), ("drip", dict(rect=[20, 16, 150, 34], at=[196, 30], radius=6.1)), ("pen", dict(at=[196, 30], radius=6.1, ink="#ffd21f", share=0.7)))
for share in (0.0, 0.31, 1.0):
    scene(f"ring {share}", 40, 40, ("ring", dict(at=[20, 20], size=26, share=share, width=2.6)), ground="#17171b")
scene("marquee", 120, 60, ("marquee", dict(rect=[10.3, 8.6, 97.2, 41.9], now=0.13)), ground="#7788aa")
for scale in (1.0, 1.25, 2.0):
    scene(f"pointer {scale}", 50, 50, ("pointer", dict(at=[12, 12], size=22)), scale=scale)
scene("pointer turned", 60, 60, ("pointer", dict(at=[20, 20], size=22, turn=12.0)))
scene("yours", 40, 40, ("yours", dict(at=[10, 10])))
wave = [[10, 60], [40, 12], [80, 70], [120, 20], [170, 50]]
scene("line", 180, 90, ("line", dict(points=wave, ink="#f0143c", width=4)))
scene("line begun", 180, 90, ("line", dict(points=wave, ink="#1467d8", width=4, share=0.37)))
scene("arrow", 180, 90, ("line", dict(points=[[12, 70], [150, 22]], ink="#1fa84a", width=4)), ("head", dict(points=[[12, 70], [150, 22]], ink="#1fa84a", width=4)))
scene("star", 100, 100, ("line", dict(points=[[50, 8], [62, 40], [94, 40], [68, 60], [78, 92], [50, 72], [22, 92], [32, 60], [6, 40], [38, 40], [50, 8]], ink="#ffd21f", width=3)))
# Letters on the black of an answer, and in the pill
for size in (13, 14.5, 17, 23, 30):
    scene(f"letters {size}", 480, 60, ("capsule", dict(rect=[8, 8, 460, 40])), ("text", dict(at=[20, 34], text=HELLO, size=size, weight=430, ink="#ffffff")))
    scene(f"speech {size}", 480, 60, ("capsule", dict(rect=[8, 8, 460, 40])), ("text", dict(at=[20, 34], text=SPEECH, size=size, weight=430, ink="#ffffff")))
scene("letters 1.5", 480, 60, ("capsule", dict(rect=[8, 8, 460, 40])), ("text", dict(at=[20, 34.3], text=HELLO, size=17, weight=430, ink="#ffffff")), scale=1.5)
scene("letters bold", 480, 60, ("capsule", dict(rect=[8, 8, 460, 40])), ("text", dict(at=[20, 34], text=HELLO, size=18, weight=700, ink="#ffffff")))
scene("letters leaning", 480, 60, ("text", dict(at=[20, 34], text=HELLO, size=18, weight=430, italic=True, ink="#b42335")), ground="#ffffff")
scene("signs", 120, 40, ("signs", dict(at=[10, 28], text="\ue720\ue713\ue945\uea18", size=20, ink="#6d3fd8")), ground="#ffffff")
pill = [10, 8, 170, 28]
for words, weight in ((HELLO, 580), (SPEECH, 580)):
    kind = "speech" if words is SPEECH else "words"
    for name, more in (("coming", dict(shown=0.45, soft=34)), ("there", dict(shown=1.0, soft=34, cut=True))):
        scene(f"pill {kind} {name}", 190, 48, ("frosted", dict(rect=pill, behind=True)), ("faded", dict(rect=[22, 8, 120, 28], text=words, size=13, weight=weight, ink="#17171b", **more)))
    scene(f"pill {kind} end", 190, 48, ("frosted", dict(rect=pill, behind=True)), ("ending", dict(rect=[22, 8, 120, 28], text=words, size=13, weight=weight, ink="#17171b", soft=26)))
scene("pill clear words", 190, 48, ("frosted", dict(rect=pill)), ("faded", dict(rect=[22, 8, 120, 28], text="Listening", size=13, weight=580, ink="#17171b", shown=1.0, soft=34)), scale=1.5)


def behind():
    """What may lie under a pill: 14 x 4 dots."""
    image = QImage(14, 4, QImage.Format_RGB32)
    for x in range(14):
        for y in range(4):
            image.setPixelColor(x, y, QColor(20 + 16 * x, 90 + 30 * y, 200 - 9 * x))
    return image


def paint(p, one):
    kind, at = one["do"], QPointF(*one["at"]) if "at" in one else None
    r = QRectF(*one["rect"]) if "rect" in one else None
    if kind == "blossom":
        glass.blossom(p, at, one["size"], one["look"], one["now"], one.get("before"), one.get("share", 1.0), one.get("level", 0.0), one.get("still", False), one.get("away", False), one.get("name", ""))
    elif kind == "frosted":
        glass.frosted(p, r, behind=behind() if one.get("behind") else None)
    elif kind == "stop":
        glass.stop_sign(p, at, one["size"], one.get("hot", False))
    elif kind == "capsule":
        glass.capsule(p, r, one.get("radius"), one.get("alpha", 1.0))
    elif kind == "drip":
        glass.drip(p, r, at, one["radius"])
    elif kind == "pen":
        glass.pen(p, at, one["radius"], QColor(one["ink"]), one.get("share", 1.0))
    elif kind == "ring":
        glass.ring(p, at, one["size"], one["share"], one["width"])
    elif kind == "marquee":
        glass.marquee(p, r, one["now"])
    elif kind == "pointer":
        glass.pointer(p, at, one["size"], turn=one.get("turn", 0.0))
    elif kind == "yours":
        glass.yours(p, at)
    elif kind == "line":
        points = [QPointF(*q) for q in one["points"]]
        line, _ = glass.part(glass.smooth(points), one.get("share", 1.0))
        p.strokePath(line, QPen(QColor(one["ink"]), one["width"], Qt.SolidLine, Qt.RoundCap, Qt.RoundJoin))
    elif kind == "head":
        path = glass.smooth([QPointF(*q) for q in one["points"]])
        tip = glass.head(QPointF(*one["points"][-1]), path.pointAtPercent(max(0.0, 1 - 14 / max(15.0, path.length()))), one["width"] * 3.6 + 5)
        p.strokePath(tip, QPen(QColor(one["ink"]), one["width"], Qt.SolidLine, Qt.RoundCap, Qt.RoundJoin))
    elif kind in ("text", "signs"):
        from ffdesk import kit

        p.setPen(QPen(QColor(one["ink"])))
        p.setFont(kit.glyphs(one["size"]) if kind == "signs" else glass.face(one["size"], one["weight"], one.get("italic", False)))
        p.drawText(at, one["text"])
    elif kind == "faded":
        glass.faded(p, r, one["text"], glass.face(one["size"], one["weight"]), QColor(one["ink"]), one["shown"], one["soft"], one.get("cut", False))
    elif kind == "ending":
        glass.ending(p, r, one["text"], glass.face(one["size"], one["weight"]), QColor(one["ink"]), one["soft"])


WIDE, x, y, line = 1500, 0, 0, 0
for one in scenes:
    w, h = round(one["wide"] * one["scale"]), round(one["high"] * one["scale"])
    if x + w > WIDE:
        x, y, line = 0, y + line + 2, 0
    one["cell"] = [x, y, w, h]
    x, line = x + w + 2, max(line, h)
sheet = QImage(WIDE, y + line, QImage.Format_ARGB32_Premultiplied)
sheet.fill(Qt.transparent)
for one in scenes:
    left, top, w, h = one["cell"]
    image = QImage(w, h, QImage.Format_ARGB32_Premultiplied)
    image.fill(QColor(one["ground"]) if one["ground"] else Qt.transparent)
    p = QPainter(image)
    p.setRenderHint(QPainter.Antialiasing)
    p.scale(one["scale"], one["scale"])
    for draw in one["draws"]:
        p.save()
        paint(p, draw)
        p.restore()
    p.end()
    p = QPainter(sheet)
    p.setCompositionMode(QPainter.CompositionMode_Source)
    p.drawImage(left, top, image)
    p.end()
sheet.convertToFormat(QImage.Format_ARGB32).save(OUT + ".png")
open(OUT + ".json", "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in scenes) + "\n]\n")
print(len(scenes), "scenes,", sheet.width(), "x", sheet.height(), "with", theme.family() or "the typeface of Windows")
