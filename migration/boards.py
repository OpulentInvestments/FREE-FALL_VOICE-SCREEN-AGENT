"""What the live Python app sees on invented chess boards: where they are, what stands on them, and which move that was.

    python -B migration/boards.py ROOT theatre.dll [GAMES] > migration/fixtures/boards.json

ROOT is the folder of the Python app. The boards are drawn by the stage of crates/theatre, so Rust can look at the same pictures without keeping them.
"""

import base64
import ctypes
import hashlib
import json
import random
import sys
from pathlib import Path

ROOT, DLL = sys.argv[1:3]
GAMES = int(sys.argv[3]) if len(sys.argv) > 3 else 24
sys.path[:0] = [ROOT, str(Path(__file__).resolve().parent)]
sys.stdout.reconfigure(encoding="utf-8", newline="\n")

from PIL import Image  # noqa: E402

from ffdrive import chess, chessboard, chesstable  # noqa: E402

door = ctypes.CDLL(str(Path(DLL).resolve()))
door.theatre_ask.argtypes, door.theatre_ask.restype = [ctypes.c_char_p], ctypes.c_void_p
door.theatre_free.argtypes, door.theatre_free.restype = [ctypes.c_void_p], None
door.theatre_dots.argtypes = [ctypes.c_int] * 8 + [ctypes.c_void_p]
door.theatre_dots.restype = ctypes.c_bool
dice = random.Random(2703)
SIZE = 1000, 760


def ask(name, *args):
    raw = door.theatre_ask(json.dumps([name, list(args)]).encode("utf-8"))
    try:
        return json.loads(ctypes.string_at(raw).decode("utf-8"))
    finally:
        door.theatre_free(raw)


def picture(piece):
    """The window as it is painted on the stage."""
    assert ask("begin", piece) is None
    out = ctypes.create_string_buffer(SIZE[0] * SIZE[1] * 4)
    assert door.theatre_dots(0, 0, *SIZE, *SIZE, 0, 1, out)
    return Image.frombuffer("RGB", SIZE, out, "raw", "BGRX", 0, 1).copy()


def row(title, x, y, w=120, h=30, kind=50000, **more):
    return dict(dict(title=title, kind=kind, rect=[x, y, w, h], enabled=True, selected=False), **more)


SIDE = [row("New game", 860, 200), row("Resign", 860, 250), row("Moves", 860, 300, 120, 300, 50008)]


def window(*boards, rows=SIDE, films=()):
    return dict(
        windows=[dict(hwnd=11, title="Play", exe="msedge.exe", cls="Window", pid=110, rect=[0, 0, *SIZE], page="game")],
        front=11, cursor=[640, 700], screen=[0, 0, *SIZE], pages=dict(game=dict(rows=list(rows), films=list(films), boards=list(boards))),
    )  # fmt: skip


def board(game, at, **more):
    return dict(at=list(at), rows=game.fen().split()[0], **more)


def told(cells):
    """All that was seen, in one number: every digit counts."""
    text = ";".join(f"{part!r},{float(light)!r},{shape:x}" for part, light, shape in cells)
    return hashlib.sha256(text.encode()).hexdigest()


def name(move):
    return chess.called(move & 63) + chess.called(move >> 6 & 63) + (" nbrq"[(move >> 12) - 1] if move >> 12 else "")


def walk(game, steps):
    for _ in range(steps):
        if not (legal := game.legal()):
            break
        game.make(dice.choice(legal), True)
    return game


def place():
    side = dice.choice([160, 176, 200, 233, 256, 300, 347, 400, 480, 512, 555, 600, 640, 700])
    return dice.randrange(0, 850 - side) if side < 850 else 0, dice.randrange(40, 758 - side), side


def style():
    return dict(
        turned=dice.random() < 0.4, look=dice.randrange(6), size=dice.choice([0, 84, 92, 100, 106]), edge=dice.random() < 0.6, marks=dice.random() < 0.6
    )


def flipped(looks):
    return {sign: [[round(a, 3), round(b, 1), f"{c:x}"] for a, b, c in some] for sign, some in looks.items()}


def signs_of(game):
    return "".join(chess.LETTERS[p] for p in game.b)


