"""Whole conversations with the desk of the live Python app: what is said or typed, what a task process tells, and what comes of it. The clock and
every timer belong to this script, so an hour goes by in a moment.

    python -B migration/talks.py ROOT PACKAGES plan > migration/fixtures/talks-plan.json

ROOT is the folder of the Python app, PACKAGES that of its packages, and `plan` a file in migration/talking. Needs PySide6. No window appears, no task
process is started, and nobody is asked anything. The Rust desk has the same conversations and has to end in the same state after each step.
"""

import dataclasses
import importlib
import json
import os
import re
import sys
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


def wait(seconds):
    end = clock.now + seconds
    while True:
        due = [one for one in clock.timers if one.at <= end + 1e-9]
        if not due:
            break
        one = min(due, key=lambda one: (one.at, one.n))
        clock.now = max(clock.now, one.at)
        at = one.at
        one.stop()
        if not one.once:
            one.start()
            one.at = at + one.ms / 1000
        one.timeout.emit()
    clock.now = end


# ---- the desk, with everything outside of it invented

from PySide6.QtWidgets import QApplication, QSystemTrayIcon  # noqa: E402

app = QApplication([])
from ffdesk import account, caption, codex, common, continuous, desk, field, journal, overlay, own, plan, runtime, settings, setup, spoken, status  # noqa: E402, F401
from ffdesk import theme as themes  # noqa: E402
from ffdrive import called, launcher, media, memory, names, nowplaying, steps, switching, winutil  # noqa: E402
import talking  # noqa: E402

for module in list(sys.modules.values()):
    if getattr(module, "__name__", "").startswith("ffdesk.") and hasattr(module, "QTimer"):
        module.QTimer = Timer
themes.preferences = lambda: (False, False, True, False)
caption.protect = overlay.protect = status.protect = lambda window: None
runtime.load_settings = lambda: dict(runtime.DEFAULTS, **dict(cloud_provider="local", cloud_models=dict(local="model-1"), cloud_endpoints=dict(local="http://127.0.0.1:9/v1"), local_direct_tasks=True, onboarded=True, called="Ada", ear_server="sarvam"))
assert "nobody" in str(memory.FOLDER), "the memory of the user is not for tests"
launcher.known_apps = launcher.start_apps = lambda *a, **k: {}  # never those of the user
launcher.resolve_app = lambda name, real=launcher.resolve_app: real(name)
switching.clear = switching.away = lambda *a: None
window = winutil.Window(42, "Notes", "Notes", 420, "notes.exe", (0, 0, 1000, 700))
winutil.foreground = winutil.info = lambda *a: dataclasses.replace(window, exe=now.exe)
winutil.protected_reason, winutil.input_desktop = lambda w: None, lambda: "Default"
real32 = runtime.user32
runtime.user32 = NS(
    IsWindow=lambda h: 1, IsIconic=lambda h: 0, GetForegroundWindow=lambda: 42, SetForegroundWindow=lambda h: 1, GetWindowThreadProcessId=lambda *a: 1, RegisterHotKey=lambda *a: 1,
    UnregisterHotKey=lambda *a: 1,
)  # fmt: skip
desk.user32 = runtime.user32
runtime.record_lost_result = lambda *a, **k: None
now = NS(events=[], playing=[], rows=[], volume=40, spoken="", exe=window.exe)
plan.front_window = lambda own: window
plan.zone, plan.country = lambda: "Z", lambda: "IN"
plan.reading.able = lambda: True
real_strftime = time.strftime
plan.time = NS(monotonic=time.monotonic, sleep=lambda s: None, strftime=lambda form, *a: "Time: Friday 25 December 2026, 10:00" if form.startswith("Time:") else real_strftime(form, *a), localtime=time.localtime)
names.usable = lambda *a: True
names.visible = lambda win: now.rows
nowplaying.sessions = lambda: now.playing


def control(action):
    if action == "what":
        known = [one for one in now.playing if one["title"] and one["state"] in ("Playing", "Paused")]
        one = next((one for one in known if one["state"] == "Playing"), known[0] if known else None)
        return f"{one['title']} is {one['state'].lower()}." if one else "Nothing is playing."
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


def startup(on):
    raise AssertionError("nothing is changed in the Windows of the user")


media.control, steps.volume, steps.loud = control, volume, lambda: False
settings.startup = startup
runtime.release_input = lambda: now.events.append(["let go"])


class Voice:
    busy, ended, rest = False, 0.0, ""

    def __init__(self):
        self.said, self.last = [], ""

    def say(self, text, limit=160):
        self.last = text

    def hush(self):
        pass

    start = stop = hush

    def echo(self):
        return ""


