"""Tabs, the address and scrolling in a browser on a desktop that nobody sees: python migration/bars.py ROOT DESKTOP OUT.json

The same is done by crates/hands/examples/bars.rs. No key is pressed and no pointer moves: the browser does it itself.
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
from ffdrive import browser_actions, media, uia, window_actions, winutil as wu  # noqa: E402

win = next(w for w in wu.top_windows() if w.exe == "msedge.exe")
free, out = (lambda: None), []


def note(name, value):
    out.append([name, value])


def told():
    time.sleep(0.6)
    note("tabs", browser_actions.site_tabs(wu.info(win.hwnd)))
    note("address", media.address(win))


uia.on_screen(win, states=True)
time.sleep(1)
told()
note("address with the cursor", media.address(win, focused=True))
for turn in range(2):
    for way, amount in (("up", "top"), ("down", "bit"), ("down", "page"), ("down", "lot"), ("down", "bottom"), ("down", "page"), ("up", "page"), ("up", "top"), ("up", "bit")):
        time.sleep(0.3)
        note(f"{way} {amount}", window_actions._uia_scroll(win, way, amount, free))
    tabs = browser_actions.site_tabs(win)
    note("choose", bool(browser_actions.select_site(win, tabs[turn + 1], free)))
    told()
note("a tab that has moved", bool(browser_actions.select_site(win, ("x", (1, 2, 3, 4), False, "x"), free)))
runner = window_actions.Runner(lambda *a, **k: None, lambda: False)
note("choose by its title", runner.select_tab(win, browser_actions.tabs(win)[0], free))
told()
keep = next(t for t in browser_actions.site_tabs(win) if t[2])[0]
note("close", uia.close_tabs(win, lambda title: title != keep, free))
time.sleep(0.6)
told()
open(sys.argv[3], "w", encoding="utf-8", newline="\n").write(json.dumps(out, ensure_ascii=False, indent=1))
