"""What opens over the windows of the Python app: lists, the menu of the tray, and the small hints under the mouse. And the way that Tab takes.

    python migration/popups.py ROOT OUT [plain] [packages=FOLDER]

Everything is painted into pictures. No window appears.
"""

import json
import os
import sys

MORE = dict(one.split("=") for one in sys.argv[3:] if "=" in one)
os.environ["QT_QPA_PLATFORM"] = "windows"
ROOT, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
sys.path.insert(0, ROOT)
sys.path.append(MORE.get("packages") or os.path.join(ROOT, "app/brain/python/Lib/site-packages"))

from PySide6.QtCore import QEvent, QObject, QPoint, Qt, Signal  # noqa: E402
from PySide6.QtGui import QImage, QPainter  # noqa: E402
from PySide6.QtWidgets import QApplication, QMenu, QToolTip, QVBoxLayout, QWidget  # noqa: E402

app = QApplication([])
from ffdesk import kit, theme  # noqa: E402

if "plain" in sys.argv[3:]:
    theme.family = lambda: ""


class Theme(QObject):
    changed = Signal()

    def __init__(self, dark):
        super().__init__()
        self.dark, self.scheme, self.reduce = dark, "lavender", True


class Unseen(QObject):
    """Not even a hint may appear on the screen."""

    def eventFilter(self, obj, event):
        if event.type() in (QEvent.Polish, QEvent.Create, QEvent.WinIdChange) and isinstance(obj, QWidget) and obj.isWindow():
            obj.setAttribute(Qt.WA_DontShowOnScreen)
        return False


unseen = Unseen()
app.installEventFilter(unseen)
facts, pictures = [], []


def keep(name, widget, **more):
    image = QImage(widget.size(), QImage.Format_ARGB32_Premultiplied)
    image.fill(Qt.transparent)
    widget.render(image)
    facts.append(dict(name=name, **more))
    pictures.append(image)


NAMES = ["Only Freefall", "Hey Ada", "Hey Skyle", "Hey Luna", "Hey Leo", "Hey Nova", "Hey Iris", "Another name…"]
MANY = [f"Provider {n}" for n in range(1, 31)] + ["", "Add a provider of your own…"]
for dark in (True, False):
    look = "dark" if dark else "light"
    t = Theme(dark)
    w = QWidget()
    w.theme = t
    w.setStyleSheet(kit.skin(t))
    box = QVBoxLayout(w)
    w.setAttribute(Qt.WA_DontShowOnScreen)
    for name, options, now, wide in (("list", NAMES, 1, 182), ("long list", MANY, 0, 496), ("long list below", MANY, 25, 496)):
        d = kit.Drop(t, "x")
        for one in options:
            d.addItem(one) if one else d.insertSeparator(d.count())
        d.setCurrentIndex(now)
        d.setFixedWidth(wide)
        box.addWidget(d)
        w.resize(560, 300)
        w.show()
        app.processEvents()
        d.view().window().setAttribute(Qt.WA_DontShowOnScreen)
        d.showPopup()
        app.processEvents()
        v = d.view()
        c = v.window()
        at = c.geometry().topLeft() - d.mapToGlobal(QPoint(0, 0))
        rows = [v.visualRect(v.model().index(n, 0)) for n in range(d.count())]
        keep(f"{name} {look}", c, kind="list", dark=dark, options=options, now=now, wide=wide, at=[at.x(), at.y()], size=[c.width(), c.height()], first=[rows[0].x(), rows[0].y(), rows[0].width(), rows[0].height()], bar=v.verticalScrollBar().isVisible(), scroll=[v.verticalScrollBar().value(), v.verticalScrollBar().maximum(), v.verticalScrollBar().singleStep()])
        d.hidePopup()
        app.processEvents()
    for name, lines, now in (
        ("menu", ("Type something\tCtrl+Alt+F", "Listen", None, "Hide Freefall", "Settings", None, "Quit Freefall"), 1),
        ("menu while it works", ("Type something\tCtrl+Alt+F", "Stop listening", None, "Show Freefall", "Settings", None, "Stop the task", "Quit Freefall"), None),
    ):
        m = QMenu()
        m.setStyleSheet(kit.skin(t))
        m.setFont(kit.face())
        for line in lines:
            m.addAction(line) if line else m.addSeparator()
        if now is not None:
            m.setActiveAction(m.actions()[now])
        m.resize(m.sizeHint())
        keep(f"{name} {look}", m, kind="menu", dark=dark, lines=lines, now=now, rows=[[r.x(), r.y(), r.width(), r.height()] for r in (m.actionGeometry(a) for a in m.actions())])
    for text in ("Close", "Lavender"):
        QToolTip.showText(QPoint(300, 300), text, w)
        app.processEvents()
        tip = next(one for one in app.topLevelWidgets() if one.metaObject().className() == "QTipLabel" and one.text() == text)
        keep(f"tip {text} {look}", tip, kind="tip", dark=dark, text=text, at=[tip.x() - 300, tip.y() - 300])
        QToolTip.hideText()
        tip.hide()
        tip.deleteLater()
        app.processEvents()
        QApplication.sendPostedEvents(None, QEvent.DeferredDelete)
plain = QWidget()  # the button in the pill has no colours of its own
QToolTip.showText(QPoint(300, 300), "Stop", plain)
app.processEvents()
tip = next(one for one in app.topLevelWidgets() if one.metaObject().className() == "QTipLabel" and one.text() == "Stop")
keep("tip Stop", tip, kind="tip", dark=None, text="Stop", at=[tip.x() - 300, tip.y() - 300])

high = max(one.height() for one in pictures) + 2
wide = sum(one.width() + 2 for one in pictures)
sheet = QImage(wide, high, QImage.Format_ARGB32_Premultiplied)
sheet.fill(Qt.transparent)
p = QPainter(sheet)
p.setCompositionMode(QPainter.CompositionMode_Source)
x = 0
for fact, image in zip(facts, pictures):
    fact["cell"] = [x, 0, image.width(), image.height()]
    p.drawImage(x, 0, image)
    x += image.width() + 2
p.end()
sheet.convertToFormat(QImage.Format_ARGB32).save(OUT + ".png")
open(OUT + ".json", "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in facts) + "\n]\n")
for one in facts:
    print({k: v for k, v in one.items() if k not in ("options", "lines")})
sys.stdout.flush()
os._exit(0)
