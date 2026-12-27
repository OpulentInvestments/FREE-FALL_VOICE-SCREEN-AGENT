"""Whole conversations with the desk of the live Python app: what is said or typed, what a task process tells, and what comes of it. The clock and
every timer belong to this script, so an hour goes by in a moment.

    python -B migration/talks.py ROOT PACKAGES plan > migration/fixtures/talks-plan.json

ROOT is the folder of the Python app, PACKAGES that of its packages, and `plan` a file in migration/talking. Needs PySide6. No window appears, no task
process is started, and nobody is asked anything. The Rust desk has the same conversations and has to end in the same state after each step.
"""

import ast
import dataclasses
import functools
import importlib
import json
import os
import re
import shutil
import sys
import tempfile
import traceback
from pathlib import Path
from types import SimpleNamespace as NS

os.environ["QT_QPA_PLATFORM"] = "offscreen"
for name in list(os.environ):
    if name.startswith("FREEFALL_"):
        del os.environ[name]
ROOT, PACKAGES, NAME = sys.argv[1:4]
sys.path[:0] = [ROOT, str(Path(__file__).resolve().parent)]
sys.path.append(PACKAGES)
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
paper = sys.stdout

import time  # noqa: E402

# ---- the clock

clock = NS(now=1000.0, timers=[], count=0)
time.monotonic = lambda: clock.now


class Signal:
    def __init__(self):
        self.all = []

    def connect(self, act):
        self.all.append(act)

    def emit(self):
        for act in list(self.all):
            act()


class Timer:
    """In the place of QTimer. What paints many times in a second never fires: nothing is painted here."""

    def __init__(self, parent=None, interval=0, singleShot=False, timeout=None, timerType=None):
        self.ms, self.once, self.paints = interval, singleShot, timerType is not None
        self.timeout, self.at = Signal(), None
        if timeout:
            self.timeout.connect(timeout)

    def start(self, ms=None):
        self.ms = self.ms if ms is None else ms
        clock.count += 1
        self.at, self.n = clock.now + self.ms / 1000, clock.count
        if self not in clock.timers and not self.paints:
            clock.timers.append(self)

    def stop(self):
        self.at = None
        if self in clock.timers:
            clock.timers.remove(self)

    def isActive(self):
        return self.at is not None

    def setInterval(self, ms):
        self.ms = ms

    def interval(self):
        return self.ms

    @staticmethod
    def singleShot(ms, *act):
        one = Timer(interval=ms, singleShot=True, timeout=act[-1])
        one.start()


LATE = 1e-7  # no clock wakes anybody too early


def wait(seconds):
    end = clock.now + seconds
    while True:
        due = [one for one in clock.timers if one.at <= end + 1e-6]
        if not due:
            break
        one = min(due, key=lambda one: (one.at, one.n))
        clock.now = max(clock.now, one.at + (LATE if one.ms else 0))
        at = one.at
        one.stop()
        if not one.once:
            one.start()
            one.at = at + one.ms / 1000
        one.timeout.emit()
    clock.now = max(clock.now, end)


# ---- the desk, with everything outside of it invented

from PySide6.QtCore import QEvent, Qt  # noqa: E402
from PySide6.QtGui import QFocusEvent, QKeyEvent  # noqa: E402
from PySide6.QtWidgets import QApplication, QSystemTrayIcon  # noqa: E402

app = QApplication([])
from ffdesk import account, caption, codex, common, continuous, desk, dictation, field, journal, overlay, own, plan, private, reach, runtime, settings, setup, signin, spoken, status  # noqa: E402, F401
from ffdesk import theme as themes  # noqa: E402
from ffdrive import called, dictate, indic_ear, launcher, media, memory, names, nowplaying, steps, switching, uia, vault, winutil  # noqa: E402
import talking  # noqa: E402

for module in list(sys.modules.values()):
    if getattr(module, "__name__", "").startswith("ffdesk.") and hasattr(module, "QTimer"):
        module.QTimer = Timer
# No Codex app is started for a conversation, and nobody looks into the Start menu of the user
codex.find = lambda *a: None
codex.Agent.warm = lambda self: None
launcher.start_apps = lambda *a, **k: {}
themes.preferences = lambda: (False, False, True, False)
caption.protect = overlay.protect = status.protect = lambda window: None
runtime.load_settings = lambda: dict(runtime.DEFAULTS, **dict(cloud_provider="local", cloud_models=dict(local="model-1"), cloud_endpoints=dict(local="http://127.0.0.1:9/v1"), local_direct_tasks=True, onboarded=True, called="Ada", ear_server="sarvam"))
assert "nobody" in str(memory.FOLDER), "the memory of the user is not for tests"
launcher.known_apps = launcher.start_apps = lambda *a, **k: {}  # never those of the user
launcher.resolve_app = lambda name, real=launcher.resolve_app: real(name)
switching.clear = switching.away = lambda *a: None
now = NS(events=[], playing=[], rows=[], volume=40, spoken="", window=None, elevated=False, locks=False, talk={}, order=None, words=[], told=[], editor=None)
winutil.foreground = winutil.info = lambda *a: now.window
winutil.is_elevated = lambda pid: now.elevated


