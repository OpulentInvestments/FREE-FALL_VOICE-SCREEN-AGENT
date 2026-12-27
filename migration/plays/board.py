"""Chess on the screen: the model only says what is wanted, and the app reads the board, follows the game and makes the moves. The site, its board and all games are invented.

The thinker is a stand-in here: it plays what the piece tells, so that both apps get the same moves. What it is asked is written down.
"""

import random

from ffdrive import chess, chesstable
from plays import BUTTON, DOC, TEXT, browser, desk, piece, row, rule, win

desk.ELSE.setdefault("board", "no")
OUT = []
SITE = "https://chess.example/"
ROWS = [row("New game", BUTTON, 760, 130, 160, 34), row("Resign", BUTTON, 760, 180, 160, 34), row("Moves", TEXT, 760, 230, 160, 300)]
STARTED = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"


def named(move):
    return chess.called(move & 63) + chess.called(move >> 6 & 63) + (" nbrq"[(move >> 12) - 1] if move >> 12 else "")


def do_board(p, now, thinks=(), then=(), memo=None, **more):
    """A task, and those that follow it. Each knows the game as the last one has left it."""
    left = [dict(one) for one in thinks]

    def think(game, seconds=1.5, stop=lambda: False, own=0.8, book=True, avoid=()):
        p.stage("write", ["think", game.fen(), seconds, round(own, 3), book, sorted(map(named, avoid))])
        for _ in range(4):
            if stop():
                break
            p.sleep(0.05)
        legal = {named(move): move for move in game.legal() if move not in avoid}
        if not legal:
            return chess.Thought()
        one = left.pop(0) if left else {}
        by = one.get("by") if one.get("by") in legal else min(legal)
        line, copy = [], game.copy()
        for word in [by, *one.get("line", ())]:
            if (move := {named(m): m for m in copy.legal()}.get(word)) is None:
                break
            line.append(move)
            copy.make(move, True)
        return chess.Thought(legal[by], one.get("worth", 0), line, 9)

    real, chesstable.stockfish.think = chesstable.stockfish.think, think
    try:
        out = [desk.do_work(p, now, memo=memo, **more)]
        for task, answers in then:
            known = dict(memo or {}, chess=out[-1].get("chess"))
            out.append(desk.do_work(p, now, memo=known, **dict(more, task=task, answers=answers)))
        return out
    finally:
        chesstable.stockfish.think = real


def board(rows=STARTED, line=(), at=(210, 110, 512), **more):
    return dict(at=list(at), rows=rows, line=[list(one) for one in line], **more)


def play(title, boards, task, answers, *, thinks=(), rows=ROWS, others=(), pages=(), rules=(), films=(), **args):
    boards = [boards] if isinstance(boards, dict) else boards
    stage = {key: args.pop(key) for key in ("front", "later", "own", "screen", "cursor") if key in args}
    game = dict(rows=list(rows), boards=boards, films=list(films))
    windows = [browser(11, ("Play chess", SITE, "game"), rect=(0, 0, 1000, 700)), *others]
    OUT.append((title, piece(windows, pages=dict(dict(pages), game=game), rules=list(rules), **stage), "board", dict(task=task, answers=answers, thinks=list(thinks), **args)))


def lined(moves, mine=1, wait=0.6, all_=False, first=1):
    """The line of a board: the moves of the own side are waited for, the others come by themselves. `all_`: the user makes the own ones with their own hand."""
    out = []
    for n, by in enumerate(moves):
        own = (1 if n % 2 == 0 else -1) * first == mine
        late = wait if isinstance(wait, (int, float)) else wait[n % len(wait)]
        out.append([by, None if own and not all_ else late])
    return out


def thought(moves, mine=1, first=1, **more):
    return [dict(by=by, **more) for n, by in enumerate(moves) if (1 if n % 2 == 0 else -1) * first == mine]


def uci(text, start=chess.START):
    """Moves as players write them, in the way of the board."""
    game, out = chess.Game(start), []
    for word in text.split():
        move = game.meant(word)[0]
        out.append(named(move))
        game.make(move, True)
    return out


def random_game(seed, steps, start=chess.START):
    """Possible moves, with a love for what is rare: castling, taking in passing, pawns that arrive."""
    dice, game, out = random.Random(seed), chess.Game(start), []
    for _ in range(steps):
        legal = game.legal()
        if not legal or game.over():
            break
        legal = [m for m in legal if not m >> 12 or m >> 12 == chess.QUEEN]
        rare = [
            m for m in legal
            if m >> 12 or abs(game.b[m & 63]) == chess.PAWN and m >> 6 & 63 == game.ep or abs(game.b[m & 63]) == chess.KING and abs((m >> 6 & 63) - (m & 63)) == 2
        ]  # fmt: skip
        pawns = [m for m in legal if abs(game.b[m & 63]) == chess.PAWN]
        move = dice.choice(rare if rare and dice.random() < 0.8 else pawns if pawns and dice.random() < 0.45 else legal)
        out.append(named(move))
        game.make(move, True)
    return out


