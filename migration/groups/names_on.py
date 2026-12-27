"""Names that somebody may say, out of the whole window: songs come first, under the name that the page has for them alone."""

import random

WANTED = {"local_ear.names_on": 500}
LINKS = ["https://gaana.com/song/tu-mil-jaaye", "https://music.example.com/watch?v=abc", "https://example.com/album/silver-lines", "https://www.youtube.com/watch?v=q1", "https://open.spotify.com/track/7x", "https://example.com/", "asha@example.com", ""]  # fmt: skip
TITLES = ["1kTu Mil JaayeOmar-Vey", "Tu Mil Jaaye", "Search", "Play", "Play Silver Lines by Omar Vey", "Silver Lines", "Omar Vey", "Copper Moon 3:42", "3:42", "Asha Rao, 2 unread messages", "Next", "Library", "Meena Iyer can you call me back", "Lyrics", "2.1M views", "Copper Moon - Official Video", "A song that nobody knows", "Settings", "நிலா", ""]  # fmt: skip


def more(notes):
    from ffdrive import local_ear

    dice, area = random.Random(9), (0, 0, 1000, 800)
    glued = dict(title="1kTu Mil JaayeOmar-Vey", kind=50005, rect=(100, 100, 400, 60), enabled=True, selected=False, value=LINKS[0])
    alone, search = dict(glued, title="Tu Mil Jaaye", rect=(160, 105, 90, 20)), dict(glued, title="Search", kind=50000, rect=(10, 10, 60, 20), value="")
    local_ear.names_on([glued, alone, search], area)
    for _ in range(499):
        rows = []
        for n in range(dice.randint(1, 9)):
            left, top, link = dice.choice([20, 100, 520]), 60 + 70 * n, dice.choice(LINKS)
            for title in dice.sample(TITLES, dice.randint(1, 3)):
                kind = dice.choice([50005, 50005, 50000, 50020, 50007, 50006, 50026])
                rows.append(dict(title=title, kind=kind, rect=(left + dice.randint(0, 60), top + dice.randint(0, 30), dice.choice([60, 200, 400]), dice.choice([20, 60])), enabled=dice.random() < 0.95, selected=False, value=link if kind != 50020 else ""))
        local_ear.names_on(rows, dice.choice([area, area, (0, 0, 1920, 1040)]))
