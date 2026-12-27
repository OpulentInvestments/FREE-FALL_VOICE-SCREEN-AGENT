"""Lets the live Python app read invented pictures, for crates/reading:

    python -B migration/reading.py ROOT MODELS > migration/fixtures/reading.json     # and reading.png beside it
    python -B migration/reading.py ROOT MODELS PROGRAM [SEED] [MANY]                 # random pictures: Python here, Rust there

ROOT is the folder of the Python app, MODELS the one with the two networks, PROGRAM the example `compare` of the crate. It needs the Python of the
app, with OpenCV, ONNX Runtime and Pillow. Every picture is made here, out of invented words. Nothing of the screen is looked at.
"""

import base64
import hashlib
import json
import os
import random
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT, MODELS = sys.argv[1:3]
sys.path.insert(0, ROOT)
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

import cv2  # noqa: E402
import numpy as np  # noqa: E402
from ffdrive import reading  # noqa: E402
from PIL import Image, ImageDraw, ImageFont  # noqa: E402

reading.FOLDER = Path(MODELS)
HOW = dict(area=cv2.INTER_AREA, linear=cv2.INTER_LINEAR, cubic=cv2.INTER_CUBIC)
FONTS = "segoeui.ttf segoeuib.ttf arial.ttf consola.ttf times.ttf georgia.ttf verdana.ttf comic.ttf impact.ttf calibri.ttf tahoma.ttf".split()
OTHERS = "Nirmala.ttc"  # letters that the networks do not know: both have to make the same nothing of them
WORDS = (
    "Send Reply Archive Settings Today Friday 25 December 10:00 Total 1,240.50 € 42% Asha Rao Ravi meeting lunch Open Save as Cancel OK Level 7 Score: 128 +5 -3 12/27 9.81 8 0 1 B8 lO0 Über Äpfel "
    "naïve café £3.50 100° x×y The quick brown fox jumps over lazy dogs Continue Next Back Play Pause 3:45 / 12:07 Search the web Type a message… Inbox (3) New tab user_name #tag @home"
).split(" ")
TAMIL, HINDI = "வணக்கம் இன்று நன்றி அனுப்பு".split(), "नमस्ते आज धन्यवाद भेजें".split()


def noise(seed, count):
    """The same numbers in every language: 0 to 255."""
    out, x = bytearray(count), seed
    for n in range(count):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out[n] = x >> 16 & 255
    return bytes(out)


def dots(seed, wide, high):
    return np.frombuffer(noise(seed, wide * high * 3), np.uint8).reshape(high, wide, 3)


# ---- sizes and parts


def sizes():
    """(how, old width and height, new ones). What `lines` and `where` ask for, and what lies at the edges of the rules."""
    pick = random.Random(4)
    line = lambda h, w: (w, h, max(1, round(48 * w / h)), 48)  # noqa: E731
    out = [("area", *line(h, w)) for h, w in [(49, 10), (50, 200), (57, 61), (72, 96), (96, 200), (100, 33), (144, 90), (192, 64)]]
    out += [("area", *line(pick.randint(49, 160), pick.randint(1, 300))) for _ in range(8)]
    out += [("area", *one) for one in [(300, 40, 288, 64), (200, 250, 192, 256), (128, 96, 64, 48), (90, 120, 30, 40), (64, 64, 64, 32), (40, 300, 64, 288)]]
    out += [("linear", *one) for one in [(120, 40, 256, 96), (10, 7, 32, 32), (200, 100, 320, 160), (1, 1, 32, 32), (33, 1, 64, 32), (320, 60, 320, 64), (128, 64, 64, 32), (90, 77, 224, 192), (5, 200, 32, 320)]]
    out += [("cubic", *line(h, w)) for h, w in [(20, 60), (31, 77), (47, 100), (12, 50), (9, 30), (24, 40), (33, 21), (5, 9), (3, 32), (2, 11), (1, 5), (22, 3), (40, 1), (16, 30), (48, 70)]]
    return out


def size(how, w, h, W, H):
    seed = w * 7919 + h * 104729 + W
    new = cv2.resize(dots(seed, w, h), (W, H), interpolation=HOW[how])
    told = base64.b64encode(new.tobytes()).decode() if how == "cubic" else hashlib.sha256(new.tobytes()).hexdigest()
    return [how, w, h, W, H, seed, told]


