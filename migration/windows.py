"""What kind of windows the Python app has: whether they are in the taskbar, whether they can take the keyboard, and who gets a click where.

    python migration/windows.py ROOT OUT.json

They are real windows, but on a desktop that nobody sees. The desk behind them is invented. Below them lies a window of somebody else, in which
the user works.
"""

import ctypes as ct
import json
import os
import sys
import time
from types import SimpleNamespace as NS

user = ct.WinDLL("user32", use_last_error=True)
user.CreateDesktopW.restype = user.WindowFromPoint.restype = user.GetActiveWindow.restype = user.GetWindow.restype = ct.c_void_p
user.SetThreadDesktop.argtypes = (ct.c_void_p,)
user.SendMessageW.argtypes = (ct.c_void_p, ct.c_uint, ct.c_size_t, ct.c_ssize_t)
desktop = user.CreateDesktopW(f"xenode-windows-{os.getpid()}", None, None, 0, 0x10000000, None)
if not desktop or not user.SetThreadDesktop(desktop):
    sys.exit("There is no desktop of its own. Nothing was opened.")

os.environ["QT_QPA_PLATFORM"] = "windows"
os.environ["QT_SCALE_FACTOR"] = "1"
ROOT, OUT = sys.argv[1], sys.argv[2]
sys.path.insert(0, ROOT)

from PySide6.QtCore import QObject, QPointF, Signal  # noqa: E402
from PySide6.QtGui import QColor  # noqa: E402
from PySide6.QtWidgets import QApplication, QWidget  # noqa: E402

app = QApplication([])
from ffdesk import caption, kit, overlay, status, theme  # noqa: E402

status.Status.peek = lambda self: None  # nobody looks at the screen of the user
status.Status.filled = lambda self: False


class POINT(ct.Structure):
    _fields_ = [("x", ct.c_long), ("y", ct.c_long)]


user.WindowFromPoint.argtypes = (POINT,)


class Theme(QObject):
    changed = Signal()
    dark, scheme, reduce, high, solid = True, "lavender", False, False, False


def pump(seconds=0.35):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        app.processEvents()
        time.sleep(0.002)


def handle(window):
    return int(window.winId())


below = QWidget()
below.setWindowTitle("Somebody else")
screen = app.primaryScreen()
below.setGeometry(screen.geometry())
below.show()
pump(0.1)

d = NS(
    listener=NS(active=False, wanted=False, toggle=lambda: None, rest=lambda: None),
    task=None,
    plan=NS(busy=False, thinking=False, asked=None, show=lambda: None),
    theme=Theme(),
    overlay=NS(away=False, home=lambda: None),
    s={},
    preview=False,
    closing=False,
    confirmation=None,
    asks=lambda: False,
    busy_window=lambda: False,
    pending_q=None,
)
d.handsfree = NS(panel=caption.Caption(d))
d.pill = d.status = status.Status(d)
painter = NS(paint=lambda p, area, now: p.fillRect(area.adjusted(100, 100, -100, -100), QColor("#40ff0000")))
glass = overlay.Glass(painter, screen)
names = {"pill": d.pill, "stop": d.pill.button, "catch": d.pill.catch, "field": d.pill.field, "caption": d.handsfree.panel, "glass": glass}
BITS = dict(topmost=0x8, through=0x20, tool=0x80, app=0x40000, layered=0x80000, never_active=0x8000000)


def about(window):
    one = handle(window)
    style = user.GetWindowLongW(ct.c_void_p(one), -20) & 0xFFFFFFFF
    kept = ct.c_ulong()
    user.GetWindowDisplayAffinity(ct.c_void_p(one), ct.byref(kept))
    owned = bool(user.GetWindow(one, 4))
    return dict(
        {name: bool(style & bit) for name, bit in BITS.items() if name != "app"},
        taskbar=bool(style & BITS["app"]) or not (style & BITS["tool"]) and not owned,
        photographed=kept.value != 0x11,
        # What Windows is told when somebody presses the mouse on it: 3 is “it does not become the active one”
        press=user.SendMessageW(one, 0x21, handle(below), 0x0201 << 16 | 1) & 0xF,
    )


def gets(x, y):
    """Who gets a click there."""
    ratio = screen.devicePixelRatio()
    one = user.WindowFromPoint(POINT(round(x * ratio), round(y * ratio)))
    for name, window in names.items():
        if window.isVisible() and handle(window) == one:
            return name
    return "somebody else" if one == handle(below) else "?"


moments = []


def moment(name, points):
    pump()
    visible = {one: window for one, window in names.items() if window.isVisible()}
    moments.append(
        dict(
            name=name,
            windows={one: about(window) for one, window in visible.items()},
            clicks={where: gets(point.x(), point.y()) for where, point in points.items()},
            active="somebody else" if user.GetActiveWindow() == handle(below) else "ours",
        )
    )


def places():
    s, k = d.pill, d.pill.k
    corner, r = QPointF(s.pos()), s.pill()
    return {
        "blossom": s.centre(),
        "words": corner + QPointF(r.left() + 16 * k, r.center().y()),
        "button": corner + s.knob(r),
        "beside the blossom": s.centre() + QPointF(60 * k, 0),
        "below the pill": corner + QPointF(r.center().x(), r.bottom() + 16 * k),
    }


user.SetActiveWindow(ct.c_void_p(handle(below)))
d.listener.active = d.listener.wanted = True
d.pill.arrange()
moment("it listens", places())
d.plan.busy = True
d.pill.arrange()
moment("it works", places())
panel = d.handsfree.panel
panel.present("Saved for Thursday, 21 January at 1:30 AM.", True)
middle = panel.geometry().center()
moment("it answers", {"answer": QPointF(middle)})
panel.away()
glass.reveal()
moment("it draws", {"drawing": QPointF(screen.geometry().center())})
glass.hide()
d.plan.busy = d.listener.active = d.listener.wanted = False
d.pill.arrange()
field = d.pill.field
moment("it rests", {**places(), "field": QPointF(field.geometry().center())})
d.asks = lambda: True
d.pill.arrange()
moment("it asks", {"no": QPointF(field.geometry().center()) - QPointF(40, 0), "yes": QPointF(field.geometry().center()) + QPointF(40, 0), "blossom": d.pill.centre()})
# A window of its own, with its place in the taskbar. It may take the keyboard
names["sheet"] = sheet = kit.Sheet(d, "Settings", 780, 640)
for one in (d.pill, field):
    one.hide()
theme.protect(sheet)
sheet.show()
pump()
moments.append(dict(name="the settings", windows=dict(sheet=about(sheet)), clicks=dict(middle=gets(sheet.geometry().center().x(), sheet.geometry().center().y()))))
open(OUT, "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one) for one in moments) + "\n]\n")
for one in moments:
    print(json.dumps(one))
sys.stdout.flush()
os._exit(0)
