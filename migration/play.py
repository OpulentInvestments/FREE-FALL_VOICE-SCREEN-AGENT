"""Lets the live Python app play invented pieces on the stage of crates/theatre, and writes down everything that it does there:

    python -B migration/play.py ROOT theatre.dll hands > migration/fixtures/plays-hands.json

ROOT is the folder of the Python app. Nothing real is touched: windows, keys, the pointer, pictures and the clock all belong to the stage. The Rust
tests play the same pieces on the same stage and have to do the same.
"""

import ctypes
import importlib
import json
import os
import re
import shutil
import sys
import tempfile
import time
import traceback
from pathlib import Path
from types import SimpleNamespace

ROOT, DLL, NAME = sys.argv[1:4]
sys.path[:0] = [ROOT, str(Path(__file__).resolve().parent)]
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
paper = sys.stdout  # the task process of the Python app takes the usual one for itself

door = ctypes.CDLL(str(Path(DLL).resolve()))
door.theatre_ask.argtypes, door.theatre_ask.restype = [ctypes.c_char_p], ctypes.c_void_p
door.theatre_free.argtypes, door.theatre_free.restype = [ctypes.c_void_p], None
door.theatre_dots.argtypes = [ctypes.c_int] * 8 + [ctypes.c_void_p]
door.theatre_dots.restype = ctypes.c_bool
door.theatre_read.argtypes, door.theatre_read.restype = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int], ctypes.c_void_p


def plain(value):
    return vars(value) if hasattr(value, "hwnd") else str(value)


class Endless(BaseException):
    """A piece that was made at random never comes to its end."""


asked, real_clock = SimpleNamespace(until=0.0), time.perf_counter


def stage(name, *args):
    if asked.until and real_clock() > asked.until:
        raise Endless
    raw = door.theatre_ask(json.dumps([name, list(args)], default=plain).encode("utf-8"))
    try:
        value = json.loads(ctypes.string_at(raw).decode("utf-8"))
    finally:
        door.theatre_free(raw)
    if isinstance(value, dict) and set(value) == {"unseen"}:
        raise OSError(value["unseen"])
    return value


# ---- the clock

voice = SimpleNamespace(heard=lambda words: None)


def sleep(seconds=0.0):
    stage("sleep", seconds)
    for words in stage("voice"):
        voice.heard(words)


time.monotonic = time.perf_counter = lambda: stage("now")
time.time = lambda: 1_800_000_000 + stage("now")
time.sleep = sleep

# ---- Windows

from ffdrive import winutil as wu  # noqa: E402


def window(told):
    return told and wu.Window(told["hwnd"], told["title"], told["cls"], told["pid"], told["exe"], tuple(told["rect"]))


class Function:
    """Something that Python calls, and gives its types to."""

    def __init__(self, act):
        self.act = act

    def __call__(self, *args):
        return self.act(*args)


BUTTONS = {
    2: ("Left", False),
    4: ("Left", True),
    8: ("Right", False),
    16: ("Right", True),
    32: ("Middle", False),
    64: ("Middle", True),
}


def sent(count, array, size):
    events = []
    for one in array[:count]:
        if one.type == wu.INPUT_KEYBOARD:
            key, flags = one.ki, one.ki.dwFlags
            assert key.dwExtraInfo == wu.OUR_TAG
            events.append(
                ["letter", key.wScan, bool(flags & 2)] if flags & 4 else ["key", key.wVk, bool(flags & 2), bool(flags & 1)]
            )
            continue
        mouse, flags = one.mi, one.mi.dwFlags
        assert mouse.dwExtraInfo == wu.OUR_TAG
        if flags & 0x8000:
            events.append(["move", mouse.dx, mouse.dy])
        elif flags in (0x0800, 0x1000):
            turned = ctypes.c_int32(mouse.mouseData).value // 120
            events.append(["wheel", turned if flags == 0x1000 else -turned, flags == 0x1000])
        else:
            events.append(["button", *BUTTONS[flags]])
    return count if stage("send", events) else 0


def hwnd_of(told):
    return told["hwnd"] if told else 0


def state(name):
    return Function(lambda hwnd: int(bool(hwnd) and stage("state", int(hwnd))[name]))