def parts():
    out, pick = [], random.Random(8)
    for n in range(40):
        w, h, limit = pick.randint(1, 60), pick.randint(1, 40), pick.choice((20, 60, 100, 130, 170))
        on = np.frombuffer(noise(n + 1, w * h), np.uint8).reshape(h, w) < limit
        out.append([w, h, limit, n + 1, found(on)])
    return out


def found(on):
    count, _, stats, _ = cv2.connectedComponentsWithStats(on.astype(np.uint8))
    return [[int(l), int(t), int(l + a), int(t + b), int(size)] for l, t, a, b, size in stats[1:count]]


def orders():
    out, pick = [], random.Random(15)
    for n in range(60):
        rows = [pick.randint(0, 300) for _ in range(pick.randint(1, 5))]
        boxes = []
        for _ in range(pick.randint(0, 14)):
            l, t, w, h = pick.randint(0, 500), pick.choice(rows) + pick.randint(-6, 6), pick.randint(1, 120), pick.randint(6, 40)
            boxes.append((l, t, l + w, t + h))
        out.append([boxes, reading.in_order(boxes)])
    return out


# ---- texts


def font(pick, size, other=False):
    return ImageFont.truetype("C:/Windows/Fonts/" + (OTHERS if other else pick.choice(FONTS)), size)


