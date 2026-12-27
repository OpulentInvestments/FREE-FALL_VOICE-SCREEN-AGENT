"""The settings and the welcome of the Python app: each widget with its place, pictures, and what is read aloud.

    python migration/sheets.py ROOT OUT [plain] [some] [scale=1.5] [only=NAME] [packages=FOLDER] [reference]

`some`: only a few of the pictures, as in this repository. `reference`: the moments of the pictures in port-reference, one file for each, in the
folder OUT. Those were painted without Windows, so their letters look a little different. These have the letters of the real app.

The desk behind them is invented. Keys, memories, the registry and the network are replaced, and no window appears: Qt lays them out unseen.
"""

import json
import os
import sys
import time

MORE = dict(one.split("=") for one in sys.argv[3:] if "=" in one)
os.environ["QT_QPA_PLATFORM"] = "windows"
os.environ["QT_SCALE_FACTOR"] = MORE.get("scale", "1")
os.environ["QT_ENABLE_HIGHDPI_SCALING"] = "1"
for name in list(os.environ):
    if name.startswith("FREEFALL_"):
        del os.environ[name]
ROOT, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
sys.path.insert(0, ROOT)
sys.path.append(MORE.get("packages") or os.path.join(ROOT, "app/brain/python/Lib/site-packages"))

from types import SimpleNamespace as NS  # noqa: E402

from PySide6.QtCore import QObject, QRect, Qt, QTimer, Signal  # noqa: E402
from PySide6.QtGui import QColor, QImage, QPainter  # noqa: E402
from PySide6.QtWidgets import QAbstractButton, QApplication, QLabel, QLineEdit, QWidget  # noqa: E402

app = QApplication([])
from ffdrive import called, cloud, habits, indic_ear, memory, office, reading  # noqa: E402

# ---- everything that is private, or outside of this process

WORLD = NS()
KEYS = {}


def credential(provider, base, operation="read", key=None):
    if operation in ("read", "saved"):
        saved = KEYS.get(provider) or ("none" if cloud.keyless(provider, base) else None)
        return "x" if operation == "read" and saved in (None, "none") and provider in WORLD.in_file else saved
    return None


cloud.credential = office.credential = credential
cloud.key_in_file = lambda provider: "x" if provider in WORLD.in_file else None
cloud.read_catalog = lambda provider, base: [dict(id=one) for one in WORLD.catalog]
office.setting = lambda name: WORLD.settings.get(name, "")
office.key = lambda: "x" if WORLD.connected else ""
memory.load = lambda *a: WORLD.memory
habits.load = lambda *a: WORLD.habits
indic_ear.there = lambda: WORLD.model
reading.able = lambda: WORLD.reads

from ffdesk import account, brain, common, journal, kit, plans, runtime, settings, theme, welcome  # noqa: E402

brain.credential = plans.credential = credential
brain.key_in_file, brain.read_catalog = cloud.key_in_file, cloud.read_catalog
settings.starts = welcome.starts = lambda: WORLD.starts
plans.servers = lambda: WORLD.homes
account.time = NS(strftime=lambda form: "2026-12-27" if "%d" in form else "2026-12", monotonic=lambda: 100.0)
if "plain" in sys.argv[3:]:
    theme.family = lambda: ""


class Theme(QObject):
    changed = Signal()

    def __init__(self, dark, scheme="lavender"):
        super().__init__()
        self.dark, self.scheme, self.reduce, self.high, self.solid = dark, scheme, "reference" not in sys.argv[3:], False, False


class Listener:
    active, wanted, muted, state = False, False, False, "Listening"

    def __init__(self, d):
        self.d = d

    def far(self):
        server = str(self.d.s.get("ear_server") or "")
        return server if server and (self.d.s.get("ear_far") or not WORLD.model) else ""

    paid = property(lambda self: self.far() in ("sarvam", office.NAME))

    def any_language(self):
        return self.paid and bool(self.d.s.get("speech_auto", True))

    def again(self):
        pass


