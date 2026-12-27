"""Plays chess with the live Python app and writes down every position, every text and every thought. The Rust tests play the same games.

    python -X utf8 -B migration/games.py ROOT [many] > migration/fixtures/chess.json

ROOT is the folder of the Python app. Nothing is seen or moved on a screen. `many`: so many games instead of a few. The clock of the player is an
invented one that goes on with every look at it, and chance begins with a known number: so both sides think exactly as long and choose the same.
"""

import hashlib
import json
import random
import sys
from types import SimpleNamespace as NS

sys.path.insert(0, sys.argv[1])
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
from ffdrive import chess, stockfish  # noqa: E402

MANY = int(sys.argv[2]) if len(sys.argv) > 2 else 60
FENS = (
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq -",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -",
    "r1bqk2r/ppp2ppp/2n1pn2/3p4/1b1PP3/2N2N2/PPP2PPP/R1BQKB1R b KQkq -",
    "8/P6k/8/8/8/8/6pp/K7 w - -",
    "4k3/8/8/3pP3/8/8/8/4K3 w - d6",
    "7k/p7/1R5K/6r1/6p1/6P1/8/8 w - -",
    "4k3/pppppppp/8/8/8/8/PPPPPPPP/4K3 b - -",
    "r3k2r/8/8/8/8/8/8/R3K2R b KQkq -",
    "8/8/3k4/8/2N1N3/8/2N1N3/K7 w - -",
    "k7/2Q5/8/2Q1Q3/8/8/6K1/8 w - -",
)


def short_sum(text):
    return hashlib.sha256(text.encode()).hexdigest()[:8]


def facts(game, long):
    """All that is known about a position, as one text."""
    legal = game.legal()
    parts = [
        game.fen(), str(game.key), str(game.mg), str(game.eg), str(game.phase), str(game.pawns), str(game.still), str(chess.level(game)),
        str(int(game.checked())), game.over(), " ".join(map(str, game.moves())), " ".join(map(str, game.moves(True))), " ".join(map(str, legal)),
        " ".join(map(str, game.kings)), str(len(game.past)),
    ]  # fmt: skip
    if long:
        parts += [f"{game.short(move)}, {game.words(move)}, {stockfish.written(move)}" for move in legal]
        parts.append(stockfish.position(game))
    return "\n".join(parts)


