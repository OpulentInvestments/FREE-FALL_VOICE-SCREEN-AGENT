"""What the live Python app hears in invented sound: how much each 32 ms of it are speech (Silero), and what the speech model writes.

    PYTHON -X utf8 -B migration/voices.py ROOT PARTS silero OUT           for crates/sound/tests/silero.rs
    PYTHON -X utf8 -B migration/voices.py ROOT PARTS words FOLDER OUT     the same as crates/sound/examples/voices.rs, for comparing the two

ROOT    a copy of the Python app
PARTS   the folder with `models`, `whisper` and `indic`
FOLDER  0.pcm, 1.pcm …: phrases as crates/sound/examples/say.rs writes them. Nothing is played.
"""

import json
import os
import random
import sys
import tempfile
import time
from pathlib import Path

os.environ.update(LOCALAPPDATA=tempfile.mkdtemp(), APPDATA=tempfile.mkdtemp())
ROOT, PARTS, WHAT = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
sys.path[:0] = [str(ROOT), str(Path(__file__).resolve().parent / "groups")]
NAMES = ["Settings", "Asha Rao", "Meera Shah", "Leo", "Spotify"]


def detector():
    from ffdesk import silero

    silero.FOLDER = PARTS / "whisper/Release"
    return silero.Silero(PARTS / "models/ggml-silero-v6.2.0.bin")


def vowel(size, level, seed):
    """Something like a voice: 120 to 220 beats a second through three hollows, only with sums and products, so that it is the same everywhere."""
    out, x, last = bytearray(), seed, [[0.0, 0.0] for _ in range(3)]
    hollows = [[(1.87, 0.94), (1.62, 0.93), (0.35, 0.9)], [(1.93, 0.96), (0.98, 0.92), (-0.1, 0.9)], [(1.9, 0.95), (1.75, 0.93), (0.55, 0.88)]]
    every, at = 73 + seed % 60, 0
    for n in range(size // 2):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        at += 1
        beat = ((x >> 12) % 200 - 100) / 4000.0
        if at >= every + n // 1600 % 3:
            at, beat = 0, 1.0
        total = 0.0
        for (one, two), past in zip(hollows[n // 4000 % 3], last):
            now = beat + one * past[0] - two * past[1]
            past[1], past[0] = past[0], now
            total += now
        value = int(total * level / 8.0)
        out += max(-32768, min(32767, value)).to_bytes(2, "little", signed=True)
    return bytes(out) + bytes(size % 2)


def silero():
    from sound import noise

    ear, dice, runs = detector(), random.Random(5), []
    for n in range(40):
        ear.reset()
        steps, active, kind = [], False, "noise"
        for _ in range(dice.randint(8, 30)):
            if dice.random() < 0.3:
                kind = dice.choice(["noise", "vowel", "vowel"])
            sound = [kind, dice.choice([3200, 3200, 3200, 640, 1024, 6400, 0, 1000]), dice.choice([0, 30, 300, 3000, 9000, 20000]), dice.randrange(1 << 30)]
            pcm = (noise if kind == "noise" else vowel)(*sound[1:])
            streak, pending = ear.streak, ear.pending
            ear_scores = []
            real = ear.scores
            ear.scores = lambda data: ear_scores.extend(real(data)) or ear_scores
            said = ear.speech(pcm, active)
            del ear.scores
            steps.append([sound, active, [round(float(one), 6) for one in ear_scores], said, ear.streak, len(ear.pending)])
            active = said if dice.random() < 0.8 else not said
        runs.append(steps)
    return runs


def words(folder):
    from ffdrive import indic_ear, launcher

    launcher._start_apps = {}
    indic_ear.ROOT = PARTS
    out = []
    began = time.perf_counter()
    model = indic_ear.Indic(language="en")
    print(f"loaded after {time.perf_counter() - began:.2f} s", file=sys.stderr)
    ear = detector()  # after the model: the other way round it cannot be loaded, as both bring a ggml-base.dll along
    many = len(list(folder.glob("*.pcm")))
    for n in range(many):
        pcm = (folder / f"{n}.pcm").read_bytes()
        ear.reset()
        scores = [round(float(one), 6) for one in ear.scores(pcm)]
        model.language = "en" if n % 4 else "ta"
        model.asked = lambda: n % 5 == 0
        began = time.perf_counter()
        text, sure = model.read(pcm, NAMES)
        out.append([scores, text, sure, model.latin, round(time.perf_counter() - began, 4)])
    model.close()
    return out


if WHAT == "silero":
    Path(sys.argv[4]).write_text(json.dumps(silero(), separators=(",", ":")), "utf-8")
else:
    Path(sys.argv[5]).write_text(json.dumps(words(Path(sys.argv[4])), ensure_ascii=False), "utf-8")