# ---- windows with something in them, for conversations with `desk`


def windows():
    return (now.talk.get("desk") or {}).get("windows")


def real_window(one):
    return one and winutil.Window(one["hwnd"], one["title"], one["cls"], one["pid"], one["exe"], tuple(one["rect"]))


def known(hwnd):
    return next((one for one in windows() if one["hwnd"] == hwnd), None)


def at(x, y):
    return real_window(next((one for one in windows() if one["rect"][0] <= x < one["rect"][2] and one["rect"][1] <= y < one["rect"][3]), None))


def in_talk(place, name, invented):
    """This function of the app asks the invented windows when a conversation has some."""
    real = getattr(place, name)
    setattr(place, name, lambda *args, **more: real(*args, **more) if windows() is None else invented(*args, **more))


for name, invented in dict(
    foreground=lambda: real_window(known(now.front)), info=lambda hwnd=0: real_window(known(hwnd)), window_at=at, virtual_screen=lambda: (0, 0, 1920, 1080), cursor=lambda: (960, 540),
    popups=lambda win: [real_window(one) for one in windows() if one.get("owner") == win.hwnd and one["pid"] == win.pid], is_elevated=lambda pid: any(one["pid"] == pid and one.get("elevated") for one in windows()),
    window_rect=lambda hwnd: tuple(known(hwnd)["rect"]) if known(hwnd) else None,
).items():  # fmt: skip
    in_talk(winutil, name, invented)
in_talk(uia, "on_screen", lambda win: [dict(row, rect=tuple(row["rect"])) for row in known(win.hwnd)["rows"]])
in_talk(reach, "monitors", lambda: [((0, 0, 1920, 1080), 1.0, app.primaryScreen())])
in_talk(reach, "taskbar", lambda: real_window(next((one for one in windows() if one["cls"] == "Shell_TrayWnd"), None)))
in_talk(reach, "on_view", lambda hwnd: known(hwnd) is not None)
reach.time = NS(monotonic=time.monotonic, sleep=lambda seconds: None)


def reached(r):
    """What lies over the screen, and what it is for."""
    boards = [dict(area=list(b.area), field=list(b.field) if b.field else None, small=bool(b.field and b.small), mark=list(b.mark) if b.mark else None, tags=[[tag.text, list(tag.rect)] for tag in b.tags]) for b in r.boards]
    return dict(on=r.on, boards=boards, held=list(r.held), looks=r.looking)


real32 = runtime.user32
runtime.user32 = NS(
    IsWindow=lambda h: 1, IsIconic=lambda h: 0, GetForegroundWindow=lambda: 42, SetForegroundWindow=lambda h: 1, GetWindowThreadProcessId=lambda *a: 1, RegisterHotKey=lambda *a: 1,
    UnregisterHotKey=lambda *a: 1,
)  # fmt: skip
desk.user32 = runtime.user32
runtime.record_lost_result = lambda *a, **k: None
real_front = plan.front_window
plan.front_window = lambda own: now.window if windows() is None else next((real_window(one) for one in windows() if not one.get("popup")), None)
plan.zone, plan.country = lambda: "Z", lambda: "IN"
plan.reading.able = lambda: True
real_strftime = time.strftime
plan.time = NS(monotonic=time.monotonic, sleep=lambda s: None, strftime=lambda form, *a: "Time: Friday 25 December 2026, 10:00" if form.startswith("Time:") else real_strftime(form, *a), localtime=time.localtime)
real_usable = names.usable
names.usable = lambda *args, **more: (lambda *a: True)(*args, **more) if windows() is None else real_usable(*args, **more)
real_visible = names.visible
names.visible = lambda win: now.rows if windows() is None else real_visible(win)
nowplaying.sessions = lambda: now.playing


def control(action):
    if action == "what":
        known = [one for one in now.playing if one["title"] and one["state"] in ("Playing", "Paused")]
        one = next((one for one in known if one["state"] == "Playing"), known[0] if known else None)
        by = f" by {one['artist']}" if one and one["artist"] else ""
        return f"{one['title']}{by} is {one['state'].lower()}." if one else "Nothing is playing."
    now.events.append(["player", action])
    if not now.playing:
        raise OSError("Nothing is playing.")
    now.playing[0]["state"] = "Paused" if action == "pause" else "Playing"
    return dict(play="Playing.", pause="Paused.", next="Next one.").get(action, "Previous one.")