wu.user32 = SimpleNamespace(
    SendInput=Function(sent),
    GetForegroundWindow=Function(lambda: stage("front")),
    GetAncestor=Function(lambda hwnd, how: stage("root_owner", hwnd) if how == 3 else hwnd),
    IsWindow=state("exists"),
    IsWindowVisible=state("visible"),
    IsIconic=state("minimised"),
    IsZoomed=state("maximised"),
    IsHungAppWindow=Function(lambda hwnd: stage("hangs", hwnd)),
    PostMessageW=Function(lambda hwnd, what, *_: stage("close", hwnd)),
    ShowWindow=Function(lambda hwnd, how: stage("show", hwnd, how)),
    ShowWindowAsync=Function(lambda hwnd, how: stage("show", hwnd, how)),
    SetForegroundWindow=Function(lambda hwnd: stage("raise", hwnd)),
    BringWindowToTop=Function(lambda hwnd: None),
    SwitchToThisWindow=Function(lambda hwnd, on: None),
    AttachThreadInput=Function(lambda *_: None),
    SetWindowPos=Function(lambda hwnd, _, x, y, w, h, flags: stage("place", hwnd, x, y, None if flags & 1 else (w, h))),
    GetAsyncKeyState=Function(lambda code: 0x8000 if stage("held", code) else 0),
    GetKeyState=Function(lambda code: 0),
    GetWindow=Function(lambda hwnd, how: stage("asks_in", hwnd)),
    GetWindowThreadProcessId=Function(lambda hwnd, _: 1),
    GetKeyboardLayout=Function(lambda thread: 0),
    VkKeyScanExW=Function(lambda letter, layout: (found := stage("key_of", letter)) and found[0] | found[1] << 8 or -1),
    MapVirtualKeyW=Function(lambda code, how: 0),
    FindWindowW=Function(lambda kind, _: hwnd_of(stage("shell", kind))),
    FindWindowExW=Function(lambda hwnd, *_: hwnd_of(stage("inner", hwnd))),
    GetDesktopWindow=Function(lambda: 0),
    WindowFromPoint=Function(lambda point: hwnd_of(stage("window_at", point.x, point.y))),
    LockWorkStation=Function(lambda: stage("lock")),
    GetSystemMetrics=Function(lambda n: stage("room")[2 + n]),
)


def info(hwnd):
    """Also the part of a Windows app inside of its frame."""
    if not hwnd:
        return None
    if told := stage("info", int(hwnd)):
        return window(told)
    for one in stage("top_windows"):
        if (inner := stage("inner", one["hwnd"])) and inner["hwnd"] == hwnd:
            return window(inner)
    return None


def dots(rect, size, kind, own=0):
    left, top, right, bottom = map(int, rect)
    out = ctypes.create_string_buffer(size[0] * size[1] * 4)
    if not door.theatre_dots(left, top, right, bottom, *size, own, kind, out):
        raise OSError("the screen could not be copied")
    return out


def shell_open(target, args=None):
    return not wu.cancelled() and stage("open", target, args or "")


def taskbar():
    bar, edge, hides = stage("taskbar")
    return window(bar), edge, hides


for name, act in dict(
    info=info,
    _text=lambda hwnd: (stage("info", int(hwnd)) or dict(title=""))["title"],
    _class=lambda hwnd: (stage("info", int(hwnd)) or dict(cls=""))["cls"],
    pid_of=lambda hwnd: (stage("info", int(hwnd)) or dict(pid=0))["pid"],
    window_rect=lambda hwnd: tuple(stage("info", int(hwnd))["rect"]),
    _cloaked=lambda hwnd: stage("state", int(hwnd))["cloaked"],
    is_elevated=lambda pid: stage("elevated", pid),
    top_windows=lambda: [window(one) for one in stage("top_windows")],
    foreground=lambda: window(stage("info", stage("front"))),
    virtual_screen=lambda: tuple(stage("room")),
    cursor=lambda: tuple(stage("cursor")),
    taskbar=taskbar,
    dialog_folder=lambda front: stage("dialog_folder", front),
    popups=lambda front: [window(one) for one in stage("popups", front)],
    product=lambda pid: stage("product", pid),
    is_tool=lambda hwnd: stage("is_tool", hwnd),
    is_float=lambda win: bool(win) and stage("is_float", win),
    floats=lambda front, own=0: [window(one) for one in stage("floats", front, own)] if front else [],
    bare_frame=lambda win: stage("bare_frame", win.hwnd),
    put_at=lambda win, x, y: stage("place", win.hwnd, int(x), int(y), None),
    part_of=lambda under, front: bool(under) and stage("part_of", under, front),
    monitor_rect_for=lambda hwnd: tuple(stage("screen")),
    window_at=lambda x, y: window(stage("window_at", int(x), int(y))),
    input_desktop=lambda: "Winlogon" if stage("shut_out") else "Default",
    shell_over=lambda: stage("shell_over"),
    shell_open=shell_open,
    answers=lambda hwnd, ms=300: stage("answers", hwnd),
    folder=lambda win: bool(win) and stage("folder", win),
    shrunk=lambda rect, size: dots(rect, size, 0),
).items():
    assert hasattr(wu, name), name
    setattr(wu, name, act)

