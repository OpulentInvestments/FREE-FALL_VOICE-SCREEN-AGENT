"""Puts the pictures of the Python app and those of the Rust app beside each other, with the gap below, and says how many dots differ.

  python migration/beside.py THEIRS OURS TO

`OURS` comes from the test crates/desk/tests/reference.rs. Below: where they differ, six times as strong as it is.
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

CLEARLY = 16  # of 255, in one of the three colours


def share(gap, more):
    """How many of the dots are off by more than that, in percent."""
    worst = gap.split()
    worst = ImageChops.lighter(ImageChops.lighter(worst[0], worst[1]), worst[2])
    return 100 * sum(worst.histogram()[more + 1 :]) / (gap.width * gap.height), max(worst.getextrema())


def main(theirs, ours, to):
    to.mkdir(parents=True, exist_ok=True)
    face = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 26)
    rows = []
    for file in sorted(theirs.glob("*.png")):
        a, b = (Image.open(one / file.name).convert("RGB") for one in (theirs, ours))
        if a.size != b.size:
            rows.append((file.stem, a.size, b.size))
            continue
        gap = ImageChops.difference(a, b)
        clearly, most = share(gap, CLEARLY)
        at_all, _ = share(gap, 2)
        w, h, line, space = *a.size, 48, 24
        page = Image.new("RGB", (max(2 * w + space, 1100), 2 * line + 2 * h), "white")
        page.paste(a, (0, line))
        page.paste(b, (w + space, line))
        page.paste(gap.point(lambda one: min(255, one * 6)), (0, 2 * line + h))
        pen = ImageDraw.Draw(page)
        pen.text((4, 6), "Python", "black", face)
        pen.text((w + space + 4, 6), "Rust", "black", face)
        pen.text(
            (4, line + h + 6),
            f"{file.stem}: the gap, six times as strong. {clearly:.3f} % of the dots differ by more than {CLEARLY} of 255",
            "black",
            face,
        )
        page.quantize(256).save(to / file.name, optimize=True)
        rows.append((file.stem, a.size, clearly, at_all, most))
    for row in rows:
        if len(row) == 3:
            print(f"{row[0]:30} ANOTHER SIZE {row[1]} {row[2]}")
        else:
            print(f"| {row[0]} | {row[1][0]} x {row[1][1]} | {row[2]:.3f} % | {row[3]:.2f} % | {row[4]} |")


main(*(Path(one) for one in sys.argv[1:4]))