def volume(change):
    now.events.append(["volume", change])
    if change == "mute":
        return "Sound off."
    now.volume += dict(up=10, down=-10).get(change, 0)
    if change.isdigit():
        now.volume = int(change)
    return f"Volume {now.volume} percent."


media.control, steps.volume = control, volume
steps.loud = lambda: any(one["state"] == "Playing" for one in now.playing)
settings.startup = lambda on: setattr(now, "starts", on)  # nothing is changed in the Windows of the user
setup.signin.start = lambda: "on" if now.starts else "off"


# ---- the writing half of dictation works for real, in the small editor of the Python tests


def editor():
    tree = ast.parse((Path(ROOT) / "tests/benchmark/test_dictation.py").read_text("utf-8"))
    space = dict(SimpleNamespace=NS, dictate=dictate)
    exec(compile(ast.Module([one for one in tree.body if isinstance(one, ast.ClassDef) and one.name == "Field"], []), "editor", "exec"), space)
    return space["Field"]


def no_keys(*args):
    raise RuntimeError("nothing real is touched here")


Editor, moment = editor(), NS(at=0.0)
dictate.time = NS(monotonic=lambda: moment.at, sleep=lambda seconds: setattr(moment, "at", moment.at + max(seconds, 0.01)))
dictate.place = lambda win, **how: now.editor.place(win, **how)
dictate.choose = lambda *args: now.editor.choose(*args)
dictate.Hands.front, dictate.Hands.put = lambda hands: now.window, lambda hands, *args: now.editor.put(*args)
dictate.Hands.tap = lambda hands, *args, **how: now.editor.tap(*args, **how)
dictate.Hands.word = lambda hands, name: now.words.pop(0) if now.words else None
winutil._send, winutil.release_modifiers = no_keys, lambda: None


def click(*args, **how):
    """The field that is looked for is found, or not."""
    if not now.talk.get("finds"):
        return None
    now.editor.kind = "field"
    return dict(status="done", summary="")


def works(how=None):
    """What the task process tells about the step that it was given: a list of events."""
    if how == "taken":
        return [dict(ev="log", msg="you took over (mouse down): stopping"), dict(ev="result", status="stopped", summary="Stopped.")]
    if how == "escape":
        return [dict(ev="log", msg="Esc twice: stopping"), dict(ev="result", status="stopped", summary="Stopped.")]
    if how:
        return [dict(ev="result", **how)]
    order = dict(now.order or {})
    if order.get("kind") not in ("dictate", "edit"):
        return [dict(ev="result", status="done", summary="It is done.")]
    real, names.click = names.click, click
    try:
        out = dictate.Hands(lambda ev, **more: None, lambda: False).run(order.pop("kind"), order.pop("arg"), **order)
    finally:
        names.click = real
    out.pop("ms")
    return [dict(ev="result", **out)]


runtime.release_input = lambda: now.events.append(["let go"])


class Voice(spoken.Spoken):
    """The real one, with a loudspeaker that nobody hears."""

    def start(self):
        if self.on and not self.voice:
            self.voice = 1

    def stop(self):
        self.hush()
        self.voice = None

    def _call(self, place, types, *values):
        if place == spoken.SPEAK and values[0]:
            now.events.append(["voice", values[0]])
        return 0


# ---- the ear, for conversations with `ear=True`: the real listener, with an invented microphone, ear process and voice

from ffdesk import signin, spoken  # noqa: E402
from ffdrive import indic_ear  # noqa: E402


class Talker(spoken.Spoken):
    """The voice of the Python app. Nothing is heard: `speaks` stands until a step says that it has finished."""

    speaks = False

    def start(self):
        if self.on and not self.voice:
            self.voice = 1
            self.tune()

    def _call(self, place, types, *values):
        if place == spoken.SPEAK:
            self.speaks = bool(values[0])
            now.events.append(["voice", values[0]] if values[0] else ["hush"])
        return int(self.speaks) if place == spoken.WAIT else 0

    def stop(self):
        self.hush()
        self.voice = None


class Mic:
    """An invented microphone. `now.mic`: what it gives."""

    clean = True

    def __init__(self):
        if now.mic.broken:
            raise OSError("no microphone")
        now.mic.open = True

    @property
    def silent(self):
        return now.mic.silent

    @property
    def cleaning(self):
        return now.mic.cleaning

    def read(self, last=False):
        if now.mic.broken:
            raise OSError("no microphone")
        return b"" if now.mic.level is None else now.mic.level.to_bytes(2, "little", signed=True) * 1600

    def close(self):
        now.mic.open = False


class Process:
    """An ear process that only writes down how it is treated."""

    NotRunning, Running, FailedToStart = 0, 2, 0

    def __init__(self, parent=None):
        self.lines, self.runs = [], False

    def state(self):
        return self.Running if self.runs else self.NotRunning

    def canReadLine(self):
        return bool(self.lines)

    def readLine(self):
        return self.lines.pop(0)

    def bytesToWrite(self):
        return continuous.KEEP + 1 if now.full else 0

    def write(self, sound):
        now.sent += len(sound)
        return len(sound)

    def kill(self):
        if self.runs:
            now.events.append(["ear ends"])
        self.runs = False

    closeWriteChannel = deleteLater = lambda self: None

    def waitForFinished(self, ms):
        return True


