"""Lets the live Python app look at invented pictures (reflex.py: what stands out, what changes, colours, sizes), and writes down what it finds:

    python -B migration/sight.py ROOT > migration/fixtures/reflex-sight.json

ROOT is the folder of the Python app. The pictures are written down as a few steps to paint them. The Rust tests paint the same ones.
"""

import json
import random
import sys
import zlib

sys.path.insert(0, sys.argv[1])
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

import cv2  # noqa: E402
import numpy as np  # noqa: E402

from ffdrive import reading, reflex  # noqa: E402


# ---- pictures, painted in the same way on both sides


def noise(high, wide, seed):
    """A number of 32 bits for each colour of each dot."""
    y, x, c = np.meshgrid(np.arange(high, dtype=np.uint64), np.arange(wide, dtype=np.uint64), np.arange(3, dtype=np.uint64), indexing="ij")
    most = np.uint64(0xFFFFFFFF)
    h = (x * np.uint64(73856093) ^ y * np.uint64(19349663) ^ c * np.uint64(83492791) ^ np.uint64(seed * 2654435761 & 0xFFFFFFFF)) & most
    h ^= h >> np.uint64(13)
    h = h * np.uint64(0x5BD1E995) & most
    return h ^ h >> np.uint64(15)


def paint(wide, high, steps):
    px = np.zeros((high, wide, 3), np.uint8)
    for kind, *more in steps:
        if kind == "fill":
            l, t, r, b, colour = more
            px[t:b, l:r] = colour
        elif kind == "noise":  # every colour of every dot goes up or down by at most so much
            seed, most = more
            px = np.clip(px.astype(np.int32) + (noise(high, wide, seed) % np.uint64(2 * most + 1)).astype(np.int32) - most, 0, 255).astype(np.uint8)
        elif kind == "dust":  # one dot of so many has this colour
            seed, one_of, colour = more
            px[noise(high, wide, seed)[:, :, 0] % np.uint64(one_of) == 0] = colour
        elif kind == "slope":  # each colour changes from the left to the right and downwards
            across, down = more
            y, x = np.meshgrid(np.arange(high), np.arange(wide), indexing="ij")
            px = np.stack([(px[:, :, c].astype(np.int32) + x * across[c] // 16 + y * down[c] // 16) & 255 for c in range(3)], 2).astype(np.uint8)
    return px


rng = random.Random(27)
NAMES = [name for _, name in reflex.HUES] + list(reflex.SAME) + ["white", "gray", "black", "brown"]


def colour():
    return [rng.randrange(256) for _ in range(3)]


def picture(wide=None, high=None, kinds=("plain", "plain", "noisy", "dusty", "wild", "words")):
    """How to paint something that looks a little like a page."""
    wide, high = wide or rng.choice((7, 30, 63, 64, 65, 120, 200, 317)), high or rng.choice((5, 24, 40, 77, 128, 190))
    kind = rng.choice(kinds)
    steps = [["fill", 0, 0, wide, high, colour()]]
    if kind == "wild":
        steps.append(["slope", [rng.randrange(-60, 61) for _ in range(3)], [rng.randrange(-60, 61) for _ in range(3)]])
    for _ in range(rng.randrange(0, 14 if kind != "words" else 40)):
        l, t = rng.randrange(wide), rng.randrange(high)
        w, h = (rng.randrange(1, max(2, wide // 2)), rng.randrange(1, max(2, high // 2))) if kind != "words" else (rng.randrange(1, 5), rng.randrange(1, 12))
        shade = colour()
        steps.append(["fill", l, t, min(wide, l + w), min(high, t + h), shade])
        if rng.random() < 0.3 and w > 6 and h > 6:  # only a frame
            steps.append(["fill", l + 2, t + 2, min(wide, l + w - 2), min(high, t + h - 2), steps[0][5]])
    if kind == "noisy":
        steps.append(["noise", rng.randrange(1000), rng.choice((2, 9, 40))])
    if kind == "dusty":
        steps.append(["dust", rng.randrange(1000), rng.choice((2, 3, 9, 60, 400)), colour()])
    return wide, high, [one for one in steps if one[0] != "fill" or one[1] < one[3] and one[2] < one[4]]


def crc(array):
    return zlib.crc32(np.ascontiguousarray(array).tobytes())


def main():
    out = {}
    # all colours there are
    grid = np.stack(np.meshgrid(np.arange(256), np.arange(256), indexing="ij"), 2).astype(np.uint8)
    out["hsv"] = [crc(cv2.cvtColor(np.dstack([np.full((256, 256), b, np.uint8), grid]), cv2.COLOR_BGR2HSV)) for b in range(256)]
    out["names"] = [zlib.crc32("|".join(",".join(reflex.names_of((r, g, b))) for g in range(0, 256, 3) for b in range(0, 256, 5)).encode()) for r in range(256)]
    out["called"] = []
    for _ in range(4000):
        rgb, text = tuple(colour()), rng.choice(("", "dark ", "light ", "pale-", "Dark ")) + rng.choice(NAMES)
        if rng.random() < 0.1:
            text = "#" + "".join(rng.choice("0123456789abcdefg") for _ in range(rng.choice((3, 6, 6, 5))))
        if rng.random() < 0.3 and text.startswith("#") and (one := reflex.parsed(text)):
            rgb = tuple(max(0, min(255, part + rng.randrange(-40, 41))) for part in one)
        out["called"].append([list(rgb), text, reflex.called(rgb, text), str(reflex.Color(rgb))])
    cases = out["pictures"] = []
    for n in range(700):
        wide, high, steps = picture()
        px = paint(wide, high, steps)
        l, r = sorted(rng.sample(range(wide + 1), 2))
        t, b = sorted(rng.sample(range(high + 1), 2))
        if rng.random() < 0.5:
            l, t, r, b = 0, 0, wide, high
        part = px[t:b, l:r]
        one = dict(wide=wide, high=high, steps=steps, part=[l, t, r, b])
        base = reflex.ground(part)
        mask = reflex.apart(part, base)
        one["ground"], one["variety"], one["apart"] = base, reflex.variety(part), crc(mask)
        least, join = rng.choice((2, 4, 6, 8, 7.5)), rng.choice((0, 1, 2, 2, 2, 4))
        boxes = reflex.blobs(mask, least, join)
        one["blobs"] = [least, join, boxes]
        one["whole"] = reflex.whole(boxes, mask)
        one["order"] = reading.in_order(one["whole"])
        one["ink"] = reflex.ink(part)
        line = reflex.line_of(part)
        one["line"] = None if line is None else [line.shape[1], line.shape[0], crc(line)]
        name = rng.choice(NAMES) if rng.random() < 0.8 else "#" + "".join(rng.choice("0123456789abcdef") for _ in range(6))
        name = rng.choice(("", "", "dark ", "light ")) + name if name[0] != "#" else name
        one["only"] = [name, crc(reflex.only(part, name))]
        other = paint(wide, high, [*steps, ["noise", n, rng.choice((1, 12, 30))], *([["fill", l, t, r, b, colour()]] if rng.random() < 0.3 else [])])
        most = rng.choice((1, 10, 14, 24))
        one["between"] = [n, most, crc(reflex.between(px, paint(wide, high, [*steps, ["noise", n, 16]]), most))]
        del other
        cases.append(one)
    # smaller copies
    sizes = out["smaller"] = []
    for n in range(260):
        wide, high = rng.randrange(20, 420), rng.randrange(20, 300)
        if n % 4 == 0:
            by = rng.choice((2, 3, 4, 5))
            to = rng.randrange(5, 120), rng.randrange(5, 90)
            wide, high = to[0] * by, to[1] * (by if n % 8 else rng.choice((2, 3)))
        else:
            to = rng.randrange(1, wide + 1), rng.randrange(1, high + 1)
            if n % 4 == 1:
                k = rng.uniform(0.2, 1)
                to = max(1, round(wide * k)), max(1, round(high * k))
        _, _, steps = picture(wide, high, ("noisy", "wild", "dusty"))
        px = paint(wide, high, steps)
        sizes.append(dict(wide=wide, high=high, steps=steps, to=to, dots=crc(cv2.resize(px, to, interpolation=cv2.INTER_AREA))))
    # many small things
    many = out["many"] = []
    for n in range(12):
        steps = [["fill", 0, 0, 640, 400, [40, 40, 40]], ["dust", n, (3, 9, 40, 200)[n % 4], [250, 250, 250]]]
        mask = reflex.apart(paint(640, 400, steps), (40, 40, 40))
        for join in (0, 1, 2):
            boxes = reflex.blobs(mask, 1, join)
            many.append(dict(steps=steps, join=join, count=len(boxes), boxes=zlib.crc32(json.dumps(boxes).encode())))
    print(json.dumps(out, default=lambda one: one.tolist() if hasattr(one, "tolist") else str(one)).replace('{"wide"', '\n{"wide"'))


main()