class Desk(QObject):
    preview = False

    def __init__(self, dark, s, scheme):
        super().__init__()
        self.theme, self.s = Theme(dark, scheme), {**runtime.DEFAULTS, **s}
        self.listener, self.journal = Listener(self), NS(write=lambda *a, **k: None)
        self.setup, self.overlay = NS(busy=False, wear=lambda: None), NS(clear=lambda: None)
        self.logs, self.said, self.pending_q = [], [], None
        self.account = account.Account(self)

    def allowed(self):
        s = self.s
        return s.get(f"{s.get('cloud_provider')}_direct_tasks") is True and not s.get("private") and not s.get("redact_typing")

    def say(self, text, limit=300):
        self.said.append(text)

    def save(self):
        pass

    mode_changed = save

    def busy_window(self):
        return False

    def sheet_closed(self, sheet):
        pass


# ---- the moments

GRANTS = dict(grants=[dict(credits=400)], plans=[dict(slug="plus", name="Plus", pricePaise=49900, credits=4000), dict(slug="pro", name="Pro", pricePaise=99900, credits=9000)], packs=[dict(slug="small", name="500 credits", pricePaise=9900, credits=500)])
HAS = dict(name="Asha Example", email="asha@example.com", left=232, plan=dict(slug="plus", name="Plus", credits=4000, until="2027-01-25T10:00:00Z"), **GRANTS)
OFFICE = dict(FREEFALL_PAID_PLAN="1", FREEFALL_OFFICE="https://office.example.com", FREEFALL_GATE="https://gate.example.com")
FIRE = dict(called="Ada", cloud_provider="fireworks", ear_server="sarvam", speech="ta")
USED = dict(cloud_usage=dict(daily=dict(date="2026-12-27", speech=2040, requests=412, credits=182.4), monthly=dict(date="2026-12", speech=40, requests=1, credits=3.2)))
FACTS = dict(facts=["Their name is Asha", "Links open in a new tab"], learned=["Watches films on Example Films"], commands={"good night": "Mute and lock"})
MOVES = [dict(what="play the dinosaur game", code="x", title="Dino - Example - Guest - Browser", runs=3, place="p"), dict(what="count the sheep", code="y", title="", runs=1, place="q")]
moments = []


def moment(name, page, dark=True, s=None, scheme="lavender", then=None, **world):
    moments.append(dict(name=name, page=page, dark=dark, s={**FIRE, **(s or {})}, scheme=scheme, then=then, world=world))


for dark in (True, False):
    for n, name in enumerate(settings.Settings.names):
        moment(f"{name} {'dark' if dark else 'light'}", n, dark, keys=dict(fireworks="x"))
    for n in range(3):
        moment(f"Welcome {n + 1} {'dark' if dark else 'light'}", f"w{n}", dark, dict(onboarded=False), keys=dict(fireworks="x"))
moment("General other", 0, s=dict(look="light", caption_size=24, startup=True, gemini_live_start=True, reflexes=False), scheme="candy", starts=True)
moment("General without reflexes", 0, reads=False)
for scheme in ("sunrise", "xenode", "graphite"):
    moment(f"Safety {scheme}", 5, scheme == "xenode", dict(takeover="stop", ask_first=True, drawing=False, activity_log=False), scheme)
