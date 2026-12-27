"""How wide Qt sets texts, for each beginning of them: python migration/widths.py ROOT OUT [plain]"""

import json
import os
import sys

os.environ["QT_QPA_PLATFORM"] = "windows"
sys.path.insert(0, sys.argv[1])

from PySide6.QtCore import Qt  # noqa: E402
from PySide6.QtGui import QFontMetricsF, QGuiApplication  # noqa: E402

app = QGuiApplication([])
from ffdesk import glass, theme  # noqa: E402

if "plain" in sys.argv[3:]:
    theme.family = lambda: ""
TEXTS = [
    "Open my calendar and write to Asha at 12:30",
    "AVATAR To. We, Yo; “quoted” 100% (LT) 1. Tür – …",
    "நாளைக்கு meeting வை at 5, नमस्ते",
    "வணக்கம் Asha, எப்படி இருக்கீங்க?",
    "मुझे कल सुबह याद दिलाना",
    "తెలుగు ಕನ್ನಡ മലയാളം বাংলা ગુજરાતી ਪੰਜਾਬੀ ଓଡ଼ିଆ",
    "https:/\u200a/example.com/a/very/long/address?with=numbers&and=more",
    "Done 👍 – see you 😀!",
]
out = []
for size, weight in ((13, 580), (13.5, 430), (14.5, 430), (15.5, 430), (17, 430), (23, 430), (14, 600), (30, 700)):
    font = glass.face(size, weight)
    m = QFontMetricsF(font)
    out.append(
        dict(
            size=size,
            weight=weight,
            ascent=m.ascent(),
            descent=m.descent(),
            cap=m.capHeight(),
            texts=[
                dict(
                    text=text,
                    widths=[m.horizontalAdvance(text[: n + 1]) for n in range(len(text))] if k < 3 else [m.horizontalAdvance(text)],
                    short=[m.elidedText(text, Qt.ElideRight, wide) for wide in (40.0, 90.0, 150.0)],
                )
                for k, text in enumerate(TEXTS)
            ],
        )
    )
json.dump(out, open(sys.argv[2], "w", encoding="utf-8", newline="\n"), ensure_ascii=False)
print(len(out), "fonts,", sum(len(t["widths"]) for one in out for t in one["texts"]), "widths")