def open_ear(self, proc):
    self.paced = self.pace()
    if now.deaf:
        return self.closed(proc)
    told = self.how()[1:]
    for name in ("--asked", "--words", "--here", "--own"):
        if name in told:
            told[told.index(name) + 1] = name[2:]
    now.events.append(["ear", told])
    proc.runs = True
    self.running(proc)


continuous.Microphone, continuous.QProcess, continuous.Continuous.open = Mic, Process, open_ear
continuous.stay_awake = lambda on: now.events.append(["awake", on]) if now.hears else None
winutil.input_desktop, signin.prompted = lambda: "Winlogon" if now.locks else now.desktop, lambda: now.prompted
indic_ear.there = lambda: now.model
real_spell, real_meant = continuous.Continuous.spell, continuous.Continuous.meant


def spell(self):
    before = self.shown
    real_spell(self)
    if self.shown != before and now.hears:
        now.events.append(["signs", *self.shown])


def meant(self, ok=True):
    real_meant(self, ok)
    if ok and now.hears:
        now.events.append(["owned"])


continuous.Continuous.spell, continuous.Continuous.meant = spell, meant
real_date = time.strftime
time.strftime = lambda form, *a: {"%Y-%m-%d": "2026-12-27", "%Y-%m": "2026-12"}.get(form) or real_date(form, *a)


def tell_ear(d, step):
    """What the ear and the microphone do. False: it is something else."""
    what, *args = step
    v = d.listener
    if what == "ear":
        v.proc.lines.append(json.dumps(args[0]).encode() + b"\n")
        v.receive(v.proc)
    elif what == "waiting ear":  # the one that is loaded, and has no turn yet
        v.spare.lines.append(json.dumps(args[0]).encode() + b"\n")
    elif what == "garbled":
        v.proc.lines += [b"nonsense\n"] * args[0]
        v.receive(v.proc)
    elif what == "ear dies":
        v.proc.runs = False
        v.closed(v.proc)
    elif what == "waiting ear dies":
        v.spare.runs = False
        v.closed(v.spare)
    elif what == "toggle":
        d.toggle_microphone()
    elif what == "switch":  # as the welcome does it
        v.toggle()
    elif what == "keep":
        v.keep = True
        v.prepare()
    elif what == "again":
        v.again()
    elif what == "world":
        for name, value in args[0].items():
            setattr(now.mic if hasattr(now.mic, name) else now, name, value)
    elif what == "speaks":
        v.voice.speaks = args[0]
    elif what == "first":
        d.setup.on = args[0]
    elif what == "asked":
        d.plan.asked = args[0]
    elif what == "closes":
        d.closing = True
        v.shut()
    else:
        return False
    return True


def with_ear(state):
    return lambda d: {**state(d), **({f"ear.{name}": value for name, value in ear_state(d).items()} if now.hears else {})}


def ear_state(d):
    v = d.listener
    return dict(
        kept=len(v.sound), sent=now.sent,
        active=v.active, wanted=v.wanted, asleep=v.asleep, resting=v.resting, muted=v.muted, up=v.up, state=v.state, slow=v.slow, lost=bool(v.lost), away=bool(v.away),
        failures=getattr(v, "failures", 0), strangers=v.strangers, echoes=v.echoes, clean=v.clean, late=v.late, unheard=len(v.unheard), told=bool(v.unheard_told),
        talks=v.talking, writes=v.writing, tip=d.tray.toolTip(), mic=now.mic.open, filters=v.mic.clean if v.mic else None, waits=bool(v.spare), took=v.took,
        rest=v.voice.rest, said=len(v.voice.said), speech=(d.s.get("cloud_usage") or {}).get("daily", {}).get("speech"), rest_told=d.s.get("rest_told", 0), limit_told=d.s.get("limit_told", ""),
    )  # fmt: skip


class Overlay:
    """What is drawn was compared elsewhere."""

    def __init__(self, d):
        self.d, self.drawn = d, []

    def told(self):
        lent = self.d.handsfree.panel.lend(only_look=True)
        return [dict(name=name) for name in self.drawn] + ([dict(name="answer")] if lent else [])

    def home_(self):
        return [0, 0]

    def wipe(self):
        self.drawn.clear()
        self.d.handsfree.panel.clear()

    def ink(self, e):
        self.drawn.append(e.get("name"))

    def __getattr__(self, name):
        return lambda *a, **k: None


