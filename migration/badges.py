"""Pictures of the numbers and the grid that lie over the screen, made by the Python app:

    python migration/badges.py ROOT PACKAGES OUT

Like pieces.py. The screens are invented and small, and no window is opened. Qt makes its letters in another way as soon as one screen is
scaled, and it finds that out only once. So each scaling is painted by a process of its own.
"""

import json
import os
import subprocess
import sys
from pathlib import Path
from types import SimpleNamespace as NS

ROOT, PACKAGES, OUT = sys.argv[1:4]
MINE = sys.argv[4] if len(sys.argv) > 4 else ""
WIDE = 1600

BUTTONS = [[40, 40, 90, 40], [150, 30, 30, 30], [10, 100, 300, 24], [10, 126, 300, 24], [200, 44, 16, 16], [330, 0, 16, 16], [330, 60, 260, 180], [0, 250, 24, 24], [560, 370, 40, 30]]
scenes = []


def scene(name, k, scaled=None, **more):
    """`scaled`: some other screen is, and this one is not."""
    scenes.append(dict(name=f"{name} {k}" + (" beside a scaled one" if scaled else ""), k=k, scaled=scaled or k, **more))


for k in (1.0, 1.25, 1.5, 1.75, 2.0):
    scene("numbers", k, rects=BUTTONS)
    scene("large numbers", k, rects=BUTTONS, first=7, step=18)
    scene("grid", k, field=[0, 0, 600, 400])
    scene("smaller field", k, field=[200, 133, 400, 266])
    scene("small field", k, field=[267, 178, 333, 222])
    scene("small field at the edge", k, field=[533, 0, 599, 44])
    scene("marked", k, rects=BUTTONS[:2], mark=[300, 200])
    scene("only marked", k, mark=[85, 60])
    scene("on another screen", k, corner=[-900, -40], rects=BUTTONS[:4], mark=[20, 20])
scene("numbers", 1.0, 1.5, rects=BUTTONS)
scene("grid", 1.0, 1.25, field=[0, 0, 600, 400])


def there(value, k, corner=0):
    return round(value * k) + corner


def paint(one):
    from PySide6.QtCore import QPoint, QRect, Qt
    from PySide6.QtGui import QImage, QRegion
    from PySide6.QtWidgets import QWidget

    from ffdesk import reach

    k, (left, top) = one["k"], one.get("corner", (0, 0))
    area = left, top, left + there(600, k), top + there(400, k)
    board = reach.Badges(area, k, NS(geometry=lambda: QRect(left, top, 600, 400)))
    if "field" in one:
        l, t, r, b = one["field"]
        board.grid((there(l, k, left), there(t, k, top), there(r, k, left), there(b, k, top)))
    if "rects" in one:
        rects = [(there(x, k, left), there(y, k, top), there(w, k), there(h, k)) for x, y, w, h in one["rects"]]
        numbers = [str(one.get("first", 1) + n * one.get("step", 1)) for n in range(len(rects))]
        # As `Reach.draw` puts them, but these numbers may be longer
        real, reach.size = reach.size, lambda text, k: real(numbers[int(text) - 1], k)
        tags = reach.places(rects, area, k)
        reach.size = real
        board.number(tags, numbers)
    if "mark" in one:
        board.mark = there(one["mark"][0], k, left), there(one["mark"][1], k, top)
    image = QImage(area[2] - area[0], area[3] - area[1], QImage.Format_ARGB32_Premultiplied)
    image.fill(Qt.transparent)
    image.setDevicePixelRatio(k)
    board.resize(600, 400)
    board.render(image, QPoint(0, 0), QRegion(), QWidget.RenderFlag.DrawChildren)
    image.setDevicePixelRatio(1)
    one.update(area=list(area), real=[*board.field] if board.field else None, small=bool(board.field and board.small), tags=[[tag.text, list(tag.rect)] for tag in board.tags], at=list(board.mark) if board.mark else None)  # fmt: skip
    return image


if MINE:
    os.environ["QT_QPA_PLATFORM"] = "windows"
    sys.path[:0] = [ROOT]
    sys.path.append(PACKAGES)
    from PySide6.QtWidgets import QApplication

    app = QApplication([])
    from ffdesk import overlay

    overlay.Surface.show = overlay.Surface.raise_ = lambda self: None
    done = []
    for n, one in enumerate(scenes):
        if str(one["scaled"]) == MINE:
            paint(one).save(f"{OUT}-{n}.png")
            done.append([n, one])
    print(json.dumps(done))
    sys.stdout.flush()
    os._exit(0)

for scaled in sorted({one["scaled"] for one in scenes}):
    env = dict(os.environ, QT_ENABLE_HIGHDPI_SCALING="0", QT_SCALE_FACTOR=str(scaled))
    if scaled == 1:
        del env["QT_SCALE_FACTOR"]
    told = subprocess.run([sys.executable, "-B", __file__, *sys.argv[1:4], str(scaled)], env=env, capture_output=True, text=True, check=False)
    if told.returncode or not told.stdout:
        sys.exit(told.stderr[-3000:])
    for n, one in json.loads(told.stdout):
        scenes[n] = one

os.environ["QT_QPA_PLATFORM"] = "offscreen"
from PySide6.QtCore import Qt  # noqa: E402
from PySide6.QtGui import QImage, QPainter  # noqa: E402

pictures = [QImage(f"{OUT}-{n}.png") for n in range(len(scenes))]
x, y, line = 0, 0, 0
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
Path(OUT + ".json").write_text("[\n" + ",\n".join(json.dumps(one) for one in scenes) + "\n]\n", encoding="utf-8", newline="\n")
for n in range(len(scenes)):
    Path(f"{OUT}-{n}.png").unlink()
print(len(scenes), "moments,", sheet.width(), "x", sheet.height())