def games():
    """The start of a game, and what is seen after some moves with what was learned there."""
    for _ in range(GAMES):
        at, how, game = place(), style(), chess.Game()
        seen, one = [], None
        for steps in (0, dice.choice([1, 2]), dice.randrange(1, 12), dice.randrange(1, 30), dice.randrange(1, 60)):
            walk(game, steps)
            last = name(game.past[-1][0])[:4] if game.past else ""
            piece = window(board(game, at, last=last, **how))
            image = picture(piece)
            found = chessboard.find(image)
            now = dict(piece=piece, found=found and [found.left, found.top, found.side])
            seen.append(now)
            if not found:
                continue
            if one:
                found.looks, found.turned = one.looks, one.turned
            one = found
            alone = image.crop(one.box)
            cells = one.cells(alone)
            fresh = chessboard.Board(0, 0, one.side)
            begun = fresh.begun(cells)
            now.update(
                box=one.box, cells=told(cells), checkered=chessboard.checkered(alone, chessboard.Board(0, 0, one.side)),
                begun=begun and [[name(move[0]) for move in begun.past], fresh.turned],
                start=one.start(cells), turned=one.turned, looks=hashlib.sha256(json.dumps(flipped(one.looks)).encode()).hexdigest(),
            )  # fmt: skip
            signs = one.read(cells)
            straight = "".join(sign for _, sign in sorted((one.square(n), sign) for n, sign in enumerate(signs)))
            wrong = list(signs_of(game)[::-1] if one.turned else "".join(game.rows()))
            if one.turned:  # as a model writes it: from the top left, here the h1 corner
                wrong = [signs_of(game)[one.square(n)] for n in range(64)]
            for _ in range(dice.randrange(0, 7)):
                wrong[dice.randrange(64)] = dice.choice("KQRBNPkqrbnp...")
            wrong = "".join(wrong)
            now.update(
                read=signs, places=[list(one.place(sq)) for sq in (0, 7, 28, 63)], turn=one.turn(alone, straight), true=one.turn(alone, signs_of(game)),
                wrong=wrong, agreed=list(one.agreed(cells, wrong)),
            )  # fmt: skip
        yield seen


def others():
    """Pictures in which there is no board, or two, or one that is not whole."""
    game = walk(chess.Game(), 20)
    yield window()
    yield window(films=[[100, 100, 500, 500]])
    yield window(rows=[row(f"Line {n}", 40, 60 + 22 * n, 700, 20) for n in range(30)])
    for n in range(6):
        big, small = dict(style(), look=n), dict(style(), look=5 - n)
        yield window(board(game, (20, 60, 400), **big), board(chess.Game(), (460, 60, 240), **small))
        yield window(board(game, (200, 100, 480), **big), rows=[*SIDE, row("Really?", 260, 260, 300, 140, 50033, top=True)])
        yield window(board(game, (200, 100, 480), **big), rows=[*SIDE, row("Hello", 100, 80, 200, 60, 50033, top=True)])
        yield window(board(game, (-120, 60, 480), **big))
        yield window(board(game, (300, 420, 480), **big))
        yield window(board(game, (10, 44, 96), **big))
    for side in range(168, 700, 38):
        yield window(board(game, (150 - side % 7, 45, side), look=side % 6, size=100))


def follows():
    """A position, what is seen of it, and the moves that lead there."""
    for _ in range(260):
        game = walk(chess.Game(), dice.randrange(0, 90))
        start = game.fen()
        now = chess.Game(start)
        walk(now, dice.choice([0, 1, 1, 1, 2, 2, 3]))
        signs = list(signs_of(now))
        for _ in range(dice.choice([0, 0, 0, 1, 3, 5, 6])):
            signs[dice.randrange(64)] = "?"
        if dice.random() < 0.1:
            signs[dice.randrange(64)] = dice.choice("Qq.nP")
        signs = "".join(signs)
        out = []
        for both in (False, True):
            moves = chessboard.follow(chess.Game(start), signs, both)
            out.append(moves if moves is None else [name(move) for move in moves])
        yield [start, signs, *out]
    for start in ("8/P6k/8/8/8/8/6pp/K7 w - -", "4k3/8/8/3pP3/8/8/8/4K3 w - d6", "r3k2r/8/8/8/8/8/8/R3K2R w KQkq -", "1n2k3/P7/8/8/8/8/p7/1N2K3 b - -"):
        for move in chess.Game(start).legal():
            now = chess.Game(start)
            now.make(move, True)
            signs = signs_of(now)
            yield [start, signs, *([name(one) for one in chessboard.follow(chess.Game(start), signs, both)] for both in (False, True))]