class Host:
    """A task process that only writes down what it is told."""

    count = 0

    def __init__(self):
        self.over, self.reported, self.stdin, self.stdout, self.stderr = False, False, self, (), ()
        Host.count += 1
        self.pid, self.orders = Host.count, NS(put=self.put)

    def put(self, line):
        if "args" in line:
            return
        kind = "spare" if "cmd" not in line else "send"
        line = {k: v for k, v in line.items() if k != "own"}
        if "prepare" in line:
            line["prepare"] = 0
        if line.get("id") == "words":
            now.words.append(line)
        now.events.append([kind, line])

    def poll(self):
        return 0 if self.over else None

    def kill(self):
        now.events.append(["kill"])
        self.over = True


def remember(some):
    """What lies in the files at the beginning."""
    for file in (memory.FILE, memory.WORDS):
        for one in (file, file.with_suffix(".bak")):
            one.unlink(missing_ok=True)
    if some:
        memory._write(memory.FILE, json.dumps(dict(facts=[], commands={}, learned=[]) | {k: v for k, v in some.items() if k != "words"}))
        memory._write(memory.WORDS, "\n".join(some.get("words", ())))


def speaker(d):
    """The real one, that only writes down what it would say."""

    def call(place, types, *values):
        if place == spoken.SPEAK and values[0]:
            now.said.append(values[0])
            now.events.append(["voice", values[0]])
        return 0

    one = spoken.Spoken()
    one.voice, one.on, one.stop, one._call = 1, bool(d.s.get("voice_replies")), one.hush, call
    return one


# ---- logins: a real file with invented ones in a folder of its own, and a page that is only told

SAFE = Path(tempfile.mkdtemp(prefix="talks-"))
vault.PATH = SAFE / "logins.bin"


def dice(below):
    """Chance that is the same each time, also in the Rust test."""
    now.seed = (now.seed * 1103515245 + 12345) % 2**31
    return (now.seed >> 8) % below


def told(what):
    if what is None:
        raise OSError("it cannot be read")
    return what


vault.secrets = NS(choice=lambda signs: signs[dice(len(signs))], token_hex=lambda many: "".join("0123456789abcdef"[dice(16)] for _ in range(2 * many)))
private.os = NS(urandom=lambda many: bytes(dice(256) for _ in range(many)))
private.time = NS(monotonic=time.monotonic, time=lambda: 1_800_000_000.25)
vault.look, vault.typed, uia.text = lambda win: told(now.page), lambda win: told(now.typed), lambda win, **more: told(now.message)


def keep(talk):
    """The file as the talk begins."""
    now.seed, now.page, now.typed, now.message, now.phrase = 0, None, None, None, talk.get("passphrase", "")
    now.locks = False
    shutil.rmtree(SAFE, ignore_errors=True)
    private.DOCUMENTS = SAFE / talk.get("documents", "Documents")
    private.DOCUMENTS.mkdir(parents=True)
    now.salt = bytes(range(1, 17)) if now.phrase else vault.OPEN
    if logins := talk.get("logins"):
        vault.save(vault.PATH, [vault.Login(**one) for one in logins], opened(now.phrase, now.salt), now.salt)


@functools.lru_cache(None)
def opened(words, salt):
    return vault.stretch(words, salt) if words else b""


def kept(d):
    """What the file holds now."""
    try:
        salt = vault.locked(vault.PATH)
        key = b"" if not salt else d.private.key or opened(now.phrase, salt)
        return [dataclasses.asdict(one) for one in vault.load(vault.PATH, key)]
    except (OSError, ValueError):
        return "closed"


