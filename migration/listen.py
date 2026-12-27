"""Plays the scenes of migration/listening.py with the live Python classes, against a speech service that is invented: it answers on 127.0.0.1 and writes
down what it gets. Nothing is heard, sent or paid.

    PYTHON -X utf8 -B migration/listen.py ROOT [part of a title] > migration/fixtures/ear-lines.json

ROOT is a copy of the Python app. crates/ear/tests/lines.rs plays the same against the same service, and has to do the same after each step.

After each step stands what it gave, what the service got meanwhile (texts as they are, sound as [how many messages, bytes, crc32]), what the user was told,
and what this PC was asked. `loose`: the service hangs up again and again, so nobody can say how often the ear has got through to it.
"""

import json
import logging
import os
import sys
import tempfile
import threading
import time
from types import SimpleNamespace as NS
from zlib import crc32

os.environ.update(LOCALAPPDATA=tempfile.mkdtemp(prefix="listen-"), APPDATA=tempfile.mkdtemp(prefix="listen-"))
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [sys.argv[1], HERE, os.path.join(HERE, "groups")]
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

from ffdrive import called, far_ear as F, launcher, local_ear as L, sarvam_ear as S  # noqa: E402
from listening import scenes  # noqa: E402
from sound import noise  # noqa: E402
from websockets.sync.server import serve  # noqa: E402

launcher._start_apps = {}
launcher._asked.append(1)
called.use("Ada")
logging.getLogger("websockets.server").disabled = True  # a line that is cut is no news here
REST = 0.06  # so long nothing may happen until a step is over
clock = NS(now=1000.0)
L.time = NS(monotonic=lambda: clock.now, sleep=lambda seconds: None)  # the ear has a clock of its own, the lines have the real one