moment("AI needs a key", 1, s=dict(cloud_provider="openai", plan="key"))
moment("AI in use", 1, s=dict(fireworks_direct_tasks=True, sight={"fireworks|accounts/fireworks/models/deepseek-v4p1-flash-1214": "pixels"}), keys=dict(fireworks="x"), catalog=["b/two", "a/one"])
moment("AI key in the file", 1, s=dict(cloud_models=dict(fireworks="a/one")), in_file=["fireworks"], catalog=["b/two", "a/one"])
moment("AI with an address", 1, s=dict(cloud_provider="azure", plan="key", cloud_endpoints=dict(azure="https://example.openai.azure.com/openai/v1"), cloud_models=dict(azure="gpt-x")))
moment("AI of their own", 1, s=dict(cloud_provider="custom-1", plan="key", custom_providers={"custom-1": dict(name="Example AI")}, cloud_endpoints={"custom-1": "https://ai.example.com/v1"}))
moment("AI adds one", 1, then="add")
moment("AI Foundry", 1, s=dict(cloud_provider="foundry", foundry_env="x", plan="key", cloud_endpoints=dict(foundry="https://example.openai.azure.com/openai/v1"), cloud_models=dict(foundry="luna")), keys=dict(foundry="env-file"))
moment("AI at home", 1, s=dict(cloud_provider="local", plan="local", cloud_endpoints=dict(local="http://127.0.0.1:11434/v1")), homes=[("Ollama", "http://127.0.0.1:11434/v1", ["qwen3-vl:8b", "llama3.2"]), ("LM Studio", "http://127.0.0.1:1234/v1", ["gemma-3"])])
moment("AI at home is missing", 1, s=dict(cloud_provider="local", plan="local"))
moment("AI at home is looked for", 1, s=dict(cloud_provider="local", plan="local"), then="searching")
moment("AI of the plan", 1, s=dict(plan="paid", cloud_provider="freefall"), settings=OFFICE)
moment("AI of the plan waits", 1, s=dict(plan="paid", cloud_provider="freefall"), settings=OFFICE, then="code")
moment("AI of the plan is there", 1, s=dict(plan="paid", cloud_provider="freefall", freefall_direct_tasks=True, account=HAS), settings=OFFICE, connected=True, keys=dict(freefall="x"))
moment("AI of the plan is closed", 1, s=dict(plan="paid", cloud_provider="freefall"), settings=dict(FREEFALL_PAID_PLAN="1"))
moment("AI says something", 1, then="tell", keys=dict(fireworks="x"))
moment("Plan used", 2, s=USED)
moment("Plan can be had", 2, settings=OFFICE)
moment("Plan is not open", 2, settings=dict(FREEFALL_PAID_PLAN="1"))
moment("Plan waits", 2, settings=OFFICE, then="code")
moment("Plan is there", 2, s=dict(plan="paid", cloud_provider="freefall", account=HAS, day_limit=250, **USED), settings=OFFICE, connected=True)
moment("Plan used up", 2, s=dict(plan="paid", cloud_provider="freefall", account=dict(HAS, left=-42.4, plan=dict(HAS["plan"], ends=True))), settings=OFFICE, connected=True)
moment("Plan without a limit", 2, s=dict(plan="paid", cloud_provider="freefall", account=dict(HAS, unlimited=True, plan=None)), settings=OFFICE, connected=True)
moment("Plan beside own keys", 2, s=dict(plan="key", account=HAS), settings=OFFICE, connected=True)
moment("Memory is empty", 3, memory=dict(facts=[], learned=[], commands={}))
moment("Memory knows moves", 3, habits=MOVES)
moment("Voice on this PC", 4, s=dict(speech="ta", rest_after=3), model=True)
moment("Voice in English", 4, s=dict(speech="en", called="", ear_server=""), model=True)
moment("Voice without a model", 4, s=dict(ear_server=""), model=False)
moment("Voice on a server", 4, s=dict(ear_server="wss://ear.example.com", ear_far=True, rest_after=0, pause=2.5), model=True)
moment("Voice of the plan", 4, s=dict(ear_server="freefall", speech_auto=False, voice_replies=True))
moment("Voice another name", 4, s=dict(called="Chitti"), then="name")
moment("Voice own tone", 4, s=dict(tone="own:call me boss", types_in="ta-latn", answers_in="en"))
moment("Voice languages", 4, then="languages")
moment("Welcome 1 deaf", "w0", s=dict(onboarded=False), state="No microphone")
moment("Welcome 1 loads", "w0", s=dict(onboarded=False), state="Getting ready…")
moment("Welcome 2 needs a key", "w1", s=dict(onboarded=False, cloud_provider="openai"))
moment("Welcome 3 at home", "w2", s=dict(onboarded=False, cloud_provider="local", plan="local", cloud_endpoints=dict(local="http://127.0.0.1:11434/v1")), homes=[("Ollama", "http://127.0.0.1:11434/v1", ["qwen3-vl:8b"])], starts=True)
moment("Welcome 3 of the plan", "w2", s=dict(onboarded=False, cloud_provider="freefall", plan="paid"), settings=OFFICE, connected=True, keys=dict(freefall="x"))
if "reference" in sys.argv[3:]:
    moments.clear()
    model = "accounts/fireworks/models/deepseek-v4p1-flash-1214"
    own = dict(called="Nova", cloud_models=dict(fireworks=model), sight={f"fireworks|{model}": "pixels"}, talk_key=74, ear_far=True, pause=0, caption_size=15)
    # As high as on a screen with room enough
    kit.QApplication = NS(screenAt=lambda at: None, primaryScreen=lambda: NS(availableGeometry=lambda: QRect(0, 0, 2560, 1440)))
    more = dict(model=True, in_file=["fireworks"], settings=dict(FREEFALL_PAID_PLAN="1"), memory=dict(FACTS, commands={}))
    for dark in (True, False):
        look = "dark" if dark else "light"
        for n, name in enumerate(settings.Settings.names):
            moment(f"settings-{look}-{n + 1}-{name.replace(' ', '-')}", n, dark, dict(own, look=look), **more)
        for n in range(3):
            moment(f"welcome-{look}-{n + 1}", f"w{n}", dark, dict(own, look=look, onboarded=False), state="Getting ready…", **more)