class Overlay:
    """What is drawn was compared elsewhere."""

    def __init__(self):
        self.drawn = []

    def told(self):
        return [dict(name=name) for name in self.drawn]

    def home_(self):
        return [0, 0]

    def wipe(self):
        self.drawn.clear()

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
    one = spoken.Spoken()
    one.voice, one.on, one.stop = 1, bool(d.s.get("voice_replies")), one.hush
    one._call = lambda place, types, *values: now.said.append(values[0]) if place == spoken.SPEAK and values[0] else 0
    real = one._call
    one._call = lambda *a: real(*a) or 0
    return one


def begin(talk):
    clock.now, clock.timers, clock.count = 1000.0, [], 0
    remember(talk.get("memory"))
    called.use("Ada")
    now.volume, now.exe = 40, talk.get("exe", window.exe)
    now.events, now.playing, now.rows = [], [dict(one) for one in talk.get("playing", ())], [dict(one) for one in talk.get("rows", ())]
    t = themes.Theme(False)
    t.reduce = True
    d = desk.Desk(t, QSystemTrayIcon(), True)
    d.save = d.track_foreground = lambda: None
    d.overlay = Overlay()
    d.s.update(talk.get("set", {}))
    d._wire()
    d.preview, d.prev_fg, d.closing = False, 42, False
    d.mode_changed()
    p, v = d.plan, d.listener
    p.agent.warm = p.agent.over = lambda *a: None
    p.model.warm = lambda *a, **k: None
    v.voice, v.active = speaker(d) if talk.get("speaks") else Voice(), talk.get("voice", False)
    v.wanted, v.again = v.active, lambda: None  # no ear is started
    d.keep_spare, d.spare = False, Host() if talk.get("spare") else None
    d.journal.live = True
    d.journal.write = lambda kind, text="", about="", d=d: now.events.append(["log", f"{kind:<7} {about}{journal.safe(text)}"]) if d.journal.on else None

    def open_host(args, env):
        return Host()

    def watch(p_, args, real=d.watch_task):
        real(p_, args)

    d.open_host, d.watch_task = open_host, watch
    real_run = d.run_host

    def run_host(task, mode, *, cloud=None, step=None, extra=()):
        told = dict(text=task)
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
        proc = NS(poll=lambda: None, terminate=lambda: Timer.singleShot(0, lambda: d.finish_cloud(proc, generation, job, dict(error="Stopped."))), stdin=None, kill=lambda: None)
        d.task, d.task_kind, d.question = proc, "cloud", (proc, generation, job)
        d.pill.say("Thinking", "working")
        d.controls()

    d.run_cloud_job = run_cloud
    d.pill.arrange()
    now.events.clear()
    return d


def do(d, step):
    what, *args = step
    p, v = d.plan, d.listener
    if what == "say":
        if not d.mine(args[0]):
            p.hear(args[0], True)
    elif what == "type":
        d.entry.setText(args[0])
        d.run(args[0])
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
        d.finish_cloud(proc, generation, job, args[0])
    elif what == "wait":
        wait(args[0])
    elif what == "button":
        dict(yes=lambda: d.answer_with(True), no=lambda: d.answer_with(False), stop=d.stop_task, emergency=d.emergency_stop, escape=d.cancel_confirm)[args[0]]()
    elif what == "talks":
        v.talking_since = clock.now if args[0] else 0.0
        v.quiet_since = 0.0
    elif what == "listens":
        v.active = v.wanted = args[0]
    elif what == "sleeps":
        v.asleep = args[0]
    elif what == "heed":
        p.heed(*args)
    elif what == "set":
        d.s[args[0]] = args[1]
        d.mode_changed()
    elif what == "begin":
        p.opening = ""
        p.begin(*args)
    elif what == "local":
        kind, label, order = args
        p.local(kind, label, lambda outcome: now.events.append(["then", outcome.get("status")]), **order)
    else:
        raise ValueError(what)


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
    return out


def main():
    out = []
    importlib.import_module("talking." + NAME).talks()
    for talk in talking.OUT:
        d = begin(talk)
        log = []
        for step in talk["steps"]:
            now.events, now.said = [], []
            do(d, step)
            log.append(dict(events=now.events, state=state(d) | more(talk, d)))
        out.append(dict(talk=talk, log=log))
        last = log[-1]["state"]
        print(talk["title"], "->", json.dumps([last["steps"], last["told"], last["shows"], last["pill"]], ensure_ascii=False)[:230], file=sys.stderr)
        d.closing = True
    text = json.dumps(out, ensure_ascii=False)
    print(re.sub(r'(\{"talk": )', r"\n\1", text), file=paper)


main()
paper.flush()
os._exit(0)