from PIL import Image  # noqa: E402

from ffdrive import browser_actions, launcher, media, nowplaying, parity, steps, uia, window_actions  # noqa: E402


# ---- what is in a window
def rows(win, limit=6000, states=False):
    return [dict(row, rect=tuple(row["rect"])) for row in stage("rows", win, states)]


def at(win, x, y):
    found = stage("at", win, x, y)
    return found and dict(found, rect=tuple(found["rect"]))


def console(win):
    found = stage("console", win)
    return found and (tuple(found[0]), found[1])


def close_tabs(win, gone, guard):
    count = 0
    for title in [one[0] for one in stage("tabs", win) if gone(one[0])]:
        guard()
        count += stage("close_tabs", win, [title])
    return count


def focus_info(win):
    if stage("focus_name", win)[0] == "secret":
        return "protected"
    return (stage("focused_text", win) or [None])[0]


for name, act in dict(
    on_screen=rows,
    links=lambda win, limit=0: [tuple(one) for one in stage("links", win)],
    names=lambda win, kind: stage("names", win, kind),
    press=lambda win, kind, title, rect: stage("press", win, kind, title, rect),
    follow=lambda win, title, rect: stage("press", win, 50005, title, rect),
    into_view=lambda win, kind, title, rect: stage("into_view", win, kind, title, rect),
    at=at,
    text=lambda win, limit=20000: stage("page_text", win, limit),
    console=console,
    focused_text=lambda win: (found := stage("focused_text", win)) and tuple(found),
    focus_name=lambda win: tuple(stage("focus_name", win)),
    focus_info=focus_info,
    mark=lambda win, words: stage("mark", win, words),
    reveal=lambda win, words: stage("reveal", win, words),
    masks=lambda win: [tuple(one) for one in stage("masks", win)],
    sealed=lambda win: [dict(one, rect=tuple(one["rect"])) for one in stage("sealed", win)],
    close_tabs=close_tabs,
).items():
    assert hasattr(uia, name), name
    setattr(uia, name, act)


def scan(win, timeout=0):
    out = []
    for row in rows(win, states=True):
        name, kind = row["title"], row["kind"]
        if kind in (50021, 50004, 50003, 50033) and (
            m := re.fullmatch(r"(?:address|location|path)(?: bar)?\s*:\s*(.+)", name, re.I)
        ):
            row["location"] = m[1]
        elif kind == 50004 and re.fullmatch(r"(?:address(?: and search)? bar|address|location|path)", name, re.I):
            row["location"] = row["value"] or ""
        out.append(row)
    return out


def image(self, region):
    if stage("shut_out"):
        raise OSError("Secure desktop")
    stage("takes", 0.02)
    size = region[2] - region[0], region[3] - region[1]
    self.fields = [tuple(one) for one in stage("covered", region, self.ui_pid, self.sign_in)]
    return Image.frombuffer("RGB", size, dots(region, size, 2 if self.sign_in else 1, self.ui_pid), "raw", "BGRX", 0, 1).copy()


parity.scan, parity.Capture.image = scan, image


def tabs(win):
    return [(re.split(r" - Memory usage", t, flags=re.I)[0], tuple(rect), on) for t, rect, on, _ in stage("tabs", win)]


def select_site(win, tab, guard):
    guard()
    return stage("choose_tab", win, tab[0], tab[1], tab[3], True)


def select_tab(self, win, target, guard):
    guard()
    if not stage("choose_tab", win, target[0], target[1], "", False):
        return False
    return window_actions._wait(lambda: any(t[2] and t[0] == target[0] for t in tabs(win)), 1.2, 0.08)


