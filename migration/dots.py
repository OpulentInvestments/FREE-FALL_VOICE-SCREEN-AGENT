"""What Pillow makes of small invented pictures: python migration/dots.py > migration/fixtures/dots.json"""

import base64
import json
import random
import sys

from PIL import Image, ImageChops, ImageDraw, ImageStat

dice = random.Random(7)


def noise(wide, high):
    """Half chance, half something like a window: areas of one colour with hard edges."""
    image = Image.frombytes("RGB", (wide, high), dice.randbytes(wide * high * 3))
    pen = ImageDraw.Draw(image)
    for _ in range(4):
        l, t = dice.randrange(wide), dice.randrange(high)
        pen.rectangle((l, t, l + dice.randrange(1, wide), t + dice.randrange(1, high)), fill=tuple(dice.randbytes(3)))
    return image


def told(image):
    return dict(size=image.size, dots=base64.b64encode(image.tobytes()).decode())


out = []
FILTERS = dict(nearest=Image.NEAREST, box=Image.BOX, bilinear=Image.BILINEAR, bicubic=Image.BICUBIC, lanczos=Image.LANCZOS)
for n in range(16):
    image = noise(dice.randrange(9, 40), dice.randrange(7, 40))
    one = dict(image=told(image), grey=told(image.convert("L")), resized=[], crops=[])
    for name, way in FILTERS.items():
        size = dice.randrange(3, 45), dice.randrange(3, 40)
        one["resized"].append([name, told(image.resize(size, way)), told(image.convert("L").resize(size, way))])
    for _ in range(2):
        l, t = dice.randrange(-9, image.width), dice.randrange(-9, image.height)
        box = (l, t, l + dice.randrange(1, 40), t + dice.randrange(1, 40))
        one["crops"].append([box, told(image.crop(box))])
    other = noise(*image.size).convert("L")
    gap = ImageChops.difference(image.convert("L"), other)
    filled = image.copy()
    box = (dice.randrange(-5, 20), dice.randrange(-5, 12), dice.randrange(20, 60), dice.randrange(12, 40))
    ImageDraw.Draw(filled).rectangle(box, fill="black")
    limit = dice.randrange(1, 200)
    one.update(
        other=told(other),
        gap=told(gap),
        mean=ImageStat.Stat(gap).mean[0],
        limit=limit,
        above=sum(gap.histogram()[limit + 1 :]),
        extremes=gap.getextrema(),
        box=box,
        filled=told(filled),
    )
    out.append(one)
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("[\n" + ",\n".join(json.dumps(one) for one in out) + "\n]")
