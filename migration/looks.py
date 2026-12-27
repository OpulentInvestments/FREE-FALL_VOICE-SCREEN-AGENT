"""Colours, greys and sizes of the Python app as Rust tables: python migration/looks.py ROOT OUT"""

import os
import sys

os.environ["QT_QPA_PLATFORM"] = "offscreen"
sys.path.insert(0, sys.argv[1])

from PySide6.QtGui import QColor, QGuiApplication  # noqa: E402

app = QGuiApplication([])
from ffdesk import colours, glass, kit  # noqa: E402


def text(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def row(values):
    return "[" + ", ".join(text(one) for one in values) + "]"


out = [
    "//! Written by migration/looks.py from colours.py, glass.py and kit.py. Not to be changed by hand.",
    "",
    "use crate::colours::Set;",
    "use crate::kit::Grey;",
    "",
    f"pub const DEFAULT: &str = {text(colours.DEFAULT)};",
    "",
    f"pub const SETS: [Set; {len(colours.SETS)}] = [",
]
for name, one in colours.SETS.items():
    out += [
        "    Set {",
        f"        name: {text(name)},",
        f"        label: {text(one.label)},",
        f"        work: {row(one.work)},",
        f"        rest: {row(one.rest)},",
        f"        main: {text(one.main)},",
        f"        deep: {text(one.deep)},",
        f"        ink: {text(one.ink)},",
        f"        tint: {text(one.tint)},",
        f"        words: {text(one.words)},",
        "    },",
    ]
out += ["];", "", "/// Colours that can be named for a drawing.", f"pub const NAMED: [(&str, &str); {len(glass.COLOURS)}] = ["]
out += [f"    ({text(name)}, {text(value)})," for name, value in glass.COLOURS.items()]
names = [name for name in QColor.colorNames() if name != "transparent"]
out += ["];", "", "/// The names that Qt knows besides, those of SVG.", f"pub const SVG: [(&str, u32); {len(names)}] = ["]
out += [f"    ({text(name)}, 0x{QColor(name).rgb() & 0xFFFFFF:06x})," for name in names]
out += ["];", ""]
for look, values in kit.GREY.items():
    out += [f"pub const {look.upper()}: Grey = Grey {{"] + [f"    {name}: {text(value)}," for name, value in values.items()] + ["};", ""]
out += [f"pub const {name.upper()}: f64 = {float(size)};" for name, size in kit.SIZES.items()]
open(sys.argv[2], "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")
print(len(colours.SETS), "sets,", len(glass.COLOURS), "names,", len(names), "names of SVG")
