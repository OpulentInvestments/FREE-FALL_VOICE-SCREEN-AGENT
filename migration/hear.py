"""The ear of the live Python app with an invented microphone, an invented speech model and a clock of its own: which phrases it finds, when it has them
read, and what it tells.

    PYTHON -X utf8 -B migration/hear.py ROOT > migration/fixtures/phrases.json

ROOT is the folder of the Python app. No sound is recorded or played, and nobody is asked anything. The Rust ear gets the same pieces and has to do the
same after each step.

A piece is a list of steps. A number is a tenth of a second of sound: how loud the voice is, or 0 for silence. The others have a name:
  ["answer", {text, sure, latin, excuse}]   the words of what is being read are there
  ["answers", [[text, sure], …]]            from now on they come at once, one after the other, the last one again and again
  ["so far", text], ["settles", yes]        what the server says on the way, and whether it lets the finished words come
  ["mine"]                                  the last phrase was meant for the app
  ["passes", seconds], ["close"]
"""

import json
import os
import random
import sys
import tempfile
import threading
import time
from array import array
from types import SimpleNamespace as NS

os.environ["LOCALAPPDATA"] = tempfile.mkdtemp(prefix="hear-")
ROOT = sys.argv[1]
sys.path[:0] = [ROOT]
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

from ffdrive import called, launcher, local_ear as L  # noqa: E402

START = {"paint": "paint-id", "spotify": "spotify-id", "youtube music": "ytm-id"}
launcher._start_apps = dict(START)
launcher._asked.append(1)
clock = NS(now=1000.0)
nap = time.sleep
L.time = NS(monotonic=lambda: clock.now, sleep=lambda seconds: None)


class Now:
    """A thread that has done its work as soon as it is started."""

    def __init__(self, target, args=(), daemon=None):
        self.work = lambda: target(*args)

    def start(self):
        self.work()


L.threading = NS(Thread=Now, Condition=threading.Condition)
SOUND = {}