def begin(talk):
    clock.now, clock.timers, clock.count = 1000.0, [], 0
    remember(talk.get("memory"))
    now.talk, now.front = talk, (talk.get("desk") or {}).get("front", 42)
    if "desk" in talk:
        talk = dict(talk, desk=json.loads(json.dumps(talk["desk"])))  # a window may move, and the notes tell how it was
        now.talk = talk
    called.use("Ada")
    front = dict(title="Notes", cls="Notes", exe=talk.get("exe", "notes.exe"), elevated=False) | talk.get("front", {})
    now.window = winutil.Window(42, front["title"], front["cls"], 420, front["exe"], (0, 0, 1000, 700))
    now.elevated = front["elevated"]
    winutil.PERMITTED.clear()
    now.volume, now.starts = 40, False
    now.talk, now.order, now.words, now.told, now.editor = talk, None, [], [], Editor(**talk.get("editor", {}))
    if "words" in talk:
        memory.WORDS.parent.mkdir(parents=True, exist_ok=True)
        memory.WORDS.write_text("\n".join(talk["words"]), "utf-8")
    keep(talk)
    now.events, now.playing, now.rows = [], [dict(one) for one in talk.get("playing", ())], [dict(one) for one in talk.get("rows", ())]
    now.hears, now.deaf, now.desktop, now.prompted, now.model = bool(talk.get("ear")), False, "Default", False, bool(talk.get("model"))
    now.full = False
    now.mic, now.sent = NS(broken=False, level=0, silent=0.0, cleaning=False, open=False), 0
    t = themes.Theme(False)
    t.reduce = True
    d = desk.Desk(t, QSystemTrayIcon(), True)
    d.save = d.track_foreground = lambda: None
    d.overlay = Overlay(d)
    d.s.update(talk.get("set", {}))
    d._wire()
    d.preview, d.prev_fg, d.closing = False, 42, False
    d.mode_changed()
    p, v = d.plan, d.listener
    p.agent.warm = p.agent.over = lambda *a: None
    p.model.warm = lambda *a, **k: None
    v.voice, v.active = Talker(v) if now.hears else speaker(d) if talk.get("speaks") else Voice(d), talk.get("voice", False)
    v.wanted = v.active
    if not now.hears:
        v.again = lambda: None  # no ear is started
    d.setup.wear()
    if now.hears:
        d.tray.setToolTip("Freefall")
        p.model.warm = lambda *a, **k: now.events.append(["warm"])
    d.keep_spare, d.spare = bool(talk.get("spare")), Host() if talk.get("spare") else None
    d.journal.live = True
    d.journal.write = lambda kind, text="", about="", d=d: now.events.append(["log", f"{kind:<7} {about}{journal.safe(text)}"]) if d.journal.on else None

    def open_host(args, env):
        return Host()

    def watch(p_, args, real=d.watch_task):
        real(p_, args)

    d.open_host, d.watch_task = open_host, watch
    real_run = d.run_host

    def run_host(task, mode, *, cloud=None, step=None, extra=()):
        told, now.order, now.words = dict(text=task), step, []
        if step:
            told["step"] = {k: v for k, v in step.items()}
        elif "--see" in extra:
            memo = json.loads(extra[extra.index("--memo") + 1])
            told.update(sees=True, memo={k: v for k, v in memo.items() if k not in ("ink", "home")})
        now.events.append(["task", told])
        sent = d.send
        d.send = lambda obj: None if obj.get("cmd") == "step" else sent(obj)
        runtime.threading = NS(Thread=lambda target, daemon=True: NS(start=lambda: None))
        try:
            real_run(task, mode, cloud=cloud, step=step, extra=extra)
        finally:
            d.send = sent
        d.task.generation = d.generation

    d.run_host = run_host
    if os.environ.get("XENODE_ALONE"):
        d.private.spoken = d.private.hear = lambda *a: False
    d.jobs, d.asked = [], []

    def job(work, then):
        def act():
            try:
                result, error = work(), None
            except Exception as problem:
                result, error = None, problem
            then(result, error)

        if d.thinks:
            d.asked.append(then)
        else:
            Timer.singleShot(0, act)

    d.thinks = False
    p.job = job
    real_advise = p.advise

    def advise(e):
        d.thinks = True
        try:
            now.events.append(["ask", dict(use=e.get("use"), text=e.get("text"))])
            real_advise(e)
        finally:
            d.thinks = False

    p.advise = advise

    def run_cloud(job, generation):
        now.events.append(["question", dict(model=job["model"], text=job["text"])])

        def end():
            if proc.over is None:
                proc.over = 1
                Timer.singleShot(0, lambda: d.finish_cloud(proc, generation, job, dict(error="Stopped.")))

        proc = NS(over=None, poll=lambda: proc.over, terminate=end, stdin=None, kill=end)
        d.task, d.task_kind, d.question = proc, "cloud", (proc, generation, job)
        d.pill.say("Thinking", "working")
        d.controls()

    d.run_cloud_job = run_cloud
    now.typing, field = False, d.pill.field

    def opens(hint="", real=field.open):
        real(hint)
        now.typing = True

    def takes(shape, real=field.take):
        now.typing = now.typing and shape == "open"
        real(shape)

    field.open, field.take = opens, takes
    field.isActiveWindow = field.entry.hasFocus = lambda: now.typing
    d.pill.arrange()
    now.events.clear()
    return d