class Service:
    """Sarvam, the gateway of the plan, or a server of one's own."""

    def __init__(self, who, says):
        self.who, self.says, self.port = who, dict(says), 0
        self.heads, self.lines, self.got, self.at, self.lock = [], [], [], time.monotonic(), threading.Lock()
        self.many = 0
        self.comes()

    def comes(self):
        self.server = serve(self.talk, "127.0.0.1", self.port, compression=None, process_request=self.greeted, max_size=None)
        self.port = self.server.socket.getsockname()[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def goes(self):
        self.server.shutdown()
        self.hang_up(0)

    def hang_up(self, code):
        for line in self.lines:
            if code:
                line.close(code, "")
            else:
                try:
                    line.socket.shutdown(2)
                except OSError:
                    pass
        self.lines.clear()

    def note(self, what):
        with self.lock:
            self.got.append(what)
            self.at = time.monotonic()

    def greeted(self, line, request):
        head = [request.path, request.headers["api-subscription-key" if self.who == "sarvam" else "Authorization"]]
        if head not in self.heads:
            self.heads.append(head)
        self.at = time.monotonic()
        if status := self.says.get("status"):
            return line.respond(status, "no")

    def talk(self, line):
        self.many += 1
        self.lines.append(line)
        turns, phrases = [], {}
        own = self.who == "server"
        line.send(self.says.get("hello") or '{"event": "session.begin"}')
        if code := self.says.get("code"):
            return line.close(code, "")
        for message in line:
            self.note(message)
            if isinstance(message, bytes):
                if own:
                    phrases[int.from_bytes(message[:4], "little")] += len(message) - 4
                    continue
                turns[-1] += len(message)
                if live := self.says.get("live"):
                    line.send(json.dumps(dict(event="transcript.partial", utterance_idx=len(turns) - 1, text=live)))
                continue
            asked = json.loads(message)
            if "phrase" in asked and "look" not in asked:
                phrases[asked["phrase"]] = 0
            elif "look" in asked and not self.says.get("dumb"):
                words = self.says.get("words") or f"Words {asked.get('from', 0)} to {asked['to']} of {phrases[asked['phrase']]}"
                line.send(json.dumps(dict(look=asked["look"], **(dict(skipped=True) if self.says.get("skips") else dict(text=words)))))
            elif asked.get("event") == "speech_start":
                turns.append(0)
            elif asked.get("event") == "speech_end" and not self.says.get("dumb"):
                line.send(json.dumps(dict(event="transcript.final", utterance_idx=len(turns) - 1, text=self.words(turns[-1] / 16000))))

    def words(self, seconds):
        words = self.says.get("words") or f"Phrase of {seconds:.1f} seconds."
        return words if isinstance(words, str) else next(text for upto, text in words if seconds < upto)

    def took(self):
        """What has come since the last time. Sound that belongs together is one entry."""
        with self.lock:
            got, self.got = self.got, []
        out = []
        for one in got:
            if isinstance(one, str):
                out.append(one)
                continue
            head, sound = ([int.from_bytes(one[:4], "little")], one[4:]) if self.who == "server" else ([], one)
            if out and isinstance(out[-1], list) and out[-1][:-3] == head:
                many, size, crc = out[-1][-3:]
                out[-1] = [*head, many + 1, size + len(sound), crc32(sound, crc)]
            else:
                out.append([*head, 1, len(sound), crc32(sound)])
        return out


class Voice:
    def speech(self, frame, active):
        return any(frame)

    def reset(self):
        pass


def play(scene):
    says, near, times, who = scene.get("says", {}), scene.get("near", {}), scene.get("times", {}), scene["who"]
    service, pc, told = Service(who, says), [], []
    S.TRIES = tuple(times.get("tries", (0.3, 8.0, 60.0)))
    F.TRIES, F.BACK = S.TRIES[:2], times.get("back", 1.5)
    F.SLOW, S.SLOW = times.get("slow", 12.0), times.get("slow", 5.0)
    answers, up = {"call": ["", 0.0], "spell": ["", 0.0], **{key: near[key] for key in ("call", "spell") if key in near}}, dict(here=False, asked=False)

    class Windows:
        def __init__(self):
            pc.append(["recogniser"])

        def heard(self, kind, pcm):
            pc.append([kind, len(pcm)])
            return tuple(answers[kind])

        def close(self):
            pass

    class Model:
        latin = ""

        def __init__(self, slow, language):
            pc.append(["model", slow, language])
            if near["model"] == "broken" or near["model"] == "slow" and not slow:
                raise OSError("The speech model could not be loaded")

        def read(self, pcm, names):
            pc.append(["whole", len(pcm), list(names), self.words, self.asked()])
            self.latin = near.get("latin", "")
            return near["whole"], 0.9

        def close(self):
            pass

    F.indic_ear, real = NS(Indic=Model, SURE=F.indic_ear.SURE), F.indic_ear
    F.windows_ear, ways = NS(Windows=Windows, **{key: getattr(F.windows_ear, key) for key in ("LETTERS", "CALLS", "ALONE", "NATO", "DIGITS")}), F.windows_ear
    code, own = scene.get("code", "ta"), scene.get("words", [])
    kept, base = [], f"http://127.0.0.1:{service.port}"
    if who == "server":
        line = F.Line(base, "good", scene.get("address", ""), kept.append)
    else:
        line = (S.Line if who == "sarvam" else S.Gateway)("good", code, lambda: list(own), f"ws{base[4:]}/speech?")
    with tempfile.NamedTemporaryFile("w", encoding="utf-8", suffix=".txt", delete=False) as file:
        file.write("\n".join(own))
    far = F.Far(line, F.Near(code, lambda: "model" in near, Windows), code, lambda: up["here"], told.append)
    far.words, far.asked = file.name, lambda: up["asked"]
    sounds = {}

    def frames(name):
        if name not in sounds:
            seconds, level = scene["sounds"][name]
            pcm = noise(int(seconds * 32000), level, 1 + list(scene["sounds"]).index(name))
            sounds[name] = [pcm[at : at + 3200] for at in range(0, len(pcm), 3200)]
        return sounds[name]

    def still():
        """Wait until nothing goes on any more."""
        service.at = time.monotonic()
        while time.monotonic() - service.at < REST or not line.out.empty():
            time.sleep(0.004)

    def hear(script, about):
        """The whole ear: so many tenths of a second of voice (above 0) and of silence (below 0). What was told, and what was sent, after each of them."""
        events, out, fed = [], {}, 0
        ear = L.Ear(Voice(), lambda event, **more: events.append([event, more]), pause=about.get("pause", L.PAUSE), far=far)
        far.rank, far.hurry = lambda: ear.rank, ear.pressing
        worker = threading.Thread(target=ear.work, args=(far.read,), daemon=True)
        worker.start()
        for count in script:
            for _ in range(abs(count)):
                clock.now += 0.1
                ear.feed(noise(3200, 6000, 1000 + fed) if count > 0 else bytes(3200))
                while True:
                    still()
                    with ear.news:
                        if not ear.busy and not ear.job():
                            break
                if events or service.got:
                    out[fed] = [events[:], service.took()]
                    events.clear()
                fed += 1
        ear.close()
        worker.join(2)
        return out

    def act(name, *more):
        nonlocal far
        if name == "back":
            line.back(more[0])
            still()
            return None if scene["loose"] else line.up
        if name == "stream":
            first, *rest = frames(more[0])
            far.begin([first])
            for frame in rest:
                far.more(frame)
        elif name == "begin":
            far.begin(frames(more[0])[: more[1]])
        elif name == "more":
            for frame in frames(more[0])[more[1] : more[2]]:
                far.more(frame)
        elif name == "so far":
            return far.so_far()
        elif name == "settle":
            return far.settle()
        elif name == "read":
            how = more[1] if len(more) > 1 else {}
            far.rank, far.hurry, far.apart = lambda: how.get("rank", 0), lambda: how.get("hurry", False), how.get("apart", False)
            text, sure = far.read(b"".join(frames(more[0])[: how.get("frames")]), how.get("names", []))
            return [text, sure, far.latin, far.excuse]
        elif name == "spent":
            return round(getattr(line, "spent", lambda: 0.0)(), 6)
        elif name in up:
            up[name] = more[0]
        elif name == "windows":
            answers.update(more[0])
        elif name == "says":
            service.says.update(more[0])
        elif name == "hang up":
            service.hang_up(more[0])
        elif name == "server":
            getattr(service, more[0])()
        elif name == "hear":
            return hear(*more)
        else:
            raise ValueError(name)
        return None

    out = []
    for step in scene["steps"]:
        pc.clear(), told.clear()
        gave = act(*step)
        still()
        sent = service.took()
        asked = [["own words" if some == file.name else some for some in one] for one in pc]
        out.append([gave, None if scene["loose"] else sent, told[:], asked])
    F.indic_ear, F.windows_ear = real, ways
    far.close()
    service.goes()
    os.unlink(file.name)
    return dict(steps=out, heads=service.heads, many=None if scene["loose"] or says.get("status") else service.many, kept=kept)


def main():
    wanted, out = sys.argv[2] if len(sys.argv) > 2 else "", []
    for scene in scenes():
        if wanted not in scene["title"]:
            continue
        scene["loose"] = scene.get("loose", False) or bool(scene.get("says", {}).get("code")) and (scene["who"], scene["says"]["code"]) not in (("sarvam", 1003), ("plan", 4401), ("plan", 4402))
        began = time.monotonic()
        was = play(scene)
        print(f"{time.monotonic() - began:5.1f} s  {scene['who']:6}  {scene['title']}", file=sys.stderr, flush=True)
        out.append(dict(scene, was=was))
    print("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False, separators=(",", ":")) for one in out) + "\n]")


main()
sys.stdout.flush()
os._exit(0)