def scroll(win, way, amount, guard=lambda: None):
    guard()
    return tuple(stage("scroll", win, way, amount))


def insert(win, text):
    if wu.cancelled():
        from ffdrive.router import _Stopped

        raise _Stopped()
    return stage("insert", win, text)


browser_actions.tabs, browser_actions.select_site = tabs, select_site
browser_actions.site_tabs = lambda win: [(t, tuple(rect), on, host) for t, rect, on, host in stage("tabs", win)]
media.address = lambda win, focused=False: stage("address", win, focused)
window_actions.Runner.select_tab, window_actions._uia_scroll = select_tab, scroll
nowplaying.sessions, nowplaying.control = lambda: stage("playing"), lambda action, seconds=0: stage("player", action)
steps.volume, steps.loud, steps.insert = lambda change: stage("volume", change), lambda: stage("loud"), insert

from ffdrive import agent, bench, eyes, ground, habits, memory, names, reading, reflex  # noqa: E402

bench.load = lambda: None
window_actions._grab = eyes.glance
ctypes.windll.user32.LockWorkStation = lambda: stage("lock")
if NAME != "fast":
    habits.load, habits.save = lambda: [], lambda kept: None

# With the setting “ask first” the live app breaks off here: `words` has two meanings there. This is what was meant
last_words = eyes.Eyes.words
eyes.Eyes.words = lambda self, *asked: agent.Agent.words(self, *asked) if asked else last_words(self)


class Lens:
    """The window as it is now. A monitor shows sixty pictures in a second, and Windows gives out each of them once."""

    def __init__(self, rect):
        self.rect, self.wide, self.high = rect, rect[2] - rect[0], rect[3] - rect[1]

    def grab(self, keep=()):
        import numpy as np

        sleep(1 / 60)
        return np.frombuffer(dots(self.rect, (self.wide, self.high), 0), np.uint8).reshape(self.high, self.wide, 4)

    def close(self):
        pass


reflex.Screen, reflex.able = Lens, lambda: True


def written_in(picture):
    """The words that the stage has painted there, and where."""
    import numpy as np

    picture = np.ascontiguousarray(picture)
    raw = door.theatre_read(picture.ctypes.data, picture.shape[1], picture.shape[0])
    try:
        return [(text, tuple(place)) for text, place in json.loads(ctypes.string_at(raw).decode("utf-8"))]
    finally:
        door.theatre_free(raw)


def numbers(text, digits):
    return "".join(one for one in text if one in "0123456789.,-+%:/ ") if digits else text


reading.texts = lambda picture, digits=False: [(numbers(text, digits), place, 1.0) for text, place in written_in(picture) if numbers(text, digits)]
reading.lines = lambda pictures, digits=False: [(numbers(" ".join(text for text, _ in written_in(one)), digits), 1.0) for one in pictures]

# ---- the last picture for the model, before it is packed
packed = Image.Image.save


def save(self, target, format=None, **more):
    if format == "JPEG":
        voice.picture = self.copy()
    return packed(self, target, format=format, **more)


Image.Image.save = save


class Now:
    """A thread that does its work at once."""

    def __init__(self, target, daemon=True, args=()):
        self.act = lambda: target(*args)

    def start(self):
        self.act()


eyes.threading = SimpleNamespace(Thread=Now)

# ---- one piece


def written(value):
    """As it is written down: numbers of a clock are none of it."""
    if isinstance(value, dict):
        return {str(k): written(v) for k, v in value.items() if k not in ("ms", "mono", "t")}
    if isinstance(value, (list, tuple)):
        return [written(one) for one in value]
    if isinstance(value, float):
        return round(value, 4)
    return value if isinstance(value, (str, int, bool)) or value is None else str(value)