def do(d, step):
    what, *args = step
    p, v = d.plan, d.listener
    if now.hears and tell_ear(d, step):
        return
    if what == "say":
        if not d.mine(args[0]):
            p.hear(args[0], True)
    elif what == "type":
        d.entry.setText(args[0])
        d.run(args[0])
    elif what == "field":  # through the black field, letter by letter
        field = d.pill.field
        if not (field.shape == "open" and now.typing):
            d.type_something()
        field.entry.setText(args[0])
        field.send()
    elif what == "escape":  # while they type
        if d.pill.field.shape == "open":  # else no key gets there
            d.pill.field.eventFilter(d.pill.field.entry, QKeyEvent(QEvent.KeyPress, Qt.Key_Escape, Qt.NoModifier))
    elif what == "elsewhere":  # they click somewhere else
        now.typing = False
        d.pill.field.eventFilter(d.pill.field.entry, QFocusEvent(QEvent.FocusOut))
    elif what == "esc":  # the key, wherever they are. As in the overlay
        if not d.task:
            d.overlay.wipe()
        if d.confirmation:
            d.cancel_confirm()
    elif what == "shortcut":
        d.on_hotkey(args[0])
    elif what in ("tell", "end") and not isinstance(d.task, Host) and (now.talk.get("guard") or "desk" in now.talk):
        pass  # no task process was started
    elif what == "tell":
        host = d.task
        host.reported |= args[0]["ev"] == "result"
        d.alive = clock.now
        d.on_event(dict(args[0], generation=host.generation))
    elif what == "end":
        host = d.task
        host.over = True
        if not host.reported:
            stopped = host.generation != d.generation
            now.events.append(["let go"])  # the new app does that after every end that it does not know
            d.on_event(
                dict(ev="result", generation=host.generation, status="stopped" if stopped else "failed", reason="host_exit", summary="Stopped." if stopped else "The task ended before it reported a result. Check the window before trying again.")
            )  # fmt: skip
        d.on_task_done(args[0] if args else 0)
    elif what == "model":
        then = d.asked.pop(0)
        if isinstance(args[0], dict):
            from ffdrive.cloud import CloudError

            then(None, CloudError(args[0]["error"], args[0].get("code", "")))
        else:
            then((args[0], dict(input=10, output=2)), None)
    elif what == "answered":
        proc, generation, job = d.question
        proc.over = 0
        d.finish_cloud(proc, generation, job, args[0])
    elif what == "wait":
        wait(args[0])
    elif what == "button":
        dict(yes=lambda: d.answer_with(True), no=lambda: d.answer_with(False), stop=d.stop_task, emergency=d.emergency_stop, escape=d.cancel_confirm, pill=d.pill.stopped)[args[0]]()
    elif what == "talks":
        v.talking_since = clock.now if args[0] else 0.0
        v.quiet_since = 0.0
    elif what == "listens":
        v.active = v.wanted = args[0]
    elif what == "sleeps":
        v.asleep = args[0]
    elif what == "heed":
        p.heed(*args)
    elif what == "rect":
        known(args[0])["rect"] = args[1]
    elif what == "front":
        now.front = args[0]
    elif what == "gone":
        windows().remove(known(args[0]))
    elif what == "set":
        d.s[args[0]] = args[1]
        d.mode_changed()
    elif what in ("page", "typed", "message", "phrase", "locks"):
        setattr(now, what, args[0])
    elif what == "file":  # something else stands there
        vault.PATH.write_bytes(args[0].encode())
    elif what == "document":
        (private.DOCUMENTS / args[0]).write_text(args[1], "utf-8")
    elif what == "begin":
        p.opening = ""
        p.begin(*args)
    elif what == "partial":  # the first words of a phrase, while more are said
        said = called.plain(args[0])
        p.begin(said, paused=args[1])
        d.writer.partial(said, args[1])
    elif what == "settle":  # the phrase is over
        p.heed(False)
        d.writer.settle()
    elif what == "work":  # the task process does what it was given, or ends in another way
        now.told = works(*args) if isinstance(d.task, Host) else []
        for e in now.told:
            do(d, ("tell", e))
        if now.told:
            do(d, ("end", 0))
    elif what == "editor":  # somebody else has changed something in it
        vars(now.editor).update(args[0])
    elif what == "local":
        kind, label, order, *how = args  # `how`: "later" goes behind everything that waits, "alone" has nobody who wants to know its end
        p.local(kind, label, None if "alone" in how else lambda outcome: now.events.append(["then", outcome.get("status")]), first="later" not in how, **order)
    elif what == "asks":  # the app itself asks something
        d.question(args[0], lambda yes: now.events.append(["then", yes]), *args[1:])
    elif what == "tells":
        d.say(args[0])
    elif what == "note":
        d.note(*args)
    else:
        raise ValueError(what)


@with_ear
def state(d):
    p, panel = d.plan, d.handsfree.panel
    return dict(
        shows=panel.text if panel.isVisible() and not panel.gone else "",
        pill=[d.pill.words, d.pill.look],
        field=d.pill.field.shape or "",
        steps=[[s.kind, s.arg if s.kind != "do" else s.arg[:400], s.state, s.note] for s in p.steps],
        active=p.steps.index(p.active) if p.active in p.steps else None,
        hold=p.hold, asked=p.asked, over=p.over, ignored=p.ignored, told=p.told, title=p.title, busy=p.busy,
        before=[list(one) for one in p.before],
        pending=list(d.pending_q[:2]) if d.pending_q else None,
        confirms=str(d.confirmation.get("summary")) if d.confirmation else None,
        question=d.own.question[0] if d.own.question else None,
        works=bool(d.task),
        last=d.listener.voice.last if d.listener.active else "",
        **(dict(writer=writer(d.writer), words=memory.words()) if now.talk.get("writer") else {}),
    )  # fmt: skip


