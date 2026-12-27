"""Lets the live Python app write its files with invented things in them, also as older versions wrote them and broken ones, and writes down what the
Python app itself reads out of them:

    python -B migration/old_things.py ROOT PACKAGES > migration/fixtures/old-things.json

ROOT is the folder of the Python app, PACKAGES that of its packages. Needs PySide6. Everything lies in a folder that is removed afterwards: nothing of the user is read or
written. The Rust app takes these files over and has to know the same afterwards.

    python -B migration/old_things.py ROOT PACKAGES write FOLDER [WORDS]    logins.bin as the live app seals it, locked with WORDS when there are any
    python -B migration/old_things.py ROOT PACKAGES read FOLDER             the logins in there, as the live app opens them
"""

import atexit
import base64
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

ROOT, PACKAGES, *ORDER = sys.argv[1:]
PLACE = Path(tempfile.mkdtemp(prefix="old-things-"))
atexit.register(shutil.rmtree, PLACE, True)
for name in list(os.environ):
    if name.startswith(("FREEFALL_", "FFBENCH_")):
        del os.environ[name]
os.environ.update(LOCALAPPDATA=str(PLACE), QT_QPA_PLATFORM="offscreen")
sys.path[:0] = [ROOT]
sys.path.append(PACKAGES)
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
paper = sys.stdout

LOGINS = [
    dict(place="https://shop.example", name="", user="asha.rao", password="Tr0mbone-lake_9", id="0a1b2c3d", changed=1766000000.5),
    dict(place="https://mail.example", name="work", user="ravi@mail.example", password="ஆறு tigers!", totp="JBSWY3DPEHPK3PXP", also=["https://login.mail.example"], id="11223344"),
    dict(place=r"C:\Programs\Ledger\ledger.exe", user="", password="plain", old="before", id="55667788"),
]

if ORDER:
    from ffdrive import vault

    file = Path(ORDER[1]) / "logins.bin"
    if ORDER[0] == "write":
        words = " ".join(ORDER[2:])
        salt = bytes(range(16)) if words else vault.OPEN
        vault.save(file, [vault.Login(**one) for one in LOGINS], vault.stretch(words, salt) if words else b"", salt)
    else:
        print(json.dumps([vars(one) for one in vault.load(file)], ensure_ascii=False), file=paper)
    sys.exit()

from ffdesk import runtime  # noqa: E402
from ffdrive import cloud, habits, memory, office  # noqa: E402

APP, DATA = PLACE / "app", memory.FOLDER
assert DATA.parent == PLACE
runtime.SETTINGS_FILE = APP / "desk-settings.json"
cloud.KEYS = APP / ".env.local"
office.FILES = APP / "freefall.env", APP / ".env.local"
clock = iter(range(1_766_000_000, 1_766_900_000, 1111))
habits.time.time = lambda: next(clock)

NAMES = ("FREEFALL_OFFICE", "FREEFALL_GATE", "FREEFALL_PAID_PLAN", "ACME_URL")
PROVIDERS = ("fireworks", "acme", "sarvam", "openai")
scenes = []


def fresh():
    for folder in (APP, DATA):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)


def content(file):
    data = file.read_bytes()
    try:
        return data.decode("utf-8")
    except UnicodeError:
        return {"base64": base64.b64encode(data).decode()}


def scene(title, act):
    """`act` puts the files there, with the functions of the live app where there are any."""
    fresh()
    act()
    files = {
        f"{folder.name if folder is APP else 'data'}/{file.relative_to(folder).as_posix()}": content(file)
        for folder in (APP, DATA)
        for file in sorted(folder.rglob("*"))
        if file.is_file()
    }
    knows = dict(
        memory=memory.load(),
        words=memory.words(),
        habits=habits.load(),
        settings=runtime.load_settings(),
        names={name: office.setting(name) for name in NAMES},
        keys={name: cloud.key_in_file(name) for name in PROVIDERS},
    )
    scenes.append(dict(title=title, files=files, knows=knows))
    print(title, "->", ", ".join(files) or "nothing", file=sys.stderr)


def put(name, text, folder=DATA):
    file = folder / name
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))


def remembers():
    for kind, *values in (
        ("fact", "My name is Asha Rao"),
        ("fact", "I live in Madurai"),
        ("fact", "என் தம்பி பெயர் ரவி"),
        ("fact", "My brother's birthday is on 4 May"),
        ("learned", "They always use the site shop.example for books"),
        ("learned", "“Mum” is Meena in WhatsApp"),
        ("command", "good morning", "open my mail and read the newest one"),
        ("command", "work time", "open Notepad and the calendar"),
        ("word", "Chitti"),
        ("word", "Madurai"),
        ("word", "ரவி"),
    ):
        why = memory.add(kind, *values)
        assert not why, (values, why)


def learns(many=3):
    for n in range(many):
        shot = SimpleNamespace(tobytes=lambda n=n: bytes([40 + n]) * (32 * 18))  # a small grey picture
        habits.keep(f"msedge.exe|game-{n}.example", f"play the game {n}", f"play the game {n}", f"while True:\n    click(find('red'))  # {n}\n", 20 + n, (1.0, 1.0), (1280, 720 + n), shot, 3.217 + n, title=f"Game {n} - Microsoft Edge")
    habits.remember("msedge.exe|hard.example", [("click(1)", "nothing happened"), ("click(2)", "done")])


def settings(**more):
    """As the live app saves them."""
    s = {**runtime.DEFAULTS, **more}
    put("desk-settings.json", json.dumps(s, indent=1), APP)


