"""Whole programs with their eyes and hands (reflex.py: play), in the same invented games as in `senses`: what they print, press and click, what is wrong with them, and what ends them."""

from plays import piece, rule, win
from plays.senses import (
    AFTER, APPLAUSE, AREA, BLUE, COUNTS, DARK, DEEP, DOTS, FIELD, GOLD, GREEN, HIGH, LEFT, MOVING, NEXT, NUMBERS, ORDER, OWN, PAPER, QUIZ, RED, THINGS, TOP, TURNS, WHITE, WIDE,
    board, box, lit, order, tile, word,
)  # fmt: skip

OUT = []


def game(title, shapes, code, seconds=20, rules=(), later=(), windows=(), scale=1.0, page=(0, 30, WIDE, HIGH), rows=(), **more):
    stage = piece([win(11, "Moles", "game.exe", (LEFT, TOP, LEFT + WIDE, TOP + HIGH), page="game"), *windows], pages=dict(game=dict(shapes=shapes, rows=list(rows))), rules=list(rules), later=list(later))
    OUT.append((title, stage, "playing", dict(code=code.strip("\n"), seconds=seconds, scale=scale, page=page and list(page), **more)))


CHANGES = [PAPER, box(300, 200, 100, 100, RED), box(300, 200, 100, 100, GREEN, when=[[[0, 0.3], [9, 0]]])]
game("it reacts at once", CHANGES, "until(lambda: color(350, 250) == 'green', 5)\nclick(350, 250)\nprint(now())")
game("a question again and again gets new pictures", CHANGES, "while color(350, 250) != 'green':\n    pass\nclick(350, 250)\nprint(now(), time.time() > 0)")
game("things stand out", THINGS, """
for s in spots():
    print(s.x, s.y, s.w, s.width, s.h, s.height, s.left, s.top, s.right, s.bottom, s.size, s.box, s.middle, s.center, s.color, s.color.name, s.t, s, [s], repr(s.text))
print(len(spots(None, 'red')), spots(color='green')[0].middle, len(spots((250, 30, 600, 200))), len(spots((0, 230, 300, 400))), spots(250, 30, 600, 200) == spots((250, 30, 600, 200)))
a, b = spots()[:2]
x, y = a
print(a == a, a == b, a != b, a in [a, b], {a: 1}[a], x, y, list(b), a[0], b[-1], len(a), max(spots(), key=lambda s: s.size), min(s.x for s in spots()))
print(spots(a), spots(a, color='white'), spots(None, small=3) == spots(small=3), spots([0, 30, 200, 200], 'white', small=20))
print(color(a), color(*a), color((100, 100)), color([100, 100]), color(100.7, 100.2), color(-5, 900), color('100', '100'), color(True, 40))
c = color(320, 90)
print(c, c == 'red', c == 'blue', 'red' == c, c == (206, 38, 54), c == [200, 40, 50], c != 'red', c in ('red', 'green'), c.r, c.g, c.b, tuple(c), c.name, hash(c) == hash(tuple(c)), c[0], sum(c), sorted(c), c + (1,), c == '#ce2636', c == None, c == 5)
print(f'{c}', str(c), '%s' % (c,), isinstance(c, tuple), isinstance(a, tuple), sorted(spots(), key=lambda s: (s.y, s.x))[0])
""")
game("places are those of the picture", [PAPER, box(300, 200, 40, 40, WHITE)], "s = spots()[0]\nclick(s)\nprint(s.x, s.y, color(160, 110) == 'white', color(100, 110) == 'white')\ndrag(s, (50, 50))\nclick([(10, 30), s])\nprint(s, spots(s), spots(100, 80, 200, 150))", scale=0.5)
game("places with two scales", [PAPER, box(300, 200, 40, 40, WHITE)], "s = spots()[0]\nclick(s)\nprint(s, s.box, color(s))\ndrag(s.x, s.y, 50, 60)\nmove(s)\nscroll(2, s)\nprint(change((0, 40, 100, 100), .1), still(s.box))", scale=[0.8, 0.75])
game("numbers in their order", NUMBERS, "for s in sorted(spots(), key=lambda s: int(s.text) if s.text.isdigit() else 99):\n    click(s)\nprint([s.text for s in spots()])")
game("it reads a field and finds a button", FIELD, """
print(read(100, 120, 560, 230))
b = find('new')
print(b.x, b.y, b.text, b, find('seen').x, find('Submit'), find('new', (0, 30, 300, 400)), find(text='new'), find('new', 300, 200, 500, 400))
print(read((0, 30, 300, 90)), read(480, 280, 580, 380, digits=True), read([480, 280, 580, 380], digits=1), [t.text for t in texts()], texts(600, 400, 700, 480), find(3))
if 'Lives' in read(): click(find('SEEN'))
click(find('nothing'))
""")
game("only what is new is read again", [PAPER, *AFTER, *COUNTS, *FIELD[3:7]], "for n in range(6):\n    a = [s.text for s in texts()]\n    print(a, find('New').x > 300, int(find('Score').text.split()[-1]) if find('Score') else None)\n    click(1, 40)\n    wait(.05)")
game("it waits for something new", [PAPER, *DOTS], "for n in range(5):\n    t = until(lambda: spots(), 2)\n    click(t[0])\n    print(change(seconds=1))\nprint(change(seconds=.1), change((0, 30, 200, 200), .1), change(0, 30, 200, 200, .1), change(None, .1), round(now(), 3))")
game("a pressed button is not the answer yet", QUIZ, """
seen = set()
yes, no = find('SEEN'), find('NEW')
for n in range(4):
    word = read(100, 120, 560, 230)
    click(yes if word in seen else no)
    print(word, word in seen)
    seen.add(word)
    change(1)
""")
game("a tile that only changes itself", board(tile(0, WHITE, when=[[[1, 0.02], [9, 0]]])), "click(200, 130)\nprint([s.middle for s in change(1)], now() < .5)")
game("what lights up in its order", board(*order(ORDER)), "print([s.middle for s in flashes()], now())")
game("what lights up, and how many", board(*order(ORDER)), f"print([(s.middle, round(s.t, 2)) for s in flashes({tuple(AREA)}, count=6)])\nprint(flashes({tuple(AREA)}, .1, seconds=.2), flashes(*{tuple(AREA)}, seconds=.2))")
game("tiles that turn over", board(*TURNS), "print([s.middle for s in flashes(quiet=.2)])")
game("it repeats what it has seen", board(*order((4, 0, 8, 0), 0.1), *OWN, *NEXT), "click(flashes(count=4))\nprint([s.middle for s in flashes(count=5)])")
game("it waits until all is still", [PAPER, *MOVING], "print(still(quiet=.1), now())\nprint(still((0, 30, 600, 400), .1, seconds=1), still(0, 30, 600, 400, .1))")
game("nothing lights up", board(), "print(flashes(seconds=.3))\nprint(still(quiet=.05), now())")
game("the hands", [PAPER], """
press('space')
press('left', 2)
press('a', 'b')
press('c', times=2)
hold('w', .05)
hold(['a', 'd'], .03)
hold(('up', 'left'))
down('shift')
up('shift')
down('a', 's'); up('s', 'a')
type('abc 12')
type(12.5)
drag(10, 40, 30, 60)
drag((10, 40), (30, 60), .05)
drag([(10, 40), (30, 60), (90, 60)], seconds=.05)
drag(10, 40, 30, 60, .3)
move(5, 46)
move((50, 46))
wait(.02); wait(); wait('.01'); time.sleep(.01)
scroll(); scroll(-2); scroll(3, 100, 100); scroll(1, (100, 120))
click(100, 100); click((101, 100), button='right'); double(200, 100); right((200, 120)); click(200, 200, hold=.05); click([(20, 50), (40, 50)]); click({(60, 50)}); click(300, 100, times=3, button='middle')
print(1, 'a', None, sep='-'); print(); print('x' * 1000); print('a', end='')
""")
game("drawing", [PAPER], """
draw_line(100, 100, 200, 150)
draw_line((100, 100), (200, 150))
draw_path([(100, 100), (150, 150), (200, 100)], closed=True)
draw_path((100, 100), (150, 150))
draw_circle(300, 200, 40)
draw_circle(300, 200)
draw_circle(300, 200, 40, 20)
draw_circle(x=300, y=200, radius=0, high=0)
draw_arc(300, 200, 40, 0, 90)
draw_box(100, 100, 200, 180)
draw_box((200, 180, 100, 100))
draw_text(300, 200, 'Hi 5')
draw_text(300, 200, 'Hi', size=40)
""")