def writer(w):
    """How far dictation is."""
    flow = w.flow
    return dict(
        on=w.on, waiting=len(w.waiting), works=bool(w.step and w.step.state in ("todo", "active")),
        last=[[one["n"], one["sum"]] for one in w.last],
        question=w.question[0] if w.question else None, picked=w.picked, back=w.back, word=w.word, spells=bool(w.spelled),
        flow=[flow.opened, flow.ended, bool(flow.lost), flow.said] if flow else None, unsure=w.unsure,
    )  # fmt: skip


def more(talk, d):
    """What only some conversations look at."""
    out = {}
    if "memory" in talk:
        out["memory"] = [memory.load(), memory.words()]
    if "watch" in talk:
        out["set"] = {name: d.s.get(name) for name in talk["watch"]}
    if "speaks" in talk:
        out["said"] = now.said
    if "desk" in talk:
        out["reach"] = reached(d.reach)
    if "logins" in talk:
        p, folder = d.private, private.DOCUMENTS
        out["secret"] = [p.on, p.talk, p.hidden, p.prompt, p.about_to()]
        out["kept"], out["files"] = kept(d), {file.name: file.read_bytes().decode("utf-8") for file in sorted(folder.iterdir())}
    return out


def watch():
    """Which lines of the desk are reached, for whoever looks for what no conversation touches: `XENODE_LINES` is the file for that."""
    seen, kept, tool = {}, {}, sys.monitoring.PROFILER_ID
    for module in (plan, desk, runtime, own):
        name = Path(module.__file__).name

        def codes(code):
            yield code
            for one in code.co_consts:
                if hasattr(one, "co_consts"):
                    yield from codes(one)

        whole = compile(Path(module.__file__).read_text("utf-8"), module.__file__, "exec")
        kept[name] = sorted({line for code in codes(whole) if code.co_name != "<module>" for _, _, line in code.co_lines() if line and line != code.co_firstlineno})
        seen[name] = set()
    files = {str(Path(module.__file__)): Path(module.__file__).name for module in (plan, desk, runtime, own)}

    def line(code, number):
        name = files.get(str(Path(code.co_filename)))
        if name:
            seen[name].add(number)
        return sys.monitoring.DISABLE if not name else None

    sys.monitoring.use_tool_id(tool, "talks")
    sys.monitoring.register_callback(tool, sys.monitoring.events.LINE, line)
    sys.monitoring.set_events(tool, sys.monitoring.events.LINE)
    return kept, seen


def main():
    many = 0
    print("[", end="", file=paper)
    lines = watch() if os.environ.get("XENODE_LINES") else None
    before, fresh = {}, []
    module = importlib.import_module("talking." + NAME)
    walks = module.walks(clock) if hasattr(module, "walks") else ((talk, None) for talk in module.talks() or talking.OUT)
    for talk, choose in walks:
        d = begin(talk)
        steps, log, whole = iter(talk["steps"]), [], {}
        # `choose` makes the next step up out of what can happen at this moment
        while step := choose(d, now) if choose else next(steps, None):
            if choose:
                talk["steps"].append(step)
            now.events, now.said, now.told = [], [], []
            try:
                do(d, step)
            except Exception:
                if not choose:
                    raise
                print("CRASH", talk["title"], json.dumps(talk["steps"][-6:]), traceback.format_exc()[-900:], file=sys.stderr)
                talk["steps"].pop()  # the talk ends before that
                break
            before, whole = whole, state(d) | more(talk, d)
            news = {k: v for k, v in whole.items() if k not in before or before[k] != v}  # only what is new
            one = dict(events=now.events, state=news)
            log.append(dict(one, told=now.told, stands=now.editor.text) if now.told else one)
        if not log:
            continue
        print("," * bool(many) + "\n" + json.dumps(dict(talk=talk, log=log), ensure_ascii=False), end="", file=paper)
        many += 1
        if lines:  # what only this talk has reached so far
            new = {name: sorted(all - before.get(name, set())) for name, all in lines[1].items()}
            before = {name: set(all) for name, all in lines[1].items()}
            fresh.append((talk["title"], sum(map(len, new.values()))))
        last = whole
        print(talk["title"], "->", json.dumps([last["steps"], last["told"], last["shows"], last["pill"]], ensure_ascii=False)[:230], file=sys.stderr)
        d.closing = True
    if lines:
        missing = {name: [line for line in all if line not in lines[1][name]] for name, all in lines[0].items()}
        Path(os.environ["XENODE_LINES"]).write_text(json.dumps(dict(missing=missing, fresh=[one for one in fresh if one[1]])), "utf-8")
    print("]", file=paper)


main()
paper.flush()
os._exit(0)
