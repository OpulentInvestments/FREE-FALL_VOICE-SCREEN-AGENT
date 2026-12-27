"""What the eyes and the hands of a program (reflex.py) do, one after the other, without a program around them. Invented games: tiles, words and lights that are painted on the
stage. A look costs a sixtieth of a second there, as on a monitor."""

import math

from plays import piece, rule, win

BLUE, DEEP, WHITE, GREEN, RED, GOLD, DARK, PALE = (
    [43, 135, 209], [37, 115, 193], [255, 255, 255], [75, 219, 106], [206, 38, 54], [255, 209, 84], [20, 20, 20], [107, 177, 234],
)  # fmt: skip
LEFT, TOP = 100, 60  # of the window
WIDE, HIGH = 720, 500
PAPER = dict(rect=[LEFT, TOP + 30, WIDE, HIGH - 30], colour=BLUE)
TILES = [(150 + 110 * (n % 3), 80 + 110 * (n // 3)) for n in range(9)]  # their left top corners in the window
AREA = [140, 70, 490, 420]
OUT = []


def box(x, y, w, h, colour, **more):
    """Something painted, by its place in the window."""
    return dict(rect=[LEFT + x, TOP + y, w, h], colour=colour, **more)


def word(text, x, y, w=300, h=60, size=4, colour=BLUE, ink=WHITE, **more):
    return box(x, y, w, h, colour, text=text, ink=ink, size=size, **more)


def tile(n, colour=DEEP, **more):
    return box(*TILES[n], 100, 100, colour, **more)


def board(*more, paper=PAPER):
    return [paper, *(tile(n) for n in range(9)), *more]


def lit(n, begin, end, colour=WHITE, **more):
    return tile(n, colour, when=[[[0, begin], [0, end]]], **more)


def game(title, shapes, *calls, rules=(), later=(), windows=(), scale=1.0, page=(0, 30, WIDE, HIGH), name="Moles", rows=(), **more):
    stage = piece(
        [win(11, name, "game.exe", (LEFT, TOP, LEFT + WIDE, TOP + HIGH), page="game"), *windows], pages=dict(dict(game=dict(shapes=shapes, rows=list(rows))), **more.pop("pages", {})),
        rules=list(rules), later=list(later), own=more.pop("own", 0),
    )  # fmt: skip
    OUT.append((title, stage, "senses", dict(calls=[list(one) for one in calls], scale=scale, page=list(page), **more)))


def click(*where, **more):
    return "click", where, more


SPOTS, CHANGE, FLASHES = ("spots", [], {}), ("change", [], {}), ("flashes", [AREA], {})
at = lambda n: (TILES[n][0] + 50, TILES[n][1] + 50)  # noqa: E731

# ---- colours and things
THINGS = [
    PAPER, box(60, 60, 80, 80, WHITE, round=True), box(80, 80, 40, 40, BLUE, round=True), box(300, 60, 81, 61, RED), box(475, 275, 50, 50, GREEN, round=True),
    box(200, 300, 5, 5, GOLD), box(230, 300, 9, 9, GOLD), box(600, 60, 60, 60, [120, 70, 20]), box(560, 200, 100, 30, DARK), box(20, 400, 200, 40, PALE), box(24, 404, 192, 32, BLUE),
]  # fmt: skip
game(
    "things stand out", THINGS, SPOTS, ("spots", [None], dict(color="red")), ("spots", [[250, 30, 600, 200]], {}), ("spots", [], dict(color="green")),
    ("spots", [], dict(small=3)), ("spots", [], dict(color="brown")), ("spots", [], dict(color="#2b87d1")), ("spots", [], dict(color=[255, 209, 84])),
    ("spots", [[0, 200, 300, 400]], dict(color="dark blue")), ("spots", [], dict(color="colourful")), ("spots", [[700, 10, 900, 20]], {}), ("spots", [[900, 10, 990, 20]], {}),
    ("spots", [[600, 400, 20, 30]], {}),
)  # fmt: skip
game(
    "colours at places", THINGS, *(("color", [x, y], {}) for x, y in ((100, 100), (320, 90), (300, 60), (299.6, 59.9), (500, 300), (0, 0), (719, 499), (-5, 900), (232, 302), (630, 90), (40, 402), (10, 10))),
)  # fmt: skip
for scale in (0.5, 1.5, (0.8, 0.75)):
    game(f"places are those of the picture, {scale}", THINGS, SPOTS, ("color", [160, 45], {}), click(dict(spot=1)), ("drag", [dict(spot=0), [50, 50]], {}), ("spots", [[0, 0, 200, 100]], {}), ("spots", [dict(spot=0)], dict(small=2)), scale=scale)  # fmt: skip
game("a frame around everything", [PAPER, box(5, 35, 710, 460, WHITE), box(9, 39, 702, 452, BLUE), *(box(x, 200, 40, 40, GOLD) for x in (100, 200, 300))], SPOTS, ("spots", [None], dict(color="yellow")))
game("nothing at all", [PAPER], SPOTS, ("texts", [], {}), ("read", [], {}), ("find", ["Play"], {}))
game("a page that has many small things", [PAPER, *(box(20 + 14 * (n % 48), 60 + 14 * (n // 48), 6 + n % 5, 6 + n % 3, [(n * 37) % 256, (n * 91) % 256, 200]) for n in range(900))], SPOTS, ("spots", [], dict(small=2)))

# ---- words
FIELD = [
    PAPER, word("Lives 3", 20, 50, 200, 30, 2), word("humorous", 150, 150, 320, 60, 5), box(180, 250, 110, 45, GOLD), word("SEEN", 190, 255, 90, 35, 3, GOLD, DARK),
    box(330, 250, 110, 45, GOLD), word("NEW", 340, 255, 90, 35, 3, GOLD, DARK), word("8", 500, 300, 60, 60, 6),
]  # fmt: skip
game(
    "it reads a field and finds a button", FIELD, ("read", [[100, 120, 560, 230]], {}), ("find", ["new"], {}), ("find", ["seen"], {}), ("find", ["Submit"], {}), ("read", [[0, 30, 300, 90]], {}),
    ("texts", [], {}), ("read", [], {}), ("find", ["Live"], {}), ("find", ["humourous"], {}), ("find", ["lives  3"], {}), ("find", [""], {}), ("read", [[480, 280, 580, 380]], dict(digits=True)),
    ("read", [[0, 30, 300, 90]], dict(digits=True)), ("find", ["3", [0, 30, 300, 90]], {}), SPOTS, ("texts", [[150, 150, 300, 200]], {}), ("read", [[600, 400, 700, 480]], {}),
)  # fmt: skip
NUMBERS = [PAPER, *(part for n, (x, y) in enumerate(((40, 60), (200, 80), (420, 70), (60, 270), (300, 260), (480, 280))) for part in (box(x, y, 80, 80, PALE), word(str((7, 3, 10, 1, 8, 42)[n]), x + 2, y + 2, 76, 76, 5)))]
game("it reads what is in them", NUMBERS, SPOTS, click(dict(spot=3)), SPOTS, click([dict(spot=0), dict(spot=4)]), SPOTS)
WORDS = ["anchor", "basket", "candle", "dragon", "engine", "feather"]
AFTER = [word(one, 150, 150, 320, 60, 5, when=[[[n, 0.02 if n else 0], [n + 1, 0.02]]]) for n, one in enumerate(WORDS)]
COUNTS = [word(f"Score {n}", 20, 50, 200, 30, 2, when=[[[n, 0.02 if n else 0], [n + 1, 0.02]]]) for n in range(6)]
game(
    "only what is new is read again", [PAPER, *AFTER, *COUNTS, *FIELD[3:7], word("one more line", 20, 400, 200, 30, 2, when=[[[4, 0.02], [5, 0.02]]])],
    *(step for n in range(6) for step in (("texts", [], {}), ("find", ["New"], {}), click(10, 40 + n), ("wait", [0.05], {}))), ("texts", [], dict(digits=True)), ("read", [], {}),
)  # fmt: skip
game("many boxes are read in turn", [PAPER, *AFTER], *(("read", [[100 + n, 120, 560, 230]], {}) for n in range(15)), click(10, 40), ("wait", [0.05], {}), *(("read", [[100 + n, 120, 560, 230]], {}) for n in range(15)))

# ---- something new
DOTS = [box(x - 30, y - 30, 60, 60, WHITE, round=True, when=[[[n, 0.03 if n else 0], [n + 1, 0.03]]]) for n, (x, y) in enumerate(((80, 130), (300, 330), (520, 110), (150, 360), (400, 230), (80, 400)))]
game("it waits for something new", [PAPER, *DOTS], *(step for _ in range(5) for step in (SPOTS, click(dict(spot=0)), ("change", [], dict(seconds=1)))), ("change", [], dict(seconds=0.1)))
game("something new in a box", [PAPER, *DOTS], ("change", [[0, 30, 200, 200], 0.2], {}), click(80, 130), ("change", [[0, 30, 200, 200]], {}), click(1, 40), ("change", [[400, 30, 700, 300]], dict(small=20)), ("change", [], {}))
PRESSED = [box(x, 250, 110, 45, [200, 160, 60], when=[[[-1, 0.0], [-1, 0.2]]]) for x in (180, 330)]
QUIZ = [PAPER, *(word(one, 150, 150, 320, 60, 5, when=[[[n, 0.045 if n else 0], [n + 1, 0.045]]]) for n, one in enumerate(["anchor", "basket", "anchor", "candle"])), FIELD[3], FIELD[5], *PRESSED, *FIELD[4:7:2]]
game(
    "a pressed button is not the answer yet", QUIZ, *(step for x in (385, 385, 235, 385) for step in (("read", [[100, 120, 560, 230]], {}), click(x, 272), ("change", [], dict(seconds=1)))),
)  # fmt: skip
game("a tile that only changes itself", board(tile(0, WHITE, when=[[[1, 0.02], [9, 0]]])), click(*at(0)), ("change", [None, 1], {}), ("change", [None, 0.3], {}))
game("it changes before anything was looked at", board(lit(3, 0.2, 0.5)), ("change", [], {}), ("change", [], {}), ("change", [AREA], dict(seconds=0.2)))
MOVING = [box(int(100 + 400 * min(n / 60, 0.4)), 200, 40, 40, WHITE, round=True, when=[[[0, n / 60], [0, (n + 1) / 60 if n < 24 else 99]]]) for n in range(25)]
game("it waits until all is still", [PAPER, *MOVING], ("still", [], dict(quiet=0.1)), ("still", [[0, 30, 600, 400], 0.1], dict(seconds=1)), ("color", [280, 220], {}))
game("it never stands still", [PAPER, *(box(100 + 40 * (n % 2), 200, 40, 40, WHITE, when=[[[0, n / 20], [0, (n + 1) / 20]]]) for n in range(60))], ("still", [], dict(seconds=1)), ("still", [[300, 300, 400, 400]], {}))


# ---- lights
def order(some, begin=0.2, step=0.15, on=0.09, colour=WHITE):
    return [lit(n, begin + step * k, begin + step * k + on, colour) for k, n in enumerate(some)]


ORDER = [4, 0, 8, 8, 2, 4]
LEVEL = word("Level 6", 20, 35, 100, 25, 2)
game("what lights up in its order", board(*order(ORDER), LEVEL), ("flashes", [], {}))
game("the same when it knows how many", board(*order(ORDER), LEVEL), ("flashes", [AREA], dict(count=6)))
game("it does not wait when it knows how many", board(lit(5, 0.1, 0.2), lit(1, 0.3, 0.4)), ("flashes", [], dict(count=2)), ("flashes", [], dict(count=1, seconds=1)))
game("soft lights", board(*(lit(n, 0.1 + 0.3 * k, 0.16 + 0.3 * k, fades=0.12, into=DEEP) for k, n in enumerate((3, 7, 0)))), ("flashes", [], {}), ("flashes", [AREA], dict(seconds=0.4)))
game("many at once", board(*(lit(n, 0.2, 0.6) for n in (0, 4, 5, 7)), word("Level 3", 20, 35, 100, 25, 2, when=[[[0, 0], [0, 0.1]]]), word("Level 4", 20, 35, 100, 25, 2, when=[[[0, 0.1], [9, 0]]])), ("flashes", [], dict(quiet=0.2)))


def turned(n, begin, colour):
    """A tile turns over in a fifth of a second: it becomes narrow and wide again."""
    out = []
    for k in range(12):
        part = abs(math.cos(k / 12 * math.pi))
        x, y = TILES[n]
        high = round(50 * part)
        when = [[[0, begin + k / 60], [0, begin + (k + 1) / 60]]]
        out += [box(x, y, 100, 100, BLUE, when=when), box(x, y + 50 - high, 100, max(1, 2 * high), colour, when=when)]
    return out


TURNS = [part for n in (1, 5, 6) for part in (*turned(n, 0.15, WHITE), lit(n, 0.35, 0.75), *turned(n, 0.75, DEEP))]
game("tiles that turn over", board(*TURNS), ("flashes", [], dict(quiet=0.2)))
game("tiles that turn over, and it knows how many", board(*TURNS), ("flashes", [], dict(count=3)))
game(
    "the last click is no light", board(lit(4, 0, 0.1), lit(2, 0.3, 0.4), lit(4, 0.5, 0.6), word("Level 1", 20, 35, 100, 25, 2, when=[[[0, 0], [0, 0.15]]]), word("Level 2", 20, 35, 100, 25, 2, when=[[[0, 0.15], [9, 0]]])),
    ("flashes", [AREA], dict(count=2)),
)  # fmt: skip
game("the same without a number", board(lit(4, 0, 0.1), lit(2, 0.3, 0.4), lit(4, 0.5, 0.6)), ("flashes", [AREA], dict(quiet=0.4)))
OWN = [tile(n, WHITE, when=[[[-1, 0.02], [-1, 0.13]]]) for n in range(9)]
NEXT = [tile(n, WHITE, when=[[[4, 0.4 + 0.15 * k], [4, 0.49 + 0.15 * k]]]) for k, n in enumerate((4, 0, 8, 0, 5))]
game(
    "what its own clicks light up does not count", board(*order((4, 0, 8, 0), 0.1), *OWN, *NEXT), ("flashes", [], dict(count=4)), *(click(dict(spot=n)) for n in range(4)), ("flashes", [], dict(count=5)),
)  # fmt: skip
APPLAUSE = dict(PAPER, colour=[61, 153, 227], when=[[[1, 0.1], [1, 0.2]], [[3, 0.1], [3, 0.2]]])
FADING = [part for level, (since, some) in enumerate(((0, (4,)), (1, (4, 0)), (3, (4, 0, 4)))) for k, n in enumerate(some) for part in [tile(n, WHITE, when=[[[since, 0.3 + 0.13 * k], [since, 0.4 + 0.13 * k]]], fades=0.08, into=DEEP)]]
game(
    "lights that run into each other", [PAPER, APPLAUSE, *(tile(n) for n in range(9)), *FADING, *(dict(one, fades=0.08, into=DEEP) for one in OWN), *(word(f"Level {n + 1}", 20, 35, 100, 25, 2, when=[[[a, 0], [b, 0]]]) for n, (a, b) in enumerate(((0, 1), (1, 3), (3, 9))))],
    ("flashes", [[10, 35, 590, 425]], dict(count=1)), ("wait", [0.02], {}), click(dict(spot=0)), ("flashes", [[10, 35, 590, 425]], dict(count=2)), ("wait", [0.02], {}), click(dict(spot=0)), click(dict(spot=1)),
    ("flashes", [[10, 35, 590, 425]], dict(count=3)),
)  # fmt: skip
game("another board comes first", [PAPER, *(tile(n) for n in range(9)), *(lit(n, 0, 0.1) for n in range(9)), lit(1, 0.3, 0.5), lit(6, 0.3, 0.5)], ("flashes", [], dict(quiet=0.3)))
game("a new board that lights up at once", board(*(lit(n, 0, 0.1) for n in (0, 1, 2, 3)), *(lit(n, 0.1, 0.7) for n in (5, 6, 8))), ("flashes", [], dict(quiet=0.2)))
game("a long light is not the rest", board(*(lit(n, 0.3, 1.1) for n in (2, 3, 7)), dict(PAPER, colour=DARK, when=[[[0, 0], [0, 0.05]]])), ("flashes", [], dict(quiet=0.1)))
game("nothing lights up", board(), ("flashes", [], dict(seconds=0.3)), ("still", [], dict(quiet=0.05)), ("flashes", [AREA], dict(count=2, seconds=0.5)))
game("a small field is watched as it is", board(*order((4, 4, 4), 0.1)), ("flashes", [[250, 180, 370, 300]], {}), ("flashes", [[250, 180, 370, 300], 0.1], dict(seconds=0.3)))
game("everything lights up", board(dict(PAPER, colour=WHITE, when=[[[0, 0.3], [0, 0.5]]]), *(lit(n, 0.3, 0.5) for n in range(9)), lit(2, 0.8, 0.9)), ("flashes", [], {}))
game("the second time it knows the rest", board(*order((1, 2), 0.2), *order((5, 3, 7), 2.0), *order((8,), 4.5)), ("flashes", [AREA], {}), ("flashes", [AREA], dict(count=3)), ("flashes", [AREA], {}))
game("it blinks without an end", board(*(lit(4, 0.2 * n, 0.2 * n + 0.1) for n in range(40))), ("flashes", [AREA], dict(seconds=1)))
game("the user stops it", board(*order(ORDER)), ("flashes", [], {}), SPOTS, later=[[0.5, [dict(voice="stop")]]])

# ---- the hands
game(
    "the hands", [PAPER], ("press", ["space"], {}), ("press", ["left"], {}), ("hold", ["w", 0.05], {}), ("key", ["shift", True], {}), ("key", ["shift", False], {}), ("write", ["abc 12\nவ"], {}),
    ("drag", [[10, 40], [30, 60]], {}), ("drag", [[10, 40], [30, 60], [90, 60]], dict(seconds=0.05)), ("move", [5, 46], {}), ("wait", [0.02], {}), ("scroll", [3], {}), ("scroll", [-2], {}),
    ("press", ["ctrl+shift+a"], {}), ("press", ["win+r"], {}), ("press", ["ArrowLeft"], {}), ("press", ["ctrl+w"], {}), ("hold", [["a", "d"], 0.03], {}), ("key", ["a", True], {}),
)  # fmt: skip
game("a painted app takes one key after the other", [PAPER], ("press", ["space"], {}), ("write", ["ab C"], {}), painted=True)
game("a long text", [PAPER], ("write", ["The quick brown fox jumps over the lazy dog, and then it sleeps until the evening. " * 2], {}))
game("clicks", [PAPER], click(100, 100), click(100.4, 99.6, button="right"), click(200, 100, times=2), click(200, 200, hold=0.05), click(200, 200, hold=0.05, times=2), click(300, 100, button="middle"), click(1, 40), click([[20, 50], [40, 50]]))
game("places that cannot be", [PAPER], click(700, 40), click(700, 20), click(719, 60), click(720, 60), click(-1, 60), click(5, 500), click(5, 499.6), ("drag", [[5, 50], [900, 50]], {}), ("move", [900, 900], {}), ("drag", [[5, 50]], {}))
game("it does not click for nothing", board(), *(step for _ in range(6) for step in (SPOTS, click(*at(0)), ("change", [None, 0.05], {}))))
game("it clicks without a look", board(), *[click(*at(0))] * 6)
game("the same place, and it counts something", board(*(word(str(n), 20, 35, 60, 25, 2, when=[[[n, 0], [n + 1, 0]]]) for n in range(9))), *(step for _ in range(7) for step in (("color", [1, 40], {}), click(*at(4)), ("wait", [0.02], {}))))
game("another page is there after a click", [PAPER], click(100, 100), click(110, 100), ("press", ["a"], {}), rules=[rule("click *", dict(title=[11, "Something else"]))], rows=[dict(title="all", kind=50033, rect=[LEFT, TOP + 30, WIDE, HIGH - 30], enabled=True, selected=False)])  # fmt: skip
game("the title counts something", [PAPER], click(100, 100), click(110, 100), rules=[rule("click *", dict(title=[11, "Moles (3) 0:12"]))], rows=[dict(title="all", kind=50033, rect=[LEFT, TOP + 30, WIDE, HIGH - 30], enabled=True, selected=False)])  # fmt: skip
OTHER = win(12, "Chat", "chat.exe", (300, 200, 600, 500), page="chat")
game("another window comes to the front", [PAPER], click(100, 100), ("wait", [0.3], {}), click(100, 100), ("write", ["abc"], {}), windows=[OTHER], later=[[0.2, [dict(front=12)]]])
FLOAT = win(13, "Film", "film.exe", (300, 200, 500, 300), float=True, tool=True)
game("a small window lies over the place", [PAPER], click(100, 100), click(250, 180), click(10, 40), ("drag", [[10, 40], [250, 180]], {}), windows=[FLOAT])
BAR = win(14, "Bar", "xenode.exe", (300, 200, 500, 300), float=True, tool=True, pid=77)
game("its own bar steps aside", [PAPER], click(250, 180), click(100, 100), windows=[BAR], own=77, gone=14)
game("it moves away", [PAPER], click(100, 100), ("wait", [0.3], {}), click(100, 100), later=[[0.2, [dict(place=[11, 140, 90])]]])
game("what pays is no matter for a program", [PAPER, box(500, 300, 80, 40, GOLD)], click(340, 320), click(540, 320), careful=[[LEFT + 500, TOP + 300, 80, 40, "“Buy now” is not for a program"]])
game("nothing is typed beside a password", [PAPER], ("write", ["abc"], {}), silent="there is a password field in this window, so a program does not type here")


def do_senses(p, now, calls, scale, page, painted=False, careful=(), silent="", gone=0):
    """Each call is [name, arguments, named ones]. {"spot": n}: the n-th thing that was found last."""
    from ffdrive import reflex

    win = p.window(p.stage("info", 11))

    def shown(x, y):
        now.emit("target", x=x, y=y, verb="fast")

    def aside(x, y):
        under = p.wu.window_at(x, y)
        if not under or under.pid != now.own:
            return False
        now.emit("aside")
        p.stage("effect", dict(gone=gone))
        return True

    def why(x, y):
        return next((text for l, t, w, h, text in careful if l <= x < l + w and t <= y < t + h), "")

    def alive():
        if now.stopped:
            raise reflex.Halt("the user stopped it")

    hands = reflex.Fingers(win, shown, aside, painted, why if careful else None)
    if silent:

        def no(text):
            raise ValueError(silent)

        hands.type = no
    body = reflex.Reflex(reflex.Screen(win.rect), hands, tuple(page), tuple(scale) if isinstance(scale, list) else scale, alive)
    body.began, last = p.time.perf_counter(), []

    def given(one):
        if isinstance(one, dict):
            return last[one["spot"]]
        return [given(part) for part in one] if isinstance(one, list) else one

    def told(one):
        if isinstance(one, reflex.Spot):
            text = one.text
            return [one.x, one.y, one.w, one.h, one.left, one.top, one.right, one.bottom, str(one.color), text, one.t, repr(one)]
        if isinstance(one, reflex.Color):
            return str(one)
        return [told(part) for part in one] if isinstance(one, list) else one

    for name, args, more in calls:
        args = [given(one) for one in args]
        try:
            result = getattr(body, dict(write="type").get(name, name))(*args, **more) if name != "key" else hands.key(*args)
            if name == "still" or name == "read" or result is not None:
                p.stage("write", ["gives", name, p.written(told(result))])
            if name in ("spots", "change", "flashes", "texts"):
                last = result or last
        except (ValueError, reflex.Halt) as problem:
            p.stage("write", ["breaks", name, str(problem)])
    hands.release()
    return dict(looks=body.looks, clicks=hands.clicks, keys=hands.keys, at=hands.at, time=p.time.perf_counter() - body.began)


def all():
    return OUT