def page(pick, kind=None):
    """Words of every size and colour, as they stand in windows. Blue, green, red."""
    kind = kind or pick.choice(("field", "field", "window", "page"))
    w, h = dict(field=(pick.randint(20, 330), pick.randint(12, 90)), window=(pick.randint(100, 620), pick.randint(60, 380)), page=(pick.randint(700, 1300), pick.randint(300, 800)))[kind]
    dark = pick.random() < 0.4
    back = tuple(pick.randint(0, 60) if dark else pick.randint(200, 255) for _ in range(3))
    ink = tuple(pick.randint(170, 255) if dark else pick.randint(0, 90) for _ in range(3))
    picture = Image.new("RGB", (w, h), back)
    pen, y = ImageDraw.Draw(picture), pick.randint(0, 12)
    while y < h - 6:
        size, x, extra = pick.choice((9, 10, 11, 12, 13, 14, 15, 16, 18, 20, 24, 30, 40, 56, 80)), pick.randint(0, 30), pick.random()
        words = TAMIL if extra < 0.04 else HINDI if extra < 0.08 else WORDS
        letters = font(pick, size, words is not WORDS)
        while x < w - 10:
            text = " ".join(pick.choice(words) for _ in range(pick.randint(1, 5)))
            if pick.random() < 0.2:
                pen.rectangle((x - 4, y - 2, x + size * len(text) // 2, y + size + 6), fill=tuple(pick.randint(0, 255) for _ in range(3)))
            pen.text((x, y), text, font=letters, fill=ink)
            x += int(pen.textlength(text, font=letters)) + pick.randint(8, 160)
            if pick.random() < 0.3:
                break
        y += int(size * pick.uniform(1.1, 2.6))
    return np.asarray(picture)[..., ::-1].copy()


def chosen():
    """The pictures that are kept: one of each kind of thing that has to be read."""
    pick = random.Random(27)

    def one(w, h, lines, back=(255, 255, 255), ink=(20, 20, 24)):
        picture = Image.new("RGB", (w, h), back)
        pen = ImageDraw.Draw(picture)
        for text, x, y, size, name in lines:
            pen.text((x, y), text, font=ImageFont.truetype("C:/Windows/Fonts/" + name, size), fill=ink)
        return np.asarray(picture)[..., ::-1].copy()

    sun = "segoeui.ttf"
    yield "a word", one(120, 40, [("Send", 12, 6, 20, sun)])
    yield "one number, large", one(90, 90, [("7", 28, 4, 60, "arial.ttf")])
    yield "light on dark", one(260, 48, [("Score: 128", 10, 8, 24, sun)], (18, 20, 30), (240, 240, 250))
    yield "small letters", one(300, 60, [("Meeting with Asha Rao at 10:00", 6, 6, 12, sun), ("Lunch with Ravi, 25 December", 6, 30, 11, "tahoma.ttf")])
    yield "numbers", one(320, 120, [("1,240.50", 10, 6, 28, "consola.ttf"), ("-3.5%", 190, 6, 28, "consola.ttf"), ("12/27  3:45", 10, 60, 28, "arial.ttf")])
    yield "eights and Bs", one(220, 50, [("B8 8B O0 lI1", 8, 8, 24, "arial.ttf")])
    yield "marks above letters", one(300, 50, [("Über Äpfel naïve café", 8, 8, 24, sun)])
    yield "signs", one(300, 50, [("€ £3.50 100° x×y ÷2", 8, 8, 24, sun)])
    yield "several lines and columns", one(520, 220, [(f"{name} {n}", 14 + 170 * k, 12 + 48 * n, 20, sun) for n in range(4) for k, name in enumerate(("Inbox", "Friday", "Total"))])
    yield "nothing", one(200, 80, [])
    yield "letters that it does not know", one(300, 60, [("வணக்கம் नमस्ते", 8, 8, 26, OTHERS)])
    yield "a large headline", one(640, 130, [("Freight 4096", 10, 4, 96, "impact.ttf")])
    for n in range(20):
        yield f"mixed {n + 1}", page(pick, "field" if n % 3 else "window")
    yield "a page", page(pick, "page")


def told(picture, digits):
    return [[text, [int(n) for n in box], sure] for text, box, sure in reading.texts(picture, digits)]


def kept():
    """All of them in one picture, one below the other."""
    all_ = list(chosen())
    wide = max(one.shape[1] for _, one in all_)
    sheet, out, top = [], [], 0
    for name, one in all_:
        h, w = one.shape[:2]
        line = np.zeros((h, wide, 3), np.uint8)
        line[:, :w] = one
        sheet.append(line)
        out.append(dict(name=name, place=[0, top, w, top + h], boxes=[[int(n) for n in box] for box in reading.where(one)], texts=told(one, False), numbers=told(one, True)))
        top += h
    cv2.imwrite(str(Path(__file__).parent / "fixtures/reading.png"), np.concatenate(sheet), [cv2.IMWRITE_PNG_COMPRESSION, 9])
    return out


def fixtures():
    print(json.dumps(dict(sizes=[size(*one) for one in sizes()], parts=parts(), orders=orders(), pictures=kept()), ensure_ascii=False, separators=(",", ":")).replace('{"name"', '\n{"name"'))


# ---- random pictures, both at the same time


def compare(program, seed, many):
    pick = random.Random(seed)
    folder = Path(tempfile.mkdtemp())

    def rust(what, pictures):
        (folder / "in").write_bytes(b"".join(struct.pack("<2I", one.shape[1], one.shape[0]) + one.tobytes() for one in pictures))
        done = subprocess.run([program, what, str(folder / "in"), str(folder / "out")], capture_output=True, text=True)
        assert done.returncode == 0, done.stderr
        print("  Rust:", " · ".join(done.stderr.split("\n")))
        return [json.loads(line) for line in (folder / "out").read_text("utf-8").splitlines()]

    pictures = [page(pick) for _ in range(many)]
    began = time.perf_counter()
    reading.warm()
    print(f"  Python: warm after {(time.perf_counter() - began) * 1000:.0f} ms")
    for what in ("texts", "digits"):
        theirs, took = [], time.perf_counter()
        for one in pictures:
            theirs.append(([[int(n) for n in box] for box in reading.where(one)], told(one, what == "digits")))
        print(f"  Python: {(time.perf_counter() - took) * 1000:.1f} ms")
        same = lines = exact = 0
        far = 0.0
        for (boxes, texts), (mine, read) in zip(theirs, rust(what, pictures)):
            fine = boxes == mine and [one[:2] for one in texts] == [one[:2] for one in read]
            same, lines = same + fine, lines + len(texts)
            if not fine:
                print("  not the same:", [one for one in zip(texts, read) if one[0][:2] != one[1][:2]][:3], len(boxes), len(mine))
            for a, b in zip(texts, read):
                far, exact = max(far, abs(a[2] - b[2])), exact + (np.float32(a[2]) == np.float32(b[2]))
        print(f"{what}: {same} of {many} pictures the same, {lines} lines, how sure: {far:.6f} apart at most, the same to the last bit in {exact}")


if len(sys.argv) > 3:
    compare(sys.argv[3], int(sys.argv[4]) if len(sys.argv) > 4 else 1, int(sys.argv[5]) if len(sys.argv) > 5 else 20)
else:
    fixtures()