def told(fen, bottom="white", turn="?", wrong=()):
    """What the model writes when it reads the board. `wrong`: (place, sign) that it has misread."""
    signs = list("".join(chess.Game(fen).rows()))
    if bottom == "black":
        signs = signs[::-1]
    for at, sign in wrong:
        signs[at] = sign
    return "\n".join("".join(signs[8 * n : 8 * n + 8]) for n in range(8)) + f"\nbottom: {bottom}\nturn: {turn}"


def after(fen, *moves):
    """The position after these moves."""
    game = chess.Game(fen)
    for by in moves:
        game.make({named(m): m for m in game.legal()}[by], True)
    return game.fen()


def full(rows):
    return rows + " w KQkq -"


# ---- whole games
for n, (steps, mine, how) in enumerate([
    (44, 1, dict(look=0, edge=True, marks=True)), (40, -1, dict(look=1, turned=True, marks=True, edge=True, slides=0.2)), (36, 1, dict(look=2, asks=True, size=92)), (34, -1, dict(look=5, turned=True, at=(180, 100, 560), marks=True)),
    (30, 1, dict(look=4, at=(300, 150, 336))), (30, 1, dict(look=3, at=(120, 96, 592), slides=0.3, edge=True)),
    (34, -1, dict(look=4, turned=True, at=(180, 100, 560), marks=True)),
]):  # fmt: skip
    moves = random_game(100 + n, steps)
    play(f"a whole game, number {n}", board(line=lined(moves, mine, wait=(0.4, 0.4, 1.3, 1.3, 0.05, 0.05)), **how), "Play chess for me", ["chess play", "done: They do not move any more."], thinks=thought(moves, mine), seconds=900)
SCHOLAR = uci("e4 e5 Bc4 Nc6 Qh5 Nf6 Qxf7#")
FOOL = uci("f3 e5 g4 Qh4#")
STALE = uci("e3 a5 Qh5 Ra6 Qxa5 h5 h4 Rah6 Qxc7 f6 Qxd7+ Kf7 Qxb7 Qd3 Qxb8 Qh7 Qxc8 Kg6 Qe6")
AGAIN = uci("Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1 Ng8")
play("won in four moves", board(line=lined(SCHOLAR)), "Play chess for me", ["chess play", "done: You have won by checkmate."], thinks=thought(SCHOLAR))
play("lost in two moves", board(line=lined(FOOL), marks=True), "Play chess for me", ["chess play", "done: Black has won by checkmate."], thinks=thought(FOOL))
play("nobody can move any more", board(line=lined(STALE)), "Play chess for me", ["chess play", "done: It is a draw."], thinks=thought(STALE))
play("the same position three times", board(line=lined(AGAIN)), "Play chess for me", ["chess play", "done: It is a draw."], thinks=thought(AGAIN))
play("the next game begins", board(line=lined(FOOL)), "Play chess for me, two games", ["chess play", "click New game\nchess play", "chess play", "done: Both games are over."], thinks=thought(FOOL) + thought(SCHOLAR), rules=[rule("click New game", dict(board=[11, board(line=lined(SCHOLAR))]))])
play("the other side begins a new game", board(line=lined(FOOL[:2])), "Play chess for me", ["chess play", "done: ok"], thinks=thought(FOOL[:2]) + thought(SCHOLAR), later=[[9.0, [dict(board=[11, board(line=lined(SCHOLAR), turned=False)])]]])