def pump(seconds=0.05):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        app.processEvents()


def tree(window):
    """Every widget that can be seen, in the order of its birth: kind, place in the window, and what it says."""
    out = []

    def walk(w):
        for child in w.children():
            if not isinstance(child, QWidget) or child.isHidden():
                continue
            at = child.mapTo(window, child.rect().topLeft())
            one = dict(kind=type(child).__name__, at=[at.x(), at.y(), child.width(), child.height()])
            if isinstance(child, QLabel):
                one.update(text=child.text(), role=child.property("role"))
            if isinstance(child, QAbstractButton):
                one.update(title=getattr(child, "title", child.text()), name=child.accessibleName(), about=child.accessibleDescription(), enabled=child.isEnabled())
                if child.isCheckable():
                    one["on"] = child.isChecked()
                for more in ("detail", "note", "look"):
                    if getattr(child, more, ""):
                        one[more] = getattr(child, more)
            if isinstance(child, QLineEdit):
                one.update(text=child.text(), hint=child.placeholderText(), name=child.accessibleName())
            if isinstance(child, kit.Drop):
                one.update(items=[child.itemText(n) for n in range(child.count())], now=child.currentIndex(), text=child.currentText(), name=child.accessibleName())
            if isinstance(child, kit.Gauge):
                one["part"] = child.part
            out.append(one)
            if not isinstance(child, (QAbstractButton, kit.Drop, QLineEdit)):
                walk(child)

    walk(window)
    return out


def stops(window):
    """Where Tab goes, one after the other: kind and place of each."""
    places, out = {}, []
    for child in window.findChildren(QWidget):
        at = child.mapTo(window, child.rect().topLeft())
        places[child] = [type(child).__name__, at.x(), at.y(), child.width(), child.height()]
    for _ in range(100):
        window.focusNextChild()
        now = window.focusWidget()
        if now is None or out and places.get(now) == out[0]:
            break
        out.append(places[now])
    window.area.verticalScrollBar().setValue(0)
    return out


def show(one):
    world = dict(settings={}, connected=False, in_file=[], catalog=[], memory=FACTS, habits=[], model=False, reads=True, starts=False, homes=[], state="Listening")
    world.update(one["world"])
    KEYS.clear()
    KEYS.update(world.pop("keys", {}))
    vars(WORLD).update(world)
    d = Desk(one["dark"], one["s"], one["scheme"])
    d.listener.state = world["state"]
    d.listener.muted = d.listener.active = world["state"] == "No microphone"
    called.use(d.s.get("called"))
    # What a thread would find is there a moment later
    late = (lambda target: None) if one["then"] == "searching" else (lambda target: QTimer.singleShot(0, target))
    brain.threading = NS(Thread=lambda target, daemon=True: NS(start=lambda: late(target)))
    if one["then"] == "code":
        d.account.code, d.account.url = "ABCD1234", "https://office.example.com/link"
    page = one["page"]
    w = settings.Settings.__new__(settings.Settings) if isinstance(page, int) else welcome.Welcome.__new__(welcome.Welcome)
    if isinstance(page, int):
        w.__init__(d, page)
    else:
        w.__init__(d)
    w.setAttribute(Qt.WA_DontShowOnScreen)
    w.show()
    pump()
    if page == "w1" or page == "w2":
        w.page(1)
        pump()
    if page == "w2":
        w.plan, w.code = w.brain.plan, w.brain.code
        w.page(2)
        pump()
    then = one["then"]
    if then == "add":
        w.brain.adding = True
        w.brain.fill()
    elif then == "tell":
        w.brain.tell("Getting the list…")
    elif then == "name":
        w.naming = True
        w.page(w.now)
    elif then == "languages":
        w.languages()
    pump(0.12)
    return w