# ---- what is wrong, tried one by one
WRONG = """click(find('Nothing')) | spots()[5] | until(color(1, 40) == 'red') | read(700, 1, 800, 20) | read(900, 40, 950, 60) | spots(color='colourful') | press('win+r') | press('ctrl+w') | press('nothing') | press('') | press(5) | press(None) | press([1])
click() | click(1) | click('a', 'b') | click(1, 2, 3) | click('abc') | click([]) | click(set()) | click(()) | click([1, 2]) | click([(1, 40), 5]) | click(None) | click({}) | click(1, None) | click(100, 100, hold='a') | click(100, 100, times='a') | click(100, 100, button='other') | click(100, 100, button=5) | click(100, 100, foo=1)
click(float('nan'), 1) | click(float('inf'), 100) | click(10 ** 400, 1) | click(5000, 5000) | click(100, 5) | color() | color(1) | color('a') | color(None) | color(float('nan'), 1) | color([]) | color(5, 6, 7) | color(find('nothing'))
spots(1, 2, 3) | spots('red') | spots((1, 2, 3)) | spots((10, 40, 10, 40)) | spots(color=5) | spots(color=[1, 2, 'a']) | spots(color=(300, -5, 1e3)) | spots(small='a') | spots(color='') | spots(color='light') | spots(color='#12345') | spots(color='#zzzzzz') | spots([100, 40, 300, float('nan')]) | spots((float('inf'), 0, 1, 1)) | spots(foo=1)
until() | until(5) | until(lambda: wait(.01), .1) | until(lambda: 1 / 0) | until(lambda: 0, 'a') | until(lambda x: x) | wait('a') | wait(None) | wait(1, 2) | wait(-5) | wait(float('nan')) | change('a') | change(seconds='a') | change(None, 'a') | change(small='a', seconds=.05)
still('a') | still(quiet=None) | still(seconds='x') | flashes(count='a') | flashes(count=2.5, seconds=.1) | flashes(count=None) | flashes(quiet='a') | flashes(seconds=None) | flashes((1, 2)) | drag() | drag(1, 40) | drag((1, 40)) | drag((1, 40), 5) | drag(1, 40, 2) | drag([1, 40]) | drag((10, 40), (20, 50), 'a') | drag((10, 40), (900, 50)) | drag(5, 50, 60, 70, 'a') | drag(None, None)
move() | move('a') | move(900, 900) | hold() | hold(5) | hold('a', 'b') | hold(['a', 5]) | hold('nothing') | down('nothing') | down() | up('nothing') | up(5) | type() | type(None) | type('') | type('a', 'b') | scroll('a') | scroll(1, 'a') | scroll(2.7) | scroll(None) | find() | find(None) | find('a', 'b') | find('a', 1, 2)
texts(5) | texts('a') | texts((700, 1, 800, 20)) | read(foo=1) | now(1) | now(x=1) | time.sleep('a') | double() | double(1) | right() | right([]) | print(sep=5) | print('a', sep=5) | print('a', sep=None) | print(foo=1)
draw_line() | draw_line(1, 2) | draw_line(1, 2, 3) | draw_line((1, 40)) | draw_line('ab', 'cd') | draw_line((1, 40), (900, 900)) | draw_path() | draw_path([]) | draw_path([(1, 40)]) | draw_path([1, 2]) | draw_path((1, 40), 5) | draw_path((1, 40), (1, 2, 3)) | draw_circle() | draw_circle(1) | draw_circle('a', 1) | draw_circle(1, 1, 'b') | draw_circle(100, 100, 20, 'a') | draw_arc(1, 2, 3) | draw_arc(1, 2, 3, 'a', 5)
draw_box() | draw_box(1, 2) | draw_box(1, 2, 3, 4, 5) | draw_box((1, 2)) | draw_box('a') | draw_box(1, 2, 'a', 4) | draw_text(1, 2) | draw_text(300, 200, '') | draw_text(300, 200, 'தமிழ்') | draw_text(300, 200, 5) | draw_text('a', 1, 'b') | draw_text(300, 200, 'a', 'b') | spots()[0].foo_ | spots()[0].append | spots()[0].real | color(1, 40).x | spots()[0] < spots()[1] | spots()[0] + 1 | color(1, 40) < 'red' | spots()[0]()
click | spots | now | print | spots()[0].text.join | click.x | [s for s in spots() if s.color == 'nothing'] | color(1, 40) == 'nothing' | color(1, 40) == '' | color(1, 40) == '#12' | color(1, 40) == (1, 2) | color(1, 40) == ('a', 1, 2) | color(1, 40) == [43, 135, 400]"""
TRY = "def t(f):\n    try: print(repr(f()))\n    except Exception as e: print(repr(e))\n"
for n, line in enumerate(WRONG.splitlines()):
    some = [one.strip() for one in line.split(" | ") if "foo_" not in one]
    for k in range(0, len(some), 8):  # few, because no more than 4000 letters are kept
        game(f"what is wrong {n + 1} {k // 8 + 1}", THINGS, TRY + "\n".join(f"t(lambda: {one})" for one in some[k : k + 8]))