# ---- in the middle of a game
MIDDLE = "r1bqk2r/ppp2ppp/2n1pn2/3p4/1b1PP3/2N2N2/PPP2PPP/R1BQKB1R"
ENDING = "8/P5k1/8/2Pp4/8/6K1/5p2/8"
LATE = random_game(7, 12, full(MIDDLE))
play("a game that has begun already", board(MIDDLE, lined(LATE)), "Go on with this game", dict(see=["chess play", "done: ok"], board=[told(full(MIDDLE), turn="white")]), thinks=thought(LATE), seconds=60)
# Eight pawns outvote a bishop of the same look: then nobody can read this board, in the Python app too
play("the board is turned, and the model says so", board(MIDDLE, lined(LATE, mine=-1), turned=True, look=1), "I am black. Go on with this game", dict(see=["chess play", "done: ok"], board=[told(full(MIDDLE), bottom="black", turn="white")]), thinks=thought(LATE, mine=-1), seconds=60)
play("the model misreads some of it", board(MIDDLE, lined(LATE), marks=True, last="c6b4"), "Go on", dict(see=["chess play", "done: ok"], board=[told(full(MIDDLE), wrong=[(1, "q"), (9, "."), (30, "P"), (62, "B")])]), thinks=thought(LATE), seconds=40)
play("the model reads it only the second time", board(MIDDLE, lined(LATE)), "Go on", dict(see=["chess play", "done: ok"], board=["I see a board with some pieces.", told(full(MIDDLE), turn="white")]), thinks=thought(LATE), seconds=40)
play("the model cannot read it", board(MIDDLE), "Go on", dict(see=["chess play", "stuck: I cannot read this board."], board=["no", told(full(MIDDLE), wrong=[(4, ".")])]))
play("whose turn it is stands on the board", board(MIDDLE, lined(LATE), marks=True, last="f8b4"), "Which move is best?", dict(see=["chess show", "done: ok"], board=[told(full(MIDDLE), turn="black")]), thinks=thought(LATE, worth=45))
play("somebody is in check, so it is their turn", board("4k3/8/8/8/7b/8/8/R3K2R"), "What should I play?", dict(see=["chess look", "done: ok"], board=[told("4k3/8/8/8/7b/8/8/R3K2R w KQ -", turn="black")]))
play("a pawn arrives and one is taken in passing", board(ENDING, lined(["a7a8q", "d5d4", "a8h8", "g7h8", "c5c6", "f2f1q", "c6c7", "f1f8", "c7c8q", "f8c8"]), at=(210, 110, 480)), "Play on", dict(see=["chess play", "done: ok"], board=[told(ENDING + " w - -", turn="white")]), thinks=thought(["a7a8q", "", "a8h8", "", "c5c6", "", "c6c7", "", "c7c8q"]), seconds=60)
play("it is asked what the pawn becomes", board(ENDING, lined(["a7a8q", "d5d4", "a8a7", "g7f6"]), at=(210, 110, 480), asks=True), "Play on", dict(see=["chess play", "done: ok"], board=[told(ENDING + " w - -", turn="white")]), thinks=thought(["a7a8q", "", "a8a7"]), seconds=60)
play("an engine that wants a knight", board(ENDING, lined(["a7a8n"]), asks=True), "Play on", dict(see=["chess play", "done: ok"], board=[told(ENDING + " w - -", turn="white")]), thinks=[dict(by="a7a8n")] * 3, seconds=60)

ARRIVES = "3qk2r/P2p4/8/2P5/7Q/8/1p4K1/R7"  # every piece is there already, so the new ones are known by their look
TWO = ["a7a8q", "d7d5", "c5d6", "b2a1q", "a8a1", "h8h4", "a1a4", "e8f8"]
play("pawns arrive on both sides, and one is taken in passing", board(ARRIVES, lined(TWO), at=(210, 110, 480)), "Play on", dict(see=["chess play", "done: ok"], board=[told(ARRIVES + " w - -", turn="white")]), thinks=thought(TWO), seconds=60)
play("both sides are asked what the pawn becomes", board(ARRIVES, lined(TWO), asks=True, marks=True, look=2), "Play on", dict(see=["chess play", "done: ok"], board=[told(ARRIVES + " w - -", turn="white")]), thinks=thought(TWO), seconds=60)
play("pawns arrive for black", board(ARRIVES, lined(TWO, mine=-1, wait=1.0), turned=True, asks=True), "Play on for black", dict(see=["chess play", "done: ok"], board=[told(after(ARRIVES + " w - -", "a7a8q"), bottom="black", turn="black"), told(ARRIVES + " w - -", bottom="black", turn="white")]), thinks=thought(TWO, mine=-1), seconds=60)
play("the new queen is read by the model", board(ENDING, lined(["a7a8q", "d5d4", "a8h8", "g7h8"]), at=(210, 110, 480)), "Play on", dict(see=["chess play", "done: ok"], board=[told(ENDING + " w - -", turn="white"), told(after(ENDING + " w - -", "a7a8q", "d5d4"), turn="white")]), thinks=thought(["a7a8q", "", "a8h8"]), seconds=60)