def games():
    out = []
    for seed in range(MANY):
        dice = random.Random(seed)
        fen = chess.START if seed % 3 else FENS[seed // 3 % len(FENS)]
        game, moves, sums = chess.Game(fen), [], []
        for n in range(160):
            sums.append(short_sum(facts(game, n % 5 == seed % 5)))
            legal = game.legal()
            if not legal or game.over() and dice.random() < 0.7:
                break
            # Something is taken more often than chance would do it: so the end of a game comes as well
            takes = [move for move in legal if game.b[move >> 6 & 63]]
            move = dice.choice(takes if takes and dice.random() < 0.35 else legal)
            moves.append(move)
            game.make(move)
        while game.past:
            game.back()
        sums.append(short_sum(facts(game, False)))
        out.append(dict(fen=fen, moves=moves, sums="".join(sums)))
        print(f"game {seed}: {len(moves)} moves, {chess.Game(fen).over() or 'goes on'}", file=sys.stderr)
    return out


def sayings(game, dice):
    """What somebody could say in this position."""
    legal, names = game.legal(), chess.NAMES[1:]
    square = lambda: dice.choice("abcdefgh") + dice.choice("12345678")
    out = ["castle", "castle long", "castles short", "castle king side", "castle queen side", "O-O", "0-0-0", "o-o-o", "0-0", "castling please", "e4", "to d5", "d 4", ""]
    for move in dice.sample(legal, min(8, len(legal))):
        a, b, kind = chess.called(move & 63), chess.called(move >> 6 & 63), names[abs(game.b[move & 63]) - 1]
        prey = names[abs(game.b[move >> 6 & 63]) - 1] if game.b[move >> 6 & 63] else dice.choice(names)
        text = game.short(move)
        out += [
            text, text.lower(), text.rstrip("+#") + dice.choice(("!", "?!", " e.p.", "")), game.words(move), a + b, f"{a}-{b}", f"{a} {b}", f"{kind} to {b}", f"{kind.title()} {b}",
            f"{kind} from {a} to {b}", f"the {kind} on {a} takes {b}", f"{a[0]} pawn to {b}", f"{a[0]}x{b}", f"{chess.LETTERS[abs(game.b[move & 63])]}{a[0]}{b}",
            f"{chess.LETTERS[abs(game.b[move & 63])]}{a[1]}{b}", f"{chess.LETTERS[abs(game.b[move & 63])]}x{b}", f"{kind} takes {prey}", f"take the {prey}", f"{kind} captures the {prey} please",
            f"{b[0]} {b[1]}", b.upper(), f"{b} and becomes a {dice.choice(names)}", f"{b}={dice.choice('QRBN')}", f"{b} promoted to a {dice.choice(names)}", f"{kind}", f"move the {kind}",
        ]  # fmt: skip
    for _ in range(10):
        out.append(" ".join(dice.choice((square(), dice.choice(names), "takes", "x", "to", "=", "Q", "becomes a", "0", "o", "check", "N", "b")) for _ in range(dice.randint(1, 5))))
    return out


def meant():
    out = []
    for seed in range(MANY // 2):
        dice = random.Random(1000 + seed)
        game = chess.Game(FENS[seed // 2 % len(FENS)] if seed % 2 else chess.START)
        for _ in range(dice.randint(0, 60)):
            legal = game.legal()
            if not legal:
                break
            game.make(dice.choice(legal))
        if not game.legal():
            continue
        texts = sayings(game, dice)
        out.append(dict(fen=game.fen(), said=[[text, game.meant(text)] for text in dict.fromkeys(texts)]))
    return out


class Clock:
    now = 0.0

    def perf_counter(self):
        self.now += 0.01
        return self.now


def thought(one):
    return dict(by=one.move, worth=one.worth, line=one.line, depth=one.depth, mate=one.mate())


def thoughts():
    out, clock = [], Clock()
    chess.time = NS(perf_counter=clock.perf_counter)

    def think(game, seed, fresh=True, stops=0, **how):
        if fresh:
            chess._table.clear()
        clock.now = 0.0
        random.seed(seed)
        asked = [0]

        def stop():
            asked[0] += 1
            return bool(stops) and asked[0] >= stops

        found = chess.think(game, stop=stop, **how)
        return dict(thought(found), looks=round(clock.now / 0.01), asked=asked[0], knows=len(chess._table))

    fens = [
        "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - -",
        "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq -",
        "5rk1/1ppb3p/p1pb4/6q1/3P1p1r/2P1R2P/PP1BQ1P1/5RKN w - -",
        "rnbqkb1r/pppp1ppp/8/4P3/6n1/7P/PPPNPPP1/R1BQKBNR b KQkq -",
        "7k/5Q2/6K1/8/8/8/8/8 b - -",
        *FENS,
    ]
    for seed in range(max(40, MANY)):
        dice = random.Random(5000 + seed)
        fen = fens[seed] if seed < len(fens) else chess.START
        game, before = chess.Game(fen), []
        if seed >= len(fens):
            for _ in range(dice.randint(0, 90)):
                legal = game.legal()
                if not legal or game.over():
                    break
                before.append(dice.choice(legal))
                game.make(before[-1])
        legal = game.legal()
        how = dict(seconds=dice.choice((0.1, 0.3, 0.5)), book=bool(seed % 4 == 1))
        if seed % 5 == 2:
            how["deepest"] = dice.randint(1, 4)
        if seed % 7 == 3 and legal:
            how["avoid"] = dice.sample(legal, dice.randint(1, len(legal)))
        stops = dice.randint(1, 30) if seed % 6 == 4 else 0
        found = think(game, seed, stops=stops, **how)
        out.append(dict(fen=fen, before=before, seed=seed, stops=stops, how=how, found=found))
        print(f"thought {seed}: {game.short(found['by']) if found['by'] else '-'} {found}", file=sys.stderr)
    whole = []
    for seed in range(max(2, MANY // 30)):
        # A whole game against itself: what it has found out goes on to the next move
        chess._table.clear()
        game, moves = chess.Game(), []
        for n in range(90):
            if game.over():
                break
            found = think(game, 100 * seed + n, fresh=False, seconds=0.12)
            moves.append(found)
            game.make(found["by"], True)
        whole.append(dict(seed=100 * seed, seconds=0.12, moves=moves, end=game.over()))
        print(f"whole game {seed}: {len(moves)} moves, {game.over() or 'goes on'}: {game.fen()}", file=sys.stderr)
    return out, whole


def main():
    out = dict(games=games(), meant=meant())
    out["thoughts"], out["whole"] = thoughts()
    text = json.dumps(out, ensure_ascii=False, separators=(",", ":"))
    print(text.replace('{"fen"', '\n{"fen"'))


main()