def shapes():
    for n in range(300):
        bits = dice.getrandbits(576)
        for _ in range(n % 4):
            bits = bits & dice.getrandbits(576) if n % 2 else bits | dice.getrandbits(576)
        if n % 3 == 0:  # a ring, whose inside belongs to it
            l, t, r, b = dice.randrange(0, 12), dice.randrange(0, 12), dice.randrange(12, 24), dice.randrange(12, 24)
            bits = sum(1 << 24 * (23 - y) + 23 - x for y in range(t, b + 1) for x in range(l, r + 1) if x in (l, l + 1, r - 1, r) or y in (t, t + 1, b - 1, b)) ^ (1 << dice.randrange(576))
        yield [f"{bits:x}", f"{chessboard.outline(bits):x}"]


def smaller():
    """Pillow makes a grey picture smaller by a whole number, and takes the mean of its columns."""
    for n in range(40):
        size = dice.randrange(5, 60), dice.randrange(5, 60)
        image = Image.frombytes("L", size, dice.randbytes(size[0] * size[1]))
        by = dice.randrange(2, 9)
        small = image.reduce(by)
        mean = list(image.convert("F").resize((size[0], 1), Image.BOX).get_flattened_data())
        turned = image.transpose(Image.TRANSPOSE)
        yield [size, base64.b64encode(image.tobytes()).decode(), by, small.size, base64.b64encode(small.tobytes()).decode(), mean, base64.b64encode(turned.tobytes()).decode()]


WORDS = "i am i'm i’m my me we white black against versus vs opponent opponents enemy he she they computer bot playing play next move what should . , ; ! ? mark only the moves mouse you your with for a game as".split()


def words():
    said = [
        "No no I am playing white so you just mark white.", "I am playing white, you are marking black mouse.", "You want to mark only the white moves.", "I'm black, what should I play",
        "play against black", "my opponent is white", "Next move", "black or white?", "Can you mark me what move should I make?", "he plays black, I have white", "", "WHITE", "I play against white. My opponent is black",
        "Black, please", "They have the black ones and the computer white", "i’m black",
    ]  # fmt: skip
    said += [" ".join(dice.choice(WORDS) for _ in range(dice.randrange(1, 14))) for _ in range(900)]
    lines = [
        "play", "play black", "play as white", "show", "show always", "show white always", "show again", "best", "hint for black", "look", "read", "tell", "move Nf3", "move pawn takes d5", "move", "move  e4 .", "Move O-O:", "dance",
        "", ".", "SHOW EVERY TURN", "play white or black", "look at black", "move: e4", "play.", "tell me", "shows",
    ]  # fmt: skip
    texts = [
        "rnbqkbnr\npppppppp\n........\n........\n........\n........\nPPPPPPPP\nRNBQKBNR\nbottom: white\nturn: black", "I see a chess board.", "r n b q k b n r\n" + "|. . . . . . . .|\n" * 7 + "Bottom : BLACK\nTurn: ?",
        "........\n" * 7, "........\n" * 9, "K.......\r\n" * 8 + "turn:WHITE", "```\n" + "k......K\n" * 8 + "```\nthe bottom: white\nturn: Black", "x.......\n" + "........\n" * 8,
    ]  # fmt: skip
    return dict(
        side_of=[[text, chesstable.side_of(text)] for text in said],
        wanted=[[text, (want := chesstable.wanted(text)) and [want.kind, want.side, want.always, want.move]] for text in lines],
        rows_in=[[text, chessboard.rows_in(text)] for text in texts],
    )


def pictures():
    for piece in others():
        found = chessboard.find(picture(piece))
        yield [piece, found and [found.left, found.top, found.side]]


out = dict(shapes=list(shapes()), smaller=list(smaller()), words=words(), follow=list(follows()), others=list(pictures()), games=list(games()))
seen = [one for game in out["games"] for one in game]
print(
    len(seen), "boards,", sum(bool(one["found"]) for one in seen), "found,", sum(bool(one.get("start")) for one in seen), "at the start,", sum(bool(one.get("begun")) for one in seen),
    "just begun,", sum("?" in one.get("read", "?") for one in seen), "with something unclear,", sum(bool(one.get("turn")) for one in seen), "tell whose turn it is;", sum(bool(one[1]) for one in out["others"]), "of",
    len(out["others"]), "others found", file=sys.stderr,
)  # fmt: skip
print("{" + ",\n".join(f'"{name}": ' + ("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in all_) + "\n]" if isinstance(all_, list) else json.dumps(all_, ensure_ascii=False)) for name, all_ in out.items()) + "}")