# ---- the moves of the user
KNIGHTS = "4k3/8/8/8/8/2N3N1/8/4K3"
play("the move that the user says", board(line=lined(uci("Nf3 d5"))), "Knight to f3", ["chess move Nf3\ndone: I moved the knight to f3."])
play("a move in words", board(line=lined(uci("e4 d5 exd5")[:3], wait=0.3)), "Pawn to e4, then take on d5", ["chess move pawn to e4", "chess move pawn takes d5", "done: Both moves are made."])
play("a move that is not possible", board(), "Move the king to e4", ["chess move Ke4", "chess move Nf6", "chess move something", "chess move rook a5", "ask: That is not possible. Which move shall it be?"])
play("a move that can mean two", board(KNIGHTS), "Knight to e4", dict(see=["chess move knight to e4", "ask: Which knight, the one from c3 or from g3?"], board=[told(KNIGHTS + " w - -", turn="white")]))
play("a move for the other side, which has it", board(line=[["e2e4", 0.1], ["g8f6", None]]), "Play knight to f6 for black", ["chess move Nf6", "done: ok"])
play("the board takes no move at all", board(takes="none"), "Move the pawn to e4", ["chess move e4", "stuck: The board does not take the move."])
play("the board takes only what is dragged", board(line=lined(FOOL), takes="drag"), "Play for me", ["chess play", "done: ok"], thinks=thought(FOOL))
play("the board does not take the moves of the engine", board(), "Play for me", ["chess play", "stuck: The board does not take my moves."])
play("the last move that the user says", board(line=lined(SCHOLAR[-1:]), rows="r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR"), "Queen takes f7", dict(see=["chess move queen takes f7", "done: Checkmate, you have won."], board=[told("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq -", turn="white")]))

# ---- an arrow for the user
ITALIAN = uci("e4 e5 Nf3 Nc6 Bc4 Bc5 c3 Nf6 d3 d6")
play("an arrow for the next move", board(), "What should I play?", ["chess show\ndone: Move your pawn to e4."], thinks=[dict(by="e2e4", worth=30)])
play("asked for the same arrow again", board(), "What should I play?", ["chess show", "chess show", "done: ok"], thinks=[dict(by="e2e4", worth=170), dict(by="d2d4")])
play("the arrow waits for the other side", board(line=lined(ITALIAN[:4], wait=2.5, all_=True), marks=True), "I am white. Next move?", ["wait", "chess show", "done: ok"], thinks=[dict(by="g1f3", worth=-90), dict(by="f1c4", worth=-700)])
play("arrows for a whole game", board(line=lined(ITALIAN, wait=(3.0, 1.2), all_=True), marks=True, slides=0.2), "Help me win this game", ["chess show always", "done: ok"], thinks=thought(ITALIAN, worth=20), later=[[27.0, [dict(voice="said thank you, that is enough")]]])
play("an arrow until the game is over", board(line=lined(FOOL, wait=1.5, all_=True)), "I play white, help me", ["chess show always", "done: Black has won."], thinks=thought(FOOL, worth=-29000))
play("no arrow for the other side", board(line=lined(ITALIAN[:1], all_=True)), "I am white. Next move?", ["wait", "chess show", "done: Black has the move."], seconds=300)
play("they are black", board(line=lined(ITALIAN[:6], wait=1.6, all_=True), turned=True, look=2), "I'm black, what should I play?", ["chess show white", "chess show", "done: ok"], thinks=thought(ITALIAN, mine=-1, worth=100))
play("a guess about the turn that was wrong", board(MIDDLE, [["f3e5", 4.0]]), "What should I play as black?", dict(see=["chess show", "done: ok"], board=[told(full(MIDDLE))]), thinks=[dict(by="d5e4", worth=61)])

# ---- a question about it
play("who is ahead", board(line=[["e2e4", 0.1], ["d7d5", 0.1], ["e4d5", 0.1]]), "Who is winning?", ["wait", "chess look", "done: White is one pawn ahead."], thinks=[dict(by="d8d5", worth=-40, line=["b1c3", "d5a5"]), dict(by="g8f6", worth=-161, line=["d2d4"]), dict(by="c7c6", worth=-29997)])
play("a question when the game is over", board(line=[[by, 0.05] for by in FOOL]), "Who has won?", ["wait", "chess look", "done: Black has won."])