def picture(w):
    k = w.devicePixelRatioF()
    image = QImage(round(w.width() * k), round(w.height() * k), QImage.Format_ARGB32_Premultiplied)
    image.setDevicePixelRatio(k)
    image.fill(Qt.transparent)
    w.render(image)
    return image


KEPT = "Voice dark", "Voice dark below", "Plan is there", "AI at home", "AI adds one", "Memory light", "Welcome 1 light", "Welcome 2 dark", "Welcome 3 light", "Safety xenode", "General other"
only, facts, pictures = MORE.get("only"), [], []
for one in moments:
    if only and only not in one["name"]:
        continue
    w = show(one)
    bar = w.area.verticalScrollBar()
    fact = dict(
        name=one["name"], page=one["page"], dark=one["dark"], scheme=one["scheme"], s=one["s"], then=one["then"],
        world={k: v for k, v in one["world"].items()},
        size=[w.width(), w.height()], scroll=[bar.maximum(), bar.pageStep(), bar.isVisible()],
        tree=tree(w), intro=w.intro(), read=w.read(), choices=[[name, long] for name, long, _ in w.choices()],
    )
    facts.append(fact)
    pictures.append(picture(w))
    fact["stops"] = stops(w)
    pump()
    if bar.maximum() and one["name"] in ("Voice dark", "General dark", "Memory knows moves", "AI needs a key", "Plan is there"):
        bar.setValue(bar.maximum())
        pump()
        facts.append(dict(name=one["name"] + " below", like=one["name"], scrolled=bar.maximum()))
        pictures.append(picture(w))
    w.setAttribute(Qt.WA_DeleteOnClose, False)
    w.hide()
    w.deleteLater()
    pump(0.02)

if "reference" in sys.argv[3:]:
    for one, made in zip(moments, pictures):
        ground = QImage(made.size(), QImage.Format_RGB32)
        ground.fill(QColor("#6f7f95"))
        made.setDevicePixelRatio(1)
        p = QPainter(ground)
        p.drawImage(0, 0, made)
        p.end()
        ground.save(f"{OUT}/{one['name']}.png")
    print(len(pictures), "pictures with", theme.family() or "the typeface of Windows")
    sys.stdout.flush()
    os._exit(0)
if "some" in sys.argv[3:]:
    pictures = [one if fact["name"] in KEPT else None for fact, one in zip(facts, pictures)]
chosen = [(fact, one) for fact, one in zip(facts, pictures) if one]
pictures = [one for _, one in chosen]
many = 4
high = max(one.height() for one in pictures) + 2
wide = max(one.width() for one in pictures) + 2
rows = -(-len(pictures) // many)
sheet = QImage(wide * many, high * rows, QImage.Format_ARGB32_Premultiplied)
sheet.fill(Qt.transparent)
p = QPainter(sheet)
p.setCompositionMode(QPainter.CompositionMode_Source)
for n, (fact, image) in enumerate(chosen):
    x, y = n % many * wide, n // many * high
    fact["cell"] = [x, y, image.width(), image.height()]
    image.setDevicePixelRatio(1)
    p.drawImage(x, y, image)
p.end()
sheet.convertToFormat(QImage.Format_ARGB32).save(OUT + ".png")
open(OUT + ".json", "w", encoding="utf-8", newline="\n").write("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in facts) + "\n]\n")
print(len(facts), "moments,", sheet.width(), "x", sheet.height(), "at", MORE.get("scale", "1"), "with", theme.family() or "the typeface of Windows")
sys.stdout.flush()
os._exit(0)