def tone(level):
    if level not in SOUND:
        SOUND[level] = array("h", (level if n // 40 % 2 else -level for n in range(1600))).tobytes()
    return SOUND[level]


class Voice:
    def speech(self, frame, active):
        return any(frame)

    def reset(self):
        pass


class Far:
    """Somebody who gets the sound at once."""

    def __init__(self, stage, settles):
        self.stage, self.settles, self.excuse, self.apart = stage, settles, "", False
        self.words, self.lets, self.now = "", True, None

    def begin(self, frames):
        self.stage.log.append(["begin", len(frames)])

    def more(self, frame):
        if not self.stage.ear.now.apart:  # Python adds what is too quiet to be sent to the phrase before it. Nobody can want that
            self.stage.log.append(["more"])

    def so_far(self):
        return self.words

    def settle(self):
        self.stage.log.append(["settle", self.lets])
        return self.lets


class Stage:
    """An ear, and everything around it."""

    def __init__(self, about):
        clock.now = 1000.0
        called.use(about.get("called", "Ada"))
        self.log, self.writing, self.auto, self.mine = [], False, None, False
        self.gate, self.answer, self.latin = threading.Semaphore(0), None, ""
        self.far = Far(self, about["far"] == "settles") if about.get("far") else None
        names = about.get("names", [])
        self.ear = L.Ear(Voice(), lambda event, **more: self.log.append([event, more]), lambda: names, about.get("pause", L.PAUSE), self.far)
        self.ear.latin, self.ear.owned = lambda: self.latin, self.owned
        self.worker = threading.Thread(target=self.ear.work, args=(self.write,), daemon=True)
        self.worker.start()

    def owned(self):
        mine, self.mine = self.mine, False
        return mine

    def write(self, pcm, names):
        ear = self.ear
        self.log.append(["reads", len(pcm) // L.FRAME, list(names), ear.rank, bool(self.far and self.far.apart)])
        if self.auto is None:
            self.writing = True
            self.gate.acquire()
            answer = self.answer
        else:
            text, sure = self.auto.pop(0) if len(self.auto) > 1 else self.auto[0]
            answer = dict(text=text, sure=sure)
        self.latin = answer.get("latin", "")
        if self.far:
            self.far.excuse = answer.get("excuse", "")
        return answer["text"], answer["sure"]

    def quiet(self):
        """Wait until the ear does nothing any more, or waits for words."""
        while True:
            with self.ear.news:
                if self.writing or not self.ear.busy and not self.ear.job():
                    return
            nap(0.0002)

    def do(self, step):
        self.log = []
        if isinstance(step, int):
            clock.now += 0.1
            self.ear.feed(tone(step))
        else:
            name, *more = step
            if name == "answer":
                if self.writing:
                    self.answer, self.writing = more[0], False
                    self.gate.release()
            elif name == "answers":
                self.auto = [list(one) for one in more[0]]
            elif name == "so far":
                self.far.words = more[0]
            elif name == "settles":
                self.far.lets = more[0]
            elif name == "mine":
                self.mine = True
            elif name == "passes":
                clock.now += more[0]
            elif name == "close":
                self.ear.close()
        self.quiet()
        return self.log

    def end(self):
        self.ear.close()
        while self.worker.is_alive():
            if self.writing:
                self.answer, self.writing = dict(text="", sure=0.0), False
                self.gate.release()
            nap(0.0002)


# ---- the pieces of the Python tests

V, Q = 4097, 0
P = L.PAUSE
PAINT = ["Open Paint.", 0.9]


def told(*answers):
    return ["answers", [list(one) if isinstance(one, tuple) else [one, 0.9] for one in answers]]


def phrase(voice=4, quiet=P, level=V):
    return [level] * voice + [Q] * quiet


def tested():
    low = phrase(8, level=512)
    yield "the words are ready when the phrase is over", {}, [told("Open Paint."), *[Q] * 5, *phrase(), *[Q] * 5]
    for word in ("Stop.", "Wait!", "Cancel that.", "Stop. Stop. Stop."):
        yield "stop does not wait for the end of the phrase", {}, [told(word), *phrase(4, 9)]
    yield "what follows a quick stop is a phrase of its own", {}, [told("Stop.", "Open Edge."), *phrase(4, 3), *phrase(9)]
    for words in ("Scroll down.", "Go back.", "Close this tab.", "Open Notepad.", "Open the second video."):
        yield "a command that every screen knows ends sooner", {}, [told(words), *phrase(6, 9)]
    yield "a short pause inside a sentence does not cut it", {}, [told("Open Notepad.", "Open Notepad and note milk."), *phrase(4, 3), *phrase(4)]
    yield "an unfinished sentence gets more time", {}, [told("Open Notepad and", "Open Notepad and note milk."), *phrase(4, P + 3), *phrase(4)]
    yield "an unfinished sentence, and nothing comes", {}, [told("Open Notepad and"), *phrase(6, L.WAIT)]
    for noise in (("", 0), (". . .", 0.7), ("Open Edge.", 0.2)):
        yield "noise is not a command", {}, [told(noise), *phrase(4)]
    yield "a click", {}, [told("Open Paint."), V, *[Q] * 8]
    yield "a voice in the background is not the user", {}, [told("Add salt.", "Open the door.", "Now eggs."), *phrase(), *low, *phrase()]
    yield "nobody louder was there", {}, [told("Open Paint."), *low]
    yield "its name counts from any distance", {}, [told("Add salt.", "Freefall, open Paint."), *phrase(), *low]
    yield "its other name as well", {}, [told("Add salt.", "Hey Ada, open Paint."), *phrase(), *low]
    yield "stop counts from any distance", {}, [told("Add salt.", "Stop."), *phrase(), *low]
    for seconds in (3, 20):
        yield "a weak voice is not locked out after a loud one", {}, [told("Add salt.", "Open Paint."), *phrase(), ["passes", seconds], *low]
    slow = [*phrase(4, 12), *[V] * 4]
    yield "a longer pause", dict(pause=15), [told("Write to Asha.", "Write to Asha that I am late."), *slow, *[Q] * 15]
    yield "without it the sentence is cut", {}, [told("Write to Asha.", "Write to Asha that I am late."), *slow, *[Q] * 15]
    yield "a longer pause, and an unfinished sentence", dict(pause=15), [told("Write to", "Write to Asha."), *phrase(4, 18), *phrase(4, 15)]
    yield "stop never waits", dict(pause=40), [told("Stop."), *phrase(4, 9)]
    three = told("Please research", "Please research black", "Please research black holes.")
    yield "words are shown while somebody is still talking", {}, [three, *phrase(L.PEEK * 2 + 3)]
    yield "the first words are read after half a second", {}, [told("Please", "Please research", "Please research black holes."), *phrase(15)]
    yield "a very long phrase goes on as the next one", {}, [told("Open Paint."), *phrase(L.LONGEST + 20)]
    yield "a long phrase is cut where somebody breathes", {}, [told("Open Paint."), *phrase(100, 3), *phrase(120, 3), *phrase(30)]
    for frames in range(2, 3 * L.PEEK):
        yield "the last look always knows the names", dict(names=["Asha Rao"]), [told("Open Paint."), *phrase(frames)]
    yield "a closed microphone drops the phrase", {}, [told("Open Paint."), *[V] * 6, ["close"], ["passes", 1]]
    yield "a phrase that is too old", {}, [*phrase(), ["passes", 26], ["answer", dict(text="Open Paint", sure=0.9)], ["passes", 1]]
    yield "two, and the second one waits for too long", {}, [*phrase(), *phrase(), ["passes", 26], ["answer", dict(text="Open Paint", sure=0.9)], ["passes", 1]]
    yield "letters of a secret", {}, [*phrase(), ["answer", dict(text="எஸ் ஏ", sure=0.9, latin="S A")], ["passes", 1]]
    for excuse in ("Please say it slowly.", " ", ""):
        yield "why nothing was understood", dict(far="far"), [*phrase(), ["answer", dict(text="", sure=0.0, excuse=excuse)], ["passes", 1]]
    yield "dictation looks more often", {}, [told("Start dictation.", "Dear Asha", "Dear Asha I am", "Stop dictation.", "And that is all"), *phrase(6), *phrase(20), *phrase(8), *phrase(20)]
    yield "much quieter than the user is not sent", dict(far="settles"), [told("Open the mail"), *phrase(10, 8, 900), *sum(([["mine"], *phrase(10, 8, 8000)] for _ in range(4)), []), *phrase(10, 8, 900), *phrase(10, 8, 5000)]


# ---- pieces that nobody has thought of

SAID = """Open Notepad and write hello Asha|Open YouTube Music and play some jazz|Scroll down|Stop|Wait|Close this tab|Volume up|Tell her that I come tomorrow|What is on my screen
Open Paint|Type hello world|Start dictation|Stop dictation|Search for train times to Chennai|Hey Ada, open my mail|Freefall, stop|Cancel that|The code is 4 8 2 9|482 913|Go back|Play the second one
Asha-க்கு message அனுப்பு|YouTube திற|நிறுத்து|Notepad open பண்ணு|नीचे scroll करो|रुको|Chrome खोलकर नया tab खोलो|I will be home in the evening|and now the news at ten|Write to Asha that I am late, and""".replace("\n", "|").split("|")


def invented(dice):
    """One conversation. Which step comes next depends on what the ear does, so it is played while it is written."""
    far = dice.choice([None, "far", "settles", "settles"])
    about = dict(far=far, pause=dice.choice([5, 5, 5, 5, 10, 15]), called=dice.choice(["Ada", "", "Leo"]), names=dice.choice([[], ["Asha Rao", "Ravi"]]))
    stage, steps, logs = Stage(about), [], []

    def do(step):
        steps.append(step)
        logs.append(stage.do(step))

    slow = dice.choice([0.05, 0.3, 0.3, 0.7])  # how likely the words are there after each tenth of a second
    try:
        for _ in range(dice.randint(2, 6)):
            words, level = dice.choice(SAID).split(), dice.choice([8000, 8000, 7000, 3000, 900])
            runs = [(dice.choice([1, 2, 4, 6, 9, 15]), dice.choice([1, 2, 3, 4])) for _ in range(dice.choice([0, 0, 1, 2]))] + [(dice.choice([1, 2, 5, 8, 12]), dice.choice([5, 8, 14, 20]))]
            total, gone = sum(voice for voice, _ in runs), 0
            for voice, quiet in runs:
                for n in range(voice + quiet):
                    gone += n < voice
                    some = " ".join(words[: max(1, round(len(words) * gone / total))]) if dice.random() < 0.9 else dice.choice(["", "ம்", "7", "Okay"])
                    if far == "settles" and dice.random() < 0.3:
                        do(["so far", some])
                    do(level if n < voice else 0)
                    if stage.writing and dice.random() < slow:
                        answer = dict(text=some + dice.choice(["", ".", "."]), sure=dice.choice([0.9, 0.9, 0.9, 0.4, 0.2]))
                        if dice.random() < 0.08:
                            answer = dict(text="", sure=0.0, excuse=dice.choice(["", " ", "Please say it slowly."]))
                        elif dice.random() < 0.05:
                            answer["latin"] = "T I 7"
                        do(["answer", answer])
            if dice.random() < 0.4:
                do(["mine"])
            if dice.random() < 0.15:
                do(["passes", dice.choice([5, 19, 30, 200])])
            if far == "settles" and dice.random() < 0.1:
                do(["settles", dice.random() < 0.5])
        for _ in range(4):
            if stage.writing:
                do(["answer", dict(text="Open Paint", sure=0.9)])
    finally:
        stage.end()
    return about, steps, logs


def shown(title, about, steps, logs):
    return dict(title=title, about=about, steps=steps, log={n: log for n, log in enumerate(logs) if log})


def main():
    out = []
    for title, about, steps in tested():
        stage = Stage(about)
        out.append(shown(title, about, steps, [stage.do(step) for step in steps]))
        stage.end()
        finals = [event[1]["text"] for log in out[-1]["log"].values() for event in log if event[0] == "final"]
        print(title, "->", finals, file=sys.stderr)
    many = int(sys.argv[2]) if len(sys.argv) > 2 else 90
    for n in range(many):
        out.append(shown(f"invented {n}", *invented(random.Random(n))))
    print("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False, separators=(",", ":")) for one in out) + "\n]")


main()
sys.stdout.flush()
os._exit(0)
