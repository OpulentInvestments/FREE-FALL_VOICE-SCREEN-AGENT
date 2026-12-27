"""What the Python app reads from the windows of a desktop: python migration/screens.py ROOT DESKTOP OUT.json [TITLE]

`DESKTOP`: one that nobody sees, made by crates/screen/examples/sample.rs. The same comes out of crates/screen/examples/look.rs.
"""

import ctypes as ct
import json
import sys
import time

user = ct.WinDLL("user32", use_last_error=True)
user.OpenDesktopW.restype = ct.c_void_p
user.SetThreadDesktop.argtypes = (ct.c_void_p,)
desktop = user.OpenDesktopW(sys.argv[2], 0, False, 0x10000000)
if not desktop or not user.SetThreadDesktop(desktop):
    sys.exit("That desktop is not there.")
sys.path.insert(0, sys.argv[1])
from ffdrive import a11y, listed, uia, winutil as wu  # noqa: E402

ONLY = sys.argv[4] if len(sys.argv) > 4 else ""


def tried(act):
    try:
        return act()
    except (OSError, TimeoutError, ValueError):
        return "it did not answer"


def slim(row):
    return {name: value for name, value in row.items() if not (value is None or value is False or value == "")}


def walked(win, **how):
    found = uia.inspect(win, table=True, timeout=8, **how)[1]
    keep = "role", "title", "rect", "enabled", "id", "help", "ancestor", "layer", "parent_row"
    return [{name: one[name] for name in keep if one.get(name)} for one in found]


def listed_as(win, whole):
    rows = listed.shortlist(uia.on_screen(win, states=True), win.rect, win.exe in listed.BROWSERS, whole)
    return listed.written(listed.public(listed.together(rows, [])))


out = []
for win in wu.top_windows():
    if ONLY and ONLY not in win.title:
        continue
    tried(lambda: uia.on_screen(win, states=True))  # a browser lists its parts only from the first question on
    time.sleep(0.4)
    times = []
    for _ in range(7):
        began = time.perf_counter()
        rows = tried(lambda: uia.on_screen(win, states=True))
        times.append(time.perf_counter() - began)
    took, rows = sorted(times)[3], [slim(row) for row in rows]
    out.append(
        dict(
            title=win.title,
            cls=win.cls,
            exe=win.exe,
            rect=win.rect,
            app=wu.product(win.pid),
            float=wu.is_float(win),
            tool=wu.is_tool(win.hwnd),
            guarded=wu.protected_reason(win) or "",
            states=rows,
            plain=tried(lambda: [slim(row) for row in uia.on_screen(win)]),
            links=tried(lambda: uia.links(win)),
            tabs=tried(lambda: uia.names(win, 50019)),
            text=tried(lambda: uia.text(win)),
            console=tried(lambda: uia.console(win)),
            masks=tried(lambda: uia.masks(win)),
            sealed=tried(lambda: [slim(row) for row in uia.sealed(win)]),
            walk=tried(lambda: walked(win)),
            documents=tried(lambda: walked(win, documents=True)),
            frame=tried(lambda: walked(win, documents=True, chrome_only=True)),
            fields=tried(lambda: wu.window_text_deep(win.hwnd)),
            keyboard=tried(lambda: slim(a11y.focused(win.hwnd) or {})),
            list=tried(lambda: listed_as(win, False)),
            whole=tried(lambda: listed_as(win, True)),
        )
    )
    print(f"{win.title[:50]}: {len(rows)} rows in {took * 1000:.0f} ms, the median of seven", file=sys.stderr)
open(sys.argv[3], "w", encoding="utf-8", newline="\n").write(json.dumps(out, ensure_ascii=False, indent=1))