def begin(piece):
    """The stage as this piece wants it, and an app that has just been started."""
    stage("begin", piece)
    apps = dict(map(tuple, piece.get("apps", ())))
    launcher._start_apps = {k: v for k, v in apps.items() if not launcher.DENY_APPS.search(k)}
    launcher._closed_apps.clear()
    launcher._closed_apps.update({k: v for k, v in apps.items() if launcher.DENY_APPS.search(k)})
    launcher._allowed.clear()
    wu.PERMITTED.clear()
    eyes.READY = eyes.STARTED = ground.flight = None
    now = SimpleNamespace(stopped=False)
    wu.cancelled = lambda: now.stopped

    def heard(words):
        if words == "stop":
            now.stopped = True

    voice.heard, voice.picture = heard, None
    folder = Path(tempfile.gettempdir()) / f"xenode-plays-{os.getpid()}"
    if NAME == "fast":
        os.environ["FFBENCH_HABITS"] = str(folder / "habits.json")
    shutil.rmtree(folder, ignore_errors=True)
    memory.FOLDER, memory.FILE, memory.WORDS = folder, folder / "memory.json", folder / "words.txt"

    def emit(ev, **more):
        if ev in ("phase", "operation"):
            return  # read by nobody, and the new app does not send them
        if ev == "target" and "label" in more:
            more = dict(x=more["x"], y=more["y"], verb="click")  # it is told in two ways there, and only in one here
        stage("write", ["emit", ev, written(more)])

    now.emit = emit
    now.stop = lambda: now.stopped
    now.own = piece.get("own", 0)
    return now


def flight(now):
    def shown(x, y, verb):
        now.emit("target", x=x, y=y, verb=verb)
        return True

    return shown


class Reached:
    """Which lines of some modules the pieces never reach: with PLAY_LINES="eyes agent" that is told at the end."""

    def __init__(self, names):
        self.files = {str(Path(ROOT) / f"ffdrive/{name}.py").replace("/", "\\").casefold(): name for name in names.split()}
        self.seen = {name: set() for name in self.files.values()}
        if self.files:
            watch = sys.monitoring
            watch.use_tool_id(watch.COVERAGE_ID, "plays")
            watch.register_callback(watch.COVERAGE_ID, watch.events.LINE, self.line)
            watch.set_events(watch.COVERAGE_ID, watch.events.LINE)

    def named(self, code):
        return self.files.get(str(Path(code.co_filename)).casefold())

    def line(self, code, number):
        if name := self.named(code):
            self.seen[name].add(number)
        return sys.monitoring.DISABLE

    def told(self):
        for path, name in self.files.items():
            source = Path(path).read_text("utf-8")
            all_, codes = set(), [compile(source, path, "exec")]
            while codes:
                code = codes.pop()
                all_ |= {line for _, _, line in code.co_lines() if line}
                codes += [one for one in code.co_consts if hasattr(one, "co_lines")]
            left = sorted(all_ - self.seen[name])
            print(f"## {name}: {len(all_) - len(left)} of {len(all_)} lines", file=sys.stderr)
            for number in left:
                print(f"{name}:{number}: {source.splitlines()[number - 1].strip()[:120]}", file=sys.stderr)


if __name__ == "__main__":
    if "CHANCE" in os.environ:
        import faulthandler

        faulthandler.enable()
    reached = Reached(os.environ.get("PLAY_LINES", ""))
    plays = importlib.import_module("plays." + NAME)
    out, only = [], os.environ.get("PLAY_ONLY", "").split("|")  # only pieces with one of these in their title
    for title, piece, act, args in plays.all():
        if not any(words in title for words in only):
            continue
        now = begin(piece)
        problem, asked.until = None, real_clock() + 12.0 if "CHANCE" in os.environ else 0.0
        if asked.until:
            faulthandler.dump_traceback_later(40, exit=True)  # it does not even ask the stage any more
        try:
            result = getattr(plays, "do_" + act)(sys.modules[__name__], now, **args)
        except Endless as why:
            asked.until = 0.0
            print(title, "## endless:", *(f"{one.name}:{one.lineno}" for one in traceback.extract_tb(why.__traceback__)[1:]), file=sys.stderr)
            continue
        except Exception as why:
            result, problem = None, f"{type(why).__name__}: {why}"
            if type(why).__name__ not in ("_Unexpected", "_Stopped", "RuntimeError", "Asked", "Stop", "Heard", "OSError"):
                if "CHANCE" not in os.environ:
                    raise
                print(title, "## Python breaks off:", problem, traceback.extract_tb(why.__traceback__)[-1], file=sys.stderr)
                continue  # nobody knows what would be right there
        out.append(
            dict(title=title, piece=piece, act=act, args=args, log=stage("log"), result=written(result), problem=problem)
        )
        print(title, "->", json.dumps(written(result), ensure_ascii=False)[:150], problem or "", file=sys.stderr)
    print("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in out) + "\n]", file=paper)
    reached.told()
