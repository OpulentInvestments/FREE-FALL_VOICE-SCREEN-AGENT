"""Fast programs through the task loop, including a second task with the first one's saved moves."""
from plays import BUTTON, EDIT, piece, row, win
from plays.desk import do_work

PROGRAM = "fast: hit the target\nclick(110, 135)\nprint('hit')\nend"
DONE = "done: All hit."
ROWS = [row("Play", BUTTON, 60, 120), row("Buy now", BUTTON, 300, 120)]


def task(*answers, words="Play this for me", **more):
    return dict(task=words, answers=list(answers), **more)


def case(title, *tasks, rows=ROWS, later=()):
    window = win(11, "Targets", "game.exe", page="game")
    stage = piece([window], pages=dict(game=dict(rows=rows)), later=list(later))
    return title, stage, "fast", dict(tasks=tasks)


def all():
    learn = task(PROGRAM, DONE)
    return [
        case("learn then play again from the first screen", learn, task(DONE, words="Play it again please")),
        case("use the first saved move by number", learn, task("fast again 1", DONE, words="Hit all the targets")),
        case("a streamed request for a saved move", learn, task("fast again 1\nsay: Working on it now, one moment please.\n", DONE, words="Hit all the targets", pace=28, thinks=3)),
        case("there is no third saved move", learn, task("fast again 3", DONE, words="Hit the targets")),
        case("the fault gives the line", task("fast: try\nclick(110, 135)\nx = [][1]\nend", DONE)),
        case("two attempts become advice", task("fast: try\nx = [][1]\nend", PROGRAM, DONE), task(DONE)),
        case("a named click is part of the move", task("click Play #1\n" + PROGRAM, DONE)),
        case("a key before a program prevents learning", task("press f5\n" + PROGRAM, DONE)),
        case("another action after it prevents learning", task(PROGRAM, "press f5", DONE)),
        case("failure prevents learning", task(PROGRAM, "stuck: the game ended")),
        case("a payment button needs the user's wish", task("fast: try\nclick(350, 135)\nend", DONE)),
        case("a payment the user requested", task("fast: pay\nclick(350, 135)\nend", DONE, words="Buy now")),
        case("nothing typed beside a sealed field", task("fast: enter\ntype('sample')\nend", DONE), rows=[*ROWS, row("Username", EDIT, 60, 195), row("Password", EDIT, 60, 240, sealed=True)]),
        case("nothing saved with learning off", task(PROGRAM, DONE, memo=dict(learns=False))),
        case("reflexes turned off", task(PROGRAM, DONE, memo=dict(reflexes=False))),
        case("a spoken correction interrupts a running program", task("fast: wait\nwhile True:\n    wait(.02)\nend", DONE), later=[[4, [dict(voice="said stop that")]]]),
    ]


def do_fast(p, now, tasks):
    import base64
    import zlib

    outcomes = []
    for one in tasks:
        result = do_work(p, now, **one)
        kept = p.habits.load()
        for move in kept:
            move.pop("last", None)
            if "shot" in move:
                packed = move["shot"]
                move["shot"] = zlib.crc32(zlib.decompress(base64.b64decode(packed))) if packed else None
        outcomes.append(dict(result=result, habits=kept))
    return outcomes
