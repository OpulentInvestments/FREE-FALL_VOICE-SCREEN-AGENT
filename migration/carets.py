"""What the Python app reads around the cursor of real text fields, and which words it selects there:

    python migration/carets.py ROOT DESKTOP TITLE OUT.json [ID …]

DESKTOP is one that nobody sees, made by crates/screen/examples/fields.rs. TITLE is a part of the title of the window. With the names of fields (as
their app has them in its code) only these are read, and no text is put into them: that is for a page in a browser. The Rust test does the same steps.
"""

import ctypes as ct
import json
import sys

ROOT, DESKTOP, TITLE, OUT, *IDS = sys.argv[1:]
user = ct.WinDLL("user32", use_last_error=True)
user.OpenDesktopW.restype = ct.c_void_p
user.SetThreadDesktop.argtypes = (ct.c_void_p,)
desktop = user.OpenDesktopW(DESKTOP, 0, False, 0x10000000)
if not desktop or not user.SetThreadDesktop(desktop):
    sys.exit("That desktop is not there.")
sys.path.insert(0, ROOT)
from ffdrive import dictate, uia, winutil as wu  # noqa: E402

user.SendMessageW.argtypes = (ct.c_void_p, ct.c_uint, ct.c_size_t, ct.c_void_p)
TEXTS = ["", "Asha Rao", "tea and tea and milk, tea", "நான் நாளைக்கு வரேன்", "She said 🙂 and left", "a\u00a0b\tc", "Dear Asha,\n\nhow are you?\n", "one\ntwo\none"]
WORDS = [[["tea", 0], ["tea", 0]], [["tea", 1], ["tea", 1]], [["tea", 0], ["milk", 0]], [["tea", 5], ["tea", 5]], [["one", 1], ["one", 1]], [["one", 0], ["two", 0]], [["how", 0], ["you?", 0]], [["🙂 and", 0], ["left", 0]], [["நாளைக்கு", 0], ["நாளைக்கு", 0]], [["TEA", 0], ["TEA", 0]]]
wanted, real = "", uia.interface


def interface(ptr, index, argtypes=(), *args):
    """Nothing has the keyboard on that desktop. So the field that is meant is the one “with the cursor”."""
    if index != 8 or args:
        return real(ptr, index, argtypes, *args)
    root = query = None
    raw = uia.P(uia.aut.SysAllocString(ct.c_wchar_p(wanted)))
    try:
        root = real(ptr, 6, (uia.P,), win.hwnd)
        query = real(ptr, 23, (uia.I, uia.VARIANT), 30011, uia.VARIANT(vt=8, val=raw.value))
        return real(root, 5, (uia.I, uia.P), 4, query)
    finally:
        uia.release(query), uia.release(root), uia.aut.SysFreeString(raw)


uia.aut.SysAllocString.restype = uia.P
uia.interface = interface
win = next(one for one in wu.top_windows() if TITLE in one.title)


def handle():
    with uia.session(win.hwnd) as (_, _, engine):
        el = uia.P(interface(engine, 8))
        try:
            return uia.prop(el, 30020) or 0
        finally:
            uia.release(el)


def seen(**how):
    found = dictate.place(win, **how)
    return found if found is None or isinstance(found, str) else vars(found)


def looks(**step):
    out.append(dict(id=wanted, **step, near=seen(size=3), whole=seen(whole=True)))


def chooses(words):
    try:
        good = dictate.choose(win, *map(tuple, words))
    except (OSError, ValueError):
        good = False
    looks(choose=words, good=good)


out = []
for wanted in IDS or ["2", "4", "5", "6", "7", "8", "9", "10"]:
    looks()
    if IDS:
        for words in WORDS:
            chooses(words)
        continue
    if out[-1]["whole"] is None or wanted in ("4", "10"):
        continue
    field = handle()
    for text in TEXTS:
        if "\n" in text and wanted == "2":
            continue
        put = text.replace("\n", "\r\n")
        user.SendMessageW(field, 0x0C, 0, ct.cast(ct.c_wchar_p(put), ct.c_void_p))
        size = len(put.encode("utf-16-le")) // 2
        looks(put=text)
        for a, b in sorted({(0, 0), (size, size), (min(3, size), min(3, size)), (0, size), (min(2, size), min(5, size)), (max(0, size - 4), size)}):
            user.SendMessageW(field, 0xB1, a, b)
            looks(select=[a, b])
        for words in WORDS:
            if any(one[0].split()[0] in text or one[0] == "TEA" for one in words):
                chooses(words)
open(OUT, "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in out) + "\n]\n")
print(len(out), "steps", sum(one["whole"] is not None for one in out), "with a field")
