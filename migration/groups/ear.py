"""The process that listens: when a sentence can end, which names are on the screen, and the sound as it goes to a server."""

import random

from common import made, phrases, spoiled, tested

WANTED = {
    "local_ear.unfinished": 1800, "local_ear.brisk": 1800, "local_ear.meant": 900, "local_ear.frames_of": 60, "local_ear.names_of": 700,
    "local_ear.loudness": 40, "far_ear.small": 40, "far_ear.spelled": 500, "sarvam_ear.language": 60,
}  # fmt: skip
START = {"paint": "paint-id", "spotify": "spotify-id", "youtube music": "ytm-id", "photos": "photos-id", "obs studio": "obs-id"}


def apps(launcher):
    launcher._start_apps = dict(START)
    launcher._asked.append(1)


AFTER = {"launcher": apps}


def tone(size, level, seed=0):
    from array import array

    dice = random.Random(seed)
    return array("h", (max(-32768, min(32767, int(level * (1 if n // 40 % 2 else -1) + (dice.gauss(0, 90) if seed else 0)))) for n in range(size))).tobytes()


def more(notes):
    from ffdrive import far_ear, local_ear, sarvam_ear, tongues

    dice = random.Random(6)
    pool = list(dict.fromkeys([*phrases(), *tested("local_ear", "sarvam_ear", "far_ear"), *made(local_ear, 30), *made(tongues, 3)]))
    pool += [text + end for text in dice.sample(pool, 300) for end in dice.sample([" and", ",", "...", "…", " -", ":", " to", " the", " then play", ".", "?", " .", "-க்கு", " பண்ணி", " வந்து."], 2)]
    pool += spoiled([t for t in pool if tongues.OTHER.search(t)], 150)
    for text in pool:
        local_ear.unfinished(text)
        local_ear.brisk(text)
        notes.add("Phrase.hangs", [text], hangs(local_ear, text))
        frames = dice.choice([4, 12, 39, 40, 80])
        notes.add("local_ear.hurries", [text, frames], local_ear.hurries(phrase(local_ear, text, frames)))
        notes.add("at_once", [text], local_ear.bare(text) in local_ear.AT_ONCE)
    for text in ["", ".", "...", "7.", "12", "482 913.", "4 8 2 9", "४८", "a", "ம்", "No. 5", "$", "1234567", *dice.sample(pool, 80)]:
        for sure in (0.0, 0.2, 0.34, 0.35, 0.4, 0.49, 0.5, 0.9, 1.0):
            local_ear.meant(text, sure)
    for text in ["", "0", "0.0", "1.5", "2", "0.1", "60", "4", "4.04", "0.55", "0.65", "much", "nan", "-1", " 1.5 ", "1e0", "+2", "3,5", "0.5001", "3.96"]:
        local_ear.frames_of(text)
    titles = [
        "Asha Rao, 2 unread messages, 10:42 PM", "Kaveen Anna 10:05 PM did you eat", "Settings", "12:45", "https://example.org/a?b=c", "", "PIN 4471", "Minimize", "Play", "Play all", "Next",
        "Play Blinding Lights by Omar Vey", "Play Viva la Vida - Coldplay - 4 minutes, 2 seconds", "Hymn for the Weekend (Official Video)", "90s Tollywood Romance", "Hot Top 50", "2 unread", "password",
        "Meena Iyer can you please call me back when you are home again tonight", "Noor ok", "code review", "அஞ்சலி", "மீனா · 3 பாடல்கள்", "Tu Mil Jaaye | Album", "a", "ab", "abc", "A–B test", "News – today", "x" * 70, "12abc Lemon Tree", "One: two", "The whole long paragraph of a page that nobody would ever call by its name", "Asha's phone", "C++ [draft]",
    ]  # fmt: skip
    for _ in range(420):
        some = dice.sample([*titles, *dice.sample(pool, 12)], dice.randint(1, 7))
        local_ear.names_of([dict(title=title, kind=dice.choice([50000, 50005, 50007, 50020, 50024, 50029])) for title in some])
    for n, (size, level) in enumerate([(1600, 8000), (1600, 0), (1600, 32767), (1600, 40), (1600, 5000), (800, 12000), (3, 700), (1600, 300), (1600, 21000)]):
        local_ear.loudness(tone(size, level, n % 3))
        far_ear.small(tone(min(size, 900), level, n % 3))
    from array import array

    far_ear.small(array("h", [0, 1, -1, 5, -5, 100, -100, 1000, -1000, 12000, -12000, 32635, 32636, -32636, 32767, -32767, -32768, 123, 124, 251, 252, 380, 7932, 7931]).tobytes())
    for _ in range(12):
        far_ear.small(array("h", [dice.randint(-32768, 32767) for _ in range(300)]).tobytes())
    words = ["capital", "double", "alpha", "mike", "x ray", "seven", "nine", "at sign", "done", "zulu", "stop", "capitals", "underscore"]
    for _ in range(320):
        far_ear.spelled(" ".join(dice.choice(words) for _ in range(dice.randint(1, 5))))
    for code in ["auto", *sarvam_ear.KNOWN, "bho", "", "xx", "EN", *tongues.LANGUAGES]:
        sarvam_ear.language(code)


def phrase(local_ear, text, frames):
    one = local_ear.Phrase([bytes(2)] * frames)
    one.text = text
    return one


def hangs(local_ear, text):
    one = phrase(local_ear, text, 1)
    before = one.hangs
    one.whole = True
    return [before, one.hangs]