# ---- what comes between
FLOAT = win(12, "Call", "phone.exe", rect=(300, 200, 640, 460), pid=120, page="call", float=True)
play("a small window lies over the board", board(), "Play for me", ["chess play", "small window close", "chess play", "done: ok"], others=[FLOAT], pages=dict(call=dict(rows=[row("Hang up", BUTTON, 320, 400)])), thinks=thought(FOOL), seconds=30)
play("a message comes up over the board", board(line=lined(FOOL)), "Play for me", ["chess play", "click Close", "chess play", "done: ok"], thinks=thought(FOOL) * 2, later=[[4.0, [dict(row=[11, row("Close", BUTTON, 360, 240, 220, 160, top=True)])]]], rules=[rule("click Close", dict(drop=[11, "Close"]))], seconds=60)
play("the window is moved while it plays", board(line=lined(ITALIAN, wait=2.0)), "Play for me", ["chess play", "done: ok"], thinks=thought(ITALIAN), later=[[6.0, [dict(moved=[11, 90, 40])]], [13.0, [dict(moved=[11, -60, 20])]]], seconds=70)
play("the page jumps while it plays", board(line=lined(ITALIAN, wait=2.0)), "Play for me", ["chess play", "done: ok"], thinks=thought(ITALIAN), later=[[5.4, [dict(board=[11, board("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR", lined(ITALIAN[2:], wait=2.0), at=(230, 150, 440))])]]], seconds=70)
play("another window comes to the front", board(line=lined(ITALIAN, wait=2.0)), "Play for me", ["chess play", "chess play", "done: ok"], thinks=thought(ITALIAN) * 2, later=[[7.0, [dict(add=win(13, "Update", "setup.exe", rect=(100, 80, 900, 640), pid=130, page="ask"))]], [16.0, [dict(gone=13)]]], pages=dict(ask=dict(rows=[row("Later", BUTTON, 400, 500)])), seconds=70)
play("there is no board in the window", [], "Play chess", ["chess play", "chess dance", "stuck: There is no game here."])
play("a second small board beside it", [board(line=lined(FOOL)), board("4k3/8/8/8/8/8/8/4K3", at=(760, 540, 150))], "Play for me", ["chess play", "done: ok"], thinks=thought(FOOL))
play("a film beside the board", board(line=lined(FOOL)), "Play for me", ["chess play", "done: ok"], thinks=thought(FOOL), films=[[740, 300, 200, 120]])
play("nothing moves for a long time", board(line=lined(FOOL[:1])), "Play for me", ["chess play", "done: ok"], thinks=thought(FOOL), seconds=80)
play("the other side thinks for a long time", board(line=lined(ITALIAN[:4], wait=22.0)), "Play for me", ["chess play", "done: ok"], thinks=thought(ITALIAN), seconds=100)
play("moves are taken back", board(line=lined(ITALIAN, wait=1.0)), "Play for me", ["chess play", "done: ok"], thinks=[*thought(ITALIAN[:4]), dict(by="b1c3")], later=[[6.7, [dict(board=[11, board("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR", [["b1c3", None], ["g8f6", 1.0]])])]]], seconds=60)

# ---- the user
play("they say stop", board(line=lined(ITALIAN, wait=3.0)), "Play for me", ["chess play"], thinks=thought(ITALIAN), later=[[6.0, [dict(voice="stop")]]])
play("they speak while it plays", board(line=lined(ITALIAN, wait=2.0)), "Play for me", ["chess play", "chess play", "done: ok"], thinks=thought(ITALIAN), later=[[5.0, [dict(voice="hold")]], [6.2, [dict(voice="said play the bishop to b5")]]], seconds=40)
play("a voice from which no words come", board(line=lined(ITALIAN, wait=2.0)), "Play for me", ["chess play", "done: ok"], thinks=thought(ITALIAN), later=[[3.9, [dict(voice="hold")]], [4.6, [dict(voice="go")]]], seconds=40)
play("the game goes on in the next task", board(line=lined(ITALIAN, wait=0.4), marks=True, look=1), "Make the first move", ["chess move e4", "done: Made."], thinks=[dict(by="g1f3", worth=15), dict(by="f1c4")], then=[["What is best now?", ["chess show", "done: ok"]], ["Play on for me", ["chess play", "done: ok"]]], seconds=60)
play("a game that is known, and another one is there", board(ENDING, lined(["a7a8q"])), "Go on", dict(see=["chess play", "done: ok"], board=[told(ENDING + " w - -", turn="white")]), memo=dict(chess=dict(fen=chess.START, turned=False, mine=1, sure=True, looks={})), thinks=thought(["a7a8q"]), seconds=60)
play("a board in a program of its own", [], "Move the pawn to e4", ["open Chess", "chess move e4", "done: Made."], others=[win(14, "Chess", "chess.exe", rect=(40, 40, 1000, 740), pid=140, page="own")], pages=dict(own=dict(rows=[row("Board", DOC, 60, 80, 700, 640)], boards=[board(line=[["e2e4", None]], at=(100, 100, 600), look=4, edge=True)])))


def all():
    return OUT