CHOSEN = dict(
    onboarded=True, cloud_provider="fireworks", cloud_models=dict(fireworks="accounts/acme/models/one", local="model-1"), cloud_endpoints=dict(local="http://127.0.0.1:1234/v1"),
    fireworks_direct_tasks=True, local_direct_tasks=False, gemini_live_start=True, colors="ocean", look="dark", called="Ada", speech="ta", ear_server="sarvam", ear_far=True, rest_after=0, day_limit=250,
    talk_key=74, caption_size=19, caption_place="top", tone="own:call me boss", types_in="ta-latn", answers_in="en", pause=1.5, voice_rate=3, credits_told=0,
    custom_providers=dict(custom1=dict(name="Mine", base="https://ai.example/v1")),
    cloud_usage=dict(daily=dict(date="2026-12-27", input=1200, output=340, credits=1.25), monthly=dict(date="2026-12", input=91200, output=9340, credits=61.5)),
)  # fmt: skip

NOTES = """\
# keys of my own
FIREWORKS_API_KEY=fw_invented_123
export ACME_API_KEY = "acme-456"   
SARVAM_API: sk_invented_789
ACME_URL='https://acme.example/v1'  # where it is
"""


def everything():
    remembers()
    learns()
    settings(**CHOSEN)
    put(".env.local", NOTES, APP)
    put("freefall.env", "FREEFALL_OFFICE=https://office.example\nFREEFALL_GATE: https://gate.example\nFREEFALL_PAID_PLAN=1\n", APP)
    put("ear.json", json.dumps({"wss://ear.example": "wss://short.ear.example:8443"}))


scene("everything", everything)
scene("nothing", lambda: None)
scene("only what it remembers", remembers)
scene("only settings", lambda: settings(onboarded=True))

# ---- as older versions wrote them


def older_memory(**change):
    def act():
        remembers()
        data = json.loads(memory.FILE.read_text("utf-8"))
        for name, value in change.items():
            if value is KeyError:
                del data[name]
            else:
                data[name] = value
        for one in (memory.FILE, memory.FILE.with_suffix(".bak")):
            one.write_text(json.dumps(data), "utf-8")

    return act


scene("a memory from before it learned by itself", older_memory(learned=KeyError))
scene("a memory with nothing in that place", older_memory(learned=None))
scene("a memory with something that nobody knows any more", older_memory(notes=["one"], version=3))


def older_habits():
    learns(2)
    kept = habits.load()
    for one in kept:
        for name in ("bad", "shot", "scale", "title", "words"):
            one.pop(name, None)
    kept += [dict(place="x"), dict(code=3, place="y"), "text", None, dict(place="z", code="click(3)")]
    put("habits.json", json.dumps(kept))


scene("moves from before there were pictures", older_habits)
scene("settings from before there were plans", lambda: put("desk-settings.json", json.dumps(dict(cloud_provider="gemini", gemini_direct_tasks=True, gemini_live_start=True, gemini_continuous=True, voice_replies=True, onboarded=True, theme="dark")), APP))
scene("settings that say where the plan is", lambda: settings(plan="paid", cloud_provider="freefall", freefall_direct_tasks=True))
scene("settings with a mark at the beginning", lambda: put("desk-settings.json", b"\xef\xbb\xbf" + json.dumps(dict(called="Ada", rest_after=10)).encode(), APP))
scene("words by hand", lambda: put("words.txt", "  Chitti \r\n\r\nMadurai\r\nAsha  Rao\n\n\u0bb0\u0bb5\u0bbf"))
scene("notes with a mark at the beginning", lambda: (put(".env.local", b"\xef\xbb\xbf" + NOTES.encode(), APP)))

# ---- broken ones


def broken(name, text, copy=True, folder=DATA):
    """The file is broken. With `copy` the one from before is still good."""

    def act():
        everything()
        put(name, text, folder)
        if not copy:
            (folder / name).with_suffix(".bak").write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))

    return act


HALF = '{"facts": ["My name is Asha'
for copy in (True, False):
    end = "its copy is good" if copy else "its copy as well"
    scene(f"the memory broke off in the middle, {end}", broken("memory.json", HALF, copy))
    scene(f"the memory is empty, {end}", broken("memory.json", "", copy))
    scene(f"the memory is something else, {end}", broken("memory.json", '["a", "b"]', copy))
    scene(f"the memory has a number for a fact, {end}", broken("memory.json", '{"facts": [1], "commands": {}}', copy))
    scene(f"the memory is no text, {end}", broken("memory.json", b"\xff\xfe\x00\x80", copy))
    scene(f"the words are no text, {end}", broken("words.txt", b"\xff\xfe\x00\x80", copy))
    scene(f"the moves broke off in the middle, {end}", broken("habits.json", '[{"place": "x", "code', copy))
    scene(f"the settings broke off in the middle, {end}", lambda copy=copy: (everything(), shutil.copy(APP / "desk-settings.json", APP / "desk-settings.bak") if copy else None, put("desk-settings.json", '{"cloud_provider": "fire', APP)))
    scene(f"the settings are a list, {end}", lambda copy=copy: (everything(), shutil.copy(APP / "desk-settings.json", APP / "desk-settings.bak") if copy else None, put("desk-settings.json", "[1, 2]", APP)))
scene("the notes are no text", broken(".env.local", b"ACME_API_KEY=abc\n\xff\xfe\x80", folder=APP))
scene("the way to the server is broken", broken("ear.json", "{"))
scene("the way to the server is something else", broken("ear.json", '{"a": 1}'))

text = json.dumps(scenes, ensure_ascii=False)
print(text.replace('{"title": ', '\n{"title": '), file=paper)