# ---- how it ends
for n, code in enumerate(
    (
        "stop('lost at', 7)", "stop()", "while True:\n    wait(.01)", "click(find('Nothing'))", "x = 1\nspots()[50]", "until(color(1, 40) == 'red')", "read(700, 10, 800, 20)", "spots(color='colourful')", "x = (", "import os",
        "import math", "until(lambda: stop('found it'))", "def f(): return f()\nf()", "until(lambda: 1 / 0)", "for n in range(9):\n    click(300, 400)", "try:\n    stop('a')\nfinally:\n    click(100, 100)", "down('a')\ndown('shift')\nstop('held')", "down('a')\n1 / 0",
        "try:\n    while True: wait(.01)\nexcept Exception:\n    print('no')\nfinally:\n    print('yes')\n    press('a')", "for n in range(100): print('x' * 100)", "spots = spots()\nprint(len(spots), color(1, 40))\ncolor = 5\nprint(color)", "while True: pass" if 0 else "wait(100)", "press('a')\nclick(900, 900)", "type('ab')\ntype()",
    )
):  # fmt: skip
    game(f"how it ends {n + 1}", THINGS, code, 1)
game("the user stops it", THINGS, "while True:\n    wait(.02)", later=[[0.3, [dict(voice="stop")]]])
game("the user stops it, and it holds a key", THINGS, "down('a')\ntry:\n    while True: spots()\nexcept Exception: print('no')\nfinally: print('in order')", later=[[0.3, [dict(voice="stop")]]])
game("it does not click for nothing", board(), "while True:\n    s = spots()\n    click(s[0])\n    change(.05)")
game("another window comes to the front", [PAPER], "for n in range(9):\n    click(100 + 20 * n, 100)\n    wait(.1)", windows=[win(12, "Chat", "chat.exe", (300, 200, 600, 500), page="chat")], later=[[0.35, [dict(front=12)]]])
game("another page is there after a click", [PAPER], "for n in range(9):\n    click(100 + 20 * n, 100)\n    wait(.1)", rules=[rule("click *", dict(title=[11, "Something else"]))], rows=[dict(title="all", kind=50033, rect=[LEFT, TOP + 30, WIDE, HIGH - 30], enabled=True, selected=False)])
game("without a page of its own", THINGS, "print(len(spots()), spots()[0], spots(0, 0, 50, 50))", page=None)
game("a painted app", [PAPER], "press('a')\ntype('ab')\nhold('space', .1)", painted=True)
game("a whole game", [PAPER, *DOTS, APPLAUSE, *COUNTS], """
score = 0
while now() < 3 and score < 5:
    target = until(lambda: spots(0, 90, 720, 500), 1)
    if not target: break
    best = max(target, key=lambda s: s.w * s.h)
    click(best)
    score += 1
    change((0, 90, 720, 500), .3)
print(score, find('Score'), round(now(), 2))
""")
assert DARK and GOLD and BLUE and DEEP and lit and word  # the pictures use them


def do_playing(p, now, code, seconds, scale, page, painted=False):
    from ffdrive import reflex

    win = p.window(p.stage("info", 11))
    hands = reflex.Fingers(win, lambda x, y: now.emit("target", x=x, y=y, verb="fast"), None, painted)
    r = reflex.play(code, reflex.Screen(win.rect), hands, page and tuple(page), tuple(scale) if isinstance(scale, list) else scale, seconds, lambda: now.stopped)
    return dict(fault=place(r.fault), why=r.why, said=[place(one) for one in r.said], seconds=r.seconds, clicks=r.clicks, keys=r.keys, looks=r.looks, at=hands.at)


def place(text):
    """Without the places in the memory."""
    import re

    return re.sub(r"\b0x[0-9A-F]{16}\b", "0x", text)


def all():
    return OUT
