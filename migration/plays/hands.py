"""What the hands do: click by name, press, write, notes, drag, windows and tabs. All of it invented."""

from plays import (
    BUTTON,
    CELL,
    CHECK,
    COMBO,
    DOC,
    EDIT,
    GROUP,
    LINK,
    MENU,
    ROW,
    TAB,
    TEXT,
    TREE,
    browser,
    piece,
    row,
    rule,
    win,
)

# ---- what is done with the live Python app


def do_click(p, now, name, **more):
    return p.names.click(name, now.emit, now.stop, ui_pid=now.own, flight=p.flight(now), **more)


def do_run(p, now, text, focus=0):
    from ffdrive import router as R, window_actions as WA

    chain, instead = WA.continuation(text, R.parse)
    if chain is None:
        chain = WA.plan(text, R.parse)
    if chain is None:
        chain, instead = [R.parse(text)], ""
    router = R.Router(now.emit, now.stop, drive=True)
    router.ui_pid, router.focus_hwnd = now.own, focus
    runner = WA.Runner(now.emit, now.stop, ui_pid=now.own, focus_hwnd=focus, flight=p.flight(now))
    return runner.run(chain, instead, plan_runner=router.run)


def hands(p, now, focus=0, **more):
    one = p.steps.Hands(now.emit, now.stop, ui_pid=now.own, focus_hwnd=focus, **more)
    return one


def do_play(p, now, text):
    from ffdrive import onpage

    return onpage.play(onpage.wish(text), now.emit, now.stop, ui_pid=now.own, flight=p.flight(now))


def do_step(p, now, kind, text, focus=0, **more):
    return hands(p, now, focus).run(kind, text, **more)


def do_put(p, now, hwnd, text, newline=(0x0D,), keys=False):
    one = hands(p, now)
    one.keys = keys
    one.put(p.wu.info(hwnd), text, tuple(newline))
    return one.settle(p.wu.info(hwnd), text, 0.5)


def do_point(p, now, kind, words=(), **more):
    from ffdrive import pointer

    one = pointer.Hands(now.emit, now.stop, ui_pid=now.own)
    said = list(words)
    one.word = lambda name: (word := said.pop(0) if said else "") and dict(text=word)
    return one.run(kind, "", **more)


def do_move(p, now, how, points):
    wu, points = p.wu, [tuple(q) for q in points]
    if how == "drag":
        return wu.drag(*points, should_stop=now.stop)
    if how == "trace":
        return wu.trace(points, should_stop=now.stop)
    return [wu.glide(*q, should_stop=now.stop) for q in points]


def do_focus(p, now, hwnds, seconds=1.0):
    return [[p.wu.focus(hwnd, timeout=seconds) if hwnd > 0 else p.wu.put_away(-hwnd), p.wu.user32.GetForegroundWindow()] for hwnd in hwnds]


def do_aim(p, now, exe, point, how="click", limit=30.0, still=True):
    p.ground.flight = p.flight(now)
    found = p.ground.grounded_click(
        now.emit, now.stop, target="that place", expect_exe=exe, point=tuple(point), validate=lambda win: still, ui_pid=now.own, stale_diff=limit, how=how
    )
    return dict(ok=found["ok"], why=found.get("why", ""), stale=found.get("stale", False), over=found.get("over", ""))


def do_pen(p, now, what, args):
    from ffdrive import strokes

    try:
        lines = getattr(strokes, what)(*args)
    except ValueError as why:
        return str(why)
    lines = lines if what == "letters" else [lines]
    return dict(lines=[[(round(x, 3), round(y, 3)) for x, y in line] for line in lines], seconds=round(sum(map(strokes.seconds, lines)), 3))


def do_which(p, now, how, phrases):
    from ffdrive import switching as S, window_actions as WA

    def told(found):
        return dict(
            win=found.win.hwnd if found.win else 0,
            several=[w.hwnd for w in found.several],
            sure=round(found.sure, 4),
            how=found.how,
        )

    def meant(found):
        return dict(win=found.win.hwnd if found.win else 0, how=found.how, score=round(found.score, 4), ask=found.ask, why=found.why)

    if how == "resolve":
        desk = WA.Desktop(now.own, 0)
        return [meant(desk.resolve(words, want=want, strict=strict)) for words, want, strict in phrases]
    ask = dict(
        find=lambda words: told(S.find(words, now.own)),
        clear=lambda words: S.clear(words, now.own),
        away=lambda words: S.away(words, now.own),
        nearly=lambda words: S.nearly(words, now.own),
        before=lambda steps: getattr(S.before(now.own, int(steps)), "hwnd", 0),
        told=lambda hwnd: S.told(p.window(p.stage("info", int(hwnd))), now.own),
        reach=lambda hwnd: S.reach(p.wu.info(int(hwnd)), now.own),
        name=lambda hwnd: WA.display_name(p.wu.info(int(hwnd))),
    )[how]
    return [ask(words) for words in phrases]


# ---- the pieces

INBOX = [
    row("Inbox", TREE, 10, 60, selected=True),
    row("Sent items", TREE, 10, 100),
    row("Asha Rao, 2 unread", ROW, 200, 60, 500, 50),
    row("Asha Rao", TEXT, 210, 64, 90, 18),
    row("See you on Friday", TEXT, 210, 90, 140, 16),
    row("Tom Berg yesterday", ROW, 200, 120, 500, 50),
    row("Lea Sommer", ROW, 200, 180, 500, 50),
    row("Philippa Berg", ROW, 200, 240, 500, 50),
    row("Reply", BUTTON, 720, 60, 80, 30),
    row("Settings", BUTTON, 900, 10, 80, 26),
    row("Send", BUTTON, 820, 60, 80, 30),
    row("Search mail", EDIT, 300, 10, 200, 26, value=""),
    row("Dark mode", CHECK, 720, 400, 120, 24, toggle=0),
]
MAIL = win(11, "Mail", "mail.exe", page="inbox", product="Blue Mail")
FAR = win(12, "Notes - Notepad", "notepad.exe", cls="Notepad", rect=(100, 80, 900, 600), page="note")
NOTE = [row("Text editor", DOC, 110, 140, 780, 440, value="", focused=True)]
ASHA = dict(rows=[*INBOX, row("Message Asha Rao", EDIT, 200, 620, 500, 40)], title="Asha Rao - Mail")
QUESTION = dict(
    rows=[
        row("Do you want to save changes to Notes?", TEXT, 320, 320, 300, 20),
        row("Save", BUTTON, 320, 380, 80, 28),
        row("Don't save", BUTTON, 420, 380, 90, 28),
        row("Cancel", BUTTON, 530, 380, 80, 28),
    ]
)
TABS = (
    ("Shop - Memory usage - 80 MB", "https://shop.example.com/", "shop"),
    ("Gmail", "https://mail.example.org/", "gmail"),
    ("Wiki: Cats", "https://en.example.net/wiki/Cats", "cats"),
)
PAGES = dict(
    inbox=dict(rows=INBOX),
    asha=ASHA,
    note=dict(rows=NOTE),
    list=dict(rows=[row("Text editor", DOC, 110, 140, 780, 440, value="Shopping\n1. Milk\n2. Eggs", focused=True)]),
    question=QUESTION,
    shop=dict(rows=[row("Buy", BUTTON, 40, 140), row("Milk", LINK, 40, 200)], far=20.0),
    gmail=dict(rows=[row("Compose", BUTTON, 40, 140)]),
    cats=dict(rows=[row("Cats are small", TEXT, 40, 140, 300, 20)], far=100.0),
    empty=dict(rows=[]),
)


def mail(*rules, windows=(), **more):
    return piece([MAIL, FAR, *windows], pages=PAGES, rules=list(rules), **more)


def web(*rules, windows=(), active=0, tabs=TABS, **more):
    return piece([browser(21, *tabs, active=active), *windows], pages=PAGES, rules=list(rules), **more)


def all():
    opens = rule("click Asha Rao, 2 unread", dict(page=[11, "asha"]))
    # ---- a click by name
    yield "a chat by its name", mail(opens), "click", dict(name="Asha Rao", what="chat")
    yield "a name that was misheard", mail(rule("click Philippa Berg", dict(page=[11, "asha"]))), "click", dict(name="Filipa Berg", what="chat")
    yield "nothing of that name", mail(), "click", dict(name="Zebra", wait=0.6)
    yield "it comes a moment later", mail(later=[[0.6, [dict(page=[11, "asha"])]]]), "click", dict(name="Message Asha Rao", what="field")
    yield "sending keeps its own way", mail(), "click", dict(name="Send", what="button")
    yield "nothing changes", mail(), "click", dict(name="Tom Berg")
    yield "a box is ticked", mail(), "click", dict(name="Dark mode")
    yield "it is open already", mail(), "click", dict(name="Inbox")
    yield "a field is ready", mail(), "click", dict(name="Search mail", what="field")
    several = [row(name, BUTTON, 40, 100 + 60 * n) for n, name in enumerate(("Reply", "Reply", "Details", "Reply"))]
    yield (
        "several of the same name",
        piece([win(5, "Talk", "talk.exe", page="p")], pages=dict(p=dict(rows=several))),
        "click",
        dict(name="Reply"),
    )
    two = [row("Asha Rao", ROW, 40, 100, 400), row("Asha Menon", ROW, 40, 160, 400), row("Tom", ROW, 40, 220, 400)]
    yield (
        "two people of that name",
        piece([win(5, "Talk", "talk.exe", page="p")], pages=dict(p=dict(rows=two))),
        "click",
        dict(name="Asha", what="chat"),
    )
    discard = dict(rows=[*INBOX, row("Discard your draft?", TEXT, 400, 300, 200, 20), row("Discard", BUTTON, 400, 340), row("Keep editing", BUTTON, 540, 340)])
    yield (
        "a question comes up",
        piece([MAIL], pages=dict(PAGES, discard=discard), rules=[rule("click Lea Sommer", dict(page=[11, "discard"]))]),
        "click",
        dict(name="Lea Sommer"),
    )
    yield (
        "it moves away before the click",
        mail(opens, later=[[0.05, [dict(shift=[11, "Asha Rao, 2 unread", 0, 60])]]]),
        "click",
        dict(name="Asha Rao, 2 unread", what="exact"),
    )
    over = win(31, "Film", "player.exe", rect=(250, 40, 560, 220), float=True, bare=True)
    yield "another window lies over it", mail(opens, windows=(over,), front=11), "click", dict(name="Asha Rao", what="chat")
    own = win(99, "Freefall", "pythonw.exe", rect=(250, 40, 760, 220), pid=77, float=True, bare=True)
    yield (
        "our own bar lies over it and steps aside",
        mail(opens, windows=(own,), front=11, own=77, later=[[0.4, [dict(gone=99)]]]),
        "click",
        dict(name="Asha Rao", what="chat"),
    )
    yield "our own window is in front", mail(windows=(own,), front=99, own=77), "click", dict(name="Asha Rao", wait=0.5)
    yield (
        "the app does not answer after the click",
        mail(rule("click Asha Rao, 2 unread", dict(silent=[11, 4.0]), dict(later=[4.0, [dict(page=[11, "asha"])]]))),
        "click",
        dict(name="Asha Rao", what="chat"),
    )
    yield (
        "it never answers again",
        mail(rule("click Asha Rao, 2 unread", dict(silent=[11, 400.0]))),
        "click",
        dict(name="Asha Rao", what="chat"),
    )
    yield "stopped on the way", mail(opens, later=[[0.02, [dict(voice="stop")]]]), "click", dict(name="Asha Rao", what="chat")
    yield (
        "a command line is left alone",
        piece([win(5, "Commands", "cmd.exe", page="p")], pages=dict(p=dict(rows=several))),
        "click",
        dict(name="Details", wait=0.5),
    )
    yield (
        "a page for signing in is left alone",
        piece([win(5, "Sign in to your account", "msedge.exe", page="p")], pages=dict(p=dict(rows=several))),
        "click",
        dict(name="Details", wait=0.5),
    )
    chat = piece([win(5, "Claude", "claude.exe", page="p")], pages=dict(p=dict(rows=several)))
    yield "an assistant that nobody named", chat, "click", dict(name="Details", wait=0.5)
    yield "an assistant that was named", chat, "click", dict(name="Details", named_apps=["claude.exe"])

    # ---- keys
    for keys in ("ctrl+s", "down x5", "ctrl+shift+t", "win+d", "alt+f4", "f5", "ctrl+plus", "numpad7", "menu", "shift+tab x2"):
        yield "press " + keys, mail(), "step", dict(kind="press", text=keys)
    yield "press with our own window in front", mail(windows=(own,), front=99, own=77), "step", dict(kind="press", text="ctrl+c", focus=11)
    yield "press with nothing in front", mail(windows=(own,), front=99, own=77), "step", dict(kind="press", text="ctrl+c")
    yield "press into an assistant", chat, "step", dict(kind="press", text="enter")
    yield "press while Windows asks for something", mail(later=[[0.0, [dict(shut=True)]]]), "step", dict(kind="press", text="enter")
    yield "press until stopped", mail(later=[[0.3, [dict(voice="stop")]]]), "step", dict(kind="press", text="down x50")
    yield (
        "another window comes up while it presses",
        mail(later=[[0.3, [dict(front=12)]]]),
        "step",
        dict(kind="press", text="down x50"),
    )

    # ---- writing
    asha = piece([win(11, "", "mail.exe", page="asha")], pages=PAGES, rules=[])
    typing = lambda **more: piece(
        [win(11, "", "mail.exe", page="t", **more)], pages=dict(t=dict(title="Chat", rows=[row("Message", EDIT, 200, 620, 500, 40, value="", focused=True)]))
    )
    for name, text, more in (
        ("letters and Tamil", "Hello, வணக்கம்! naïve €5", {}),
        ("smileys", "Nice 😀👍🏽", {}),
        ("two lines", "One\nTwo", {}),
        ("two lines in a chat", "One\nTwo", dict(newline=[0x10, 0x0D])),
        ("with the keys of the keyboard", "Ab 9 ü வ\nend", dict(keys=True)),
    ):
        yield "write " + name, typing(), "put", dict(hwnd=11, text=text, **more)
    yield "write fast into Edge", typing(cls="Chrome_WidgetWin_1"), "put", dict(hwnd=11, text="Quick text")
    yield (
        "another window comes up while it writes",
        dict(typing(), later=[[0.05, [dict(add=dict(FAR, page="note"))]]]),
        "put",
        dict(hwnd=11, text="This goes nowhere else"),
    )
    yield "stopped while it writes", dict(typing(), later=[[0.05, [dict(voice="stop")]]]), "put", dict(hwnd=11, text="This ends in the middle")
    yield "write into Notepad at once", piece([FAR], pages=PAGES), "put", dict(hwnd=12, text="Three\nshort\nlines")

    # ---- notes
    new = dict(add=dict(FAR, hwnd=13, title="Untitled - Notepad"))
    yield "a note into the empty page", piece([FAR, MAIL], pages=PAGES), "step", dict(kind="note", text="Milk\nEggs ")
    yield "a note with Notepad closed", mail(rule("open notepad.exe", dict(later=[0.7, [new]])), windows=()), "step", dict(kind="note", text="Milk")
    full = dict(FAR, page="list")
    yield "a note beside another one", piece([full], pages=PAGES), "step", dict(kind="note", text="A new one")
    asks = dict(FAR, page="question")
    yield (
        "a question blocks Notepad",
        piece([asks], pages=PAGES, rules=[rule("open notepad.exe", dict(later=[0.4, [new]]))]),
        "step",
        dict(kind="note", text="A new one"),
    )
    yield "Notepad does not open", piece([MAIL], pages=PAGES), "step", dict(kind="note", text="A new one")
    yield "Notepad does not come forward", piece([MAIL, dict(FAR, stubborn=True)], pages=PAGES), "step", dict(kind="note", text="A new one")
    yield "go on with a list", piece([full], pages=PAGES), "step", dict(kind="add", text="Bread\nButter", hwnd=12, start="Shopping")
    yield "go on with a note that is closed", piece([FAR], pages=PAGES), "step", dict(kind="add", text="Bread", hwnd=77, start="Shopping")

    # ---- the pointer
    yield "the way of the pointer", mail(), "move", dict(how="glide", points=[[100, 100], [101, 100], [1200, 700], [640, 400]])
    yield "drag", mail(rule("drag Lea Sommer > Sent items", dict(drop=[11, "Lea Sommer"]))), "move", dict(how="drag", points=[[300, 200], [60, 110]])
    yield "a line", mail(), "move", dict(how="trace", points=[[300, 200], [340, 260], [420, 262], [421, 262]])
    yield "a drag that is stopped", mail(later=[[0.5, [dict(voice="stop")]]]), "move", dict(how="drag", points=[[300, 200], [60, 110]])
    lea = dict(x=300, y=200, hwnd=11, title="Lea Sommer", role=ROW, rect=[200, 180, 500, 50])
    bare = dict(x=300, y=200, hwnd=11)
    for how in ("click", "double", "right", "move"):
        yield f"point: {how}", mail(), "point", dict(kind="point", how=how, **bare)
    yield "point with ctrl and shift", mail(), "point", dict(kind="point", how="click", hold=["ctrl", "shift"], **lea)
    yield "point at a control that moved", mail(), "point", dict(kind="point", how="click", **dict(lea, rect=[200, 280, 500, 50]))
    yield "point where another window is", mail(windows=(over,), front=11), "point", dict(kind="point", how="click", **bare)
    yield (
        "point, and it asks something",
        piece([MAIL], pages=dict(PAGES, discard=discard), rules=[rule("click Lea Sommer", dict(page=[11, "discard"]))]),
        "point",
        dict(kind="point", how="click", **lea),
    )
    sent = dict(x=60, y=110, hwnd=11, title="Sent items", role=TREE, rect=[10, 100, 120, 30])
    yield "drag a mail", mail(rule("drag Lea Sommer > Sent items", dict(drop=[11, "Lea Sommer"]))), "point", dict(kind="drag", start=lea, end=sent)
    yield "drag, and it stays", mail(), "point", dict(kind="drag", start=lea, end=sent)
    yield "drag, stopped in between", mail(later=[[0.6, [dict(voice="stop")]]]), "point", dict(kind="drag", start=lea, end=sent)
    long = piece([win(5, "Long", "reader.exe", page="p")], pages=dict(p=dict(rows=[row("Line", TEXT, 100, 100)], far=0.0)))
    spot = dict(x=500, y=400, hwnd=5)
    yield "scroll to the end", long, "point", dict(kind="roll", way="down", **spot)
    yield "scroll until told to stop", long, "point", dict(kind="roll", way="down", words=["", "faster", "", "up", "hold", "", "go", "slower", "", "stop"], **spot)
    yield "scroll where nothing moves", mail(), "point", dict(kind="roll", way="up", **bare)

    # ---- one checked click
    for how in ("click", "double", "right"):
        yield f"a checked {how}", mail(), "aim", dict(exe="mail.exe", point=[450, 205], how=how)
    yield "a click while something moves there", mail(later=[[0.05, [dict(value=[11, "Lea Sommer", "typing"])]]]), "aim", dict(exe="mail.exe", point=[230, 200], limit=1.0)
    yield "a click in another app", mail(), "aim", dict(exe="notepad.exe", point=[450, 205])
    yield "a click beside the window", mail(), "aim", dict(exe="mail.exe", point=[1100, 750])
    yield "a click beside the screen", mail(), "aim", dict(exe="mail.exe", point=[1400, 205])
    yield "a click on what is not there any more", mail(), "aim", dict(exe="mail.exe", point=[450, 205], still=False)
    yield "a click into a command line", piece([win(5, "Commands", "cmd.exe")]), "aim", dict(exe="cmd.exe", point=[450, 205])
    secret = [row("Password", EDIT, 200, 200, 300, 30, sealed=True, value="invented"), row("Go", BUTTON, 200, 260)]
    login = piece([win(5, "Account", "msedge.exe", page="p")], pages=dict(p=dict(rows=secret)))
    yield "a click into a password field", login, "aim", dict(exe="msedge.exe", point=[300, 215])
    yield "a click beside a password field", login, "aim", dict(exe="msedge.exe", point=[250, 275])
    yield "a click while Windows asks for something", mail(later=[[0.0, [dict(shut=True)]]]), "aim", dict(exe="mail.exe", point=[450, 205])

    # ---- to the front
    yield "to the front", mail(), "focus", dict(hwnds=[12, 12, 11])
    small = dict(FAR, minimised=True)
    yield "to the front out of the taskbar", piece([MAIL, small], pages=PAGES), "focus", dict(hwnds=[12, -12, 12])
    yield "it does not come", piece([MAIL, dict(FAR, stubborn=True)], pages=PAGES), "focus", dict(hwnds=[12, -12], seconds=0.5)
    over_all = win(3, "Task View", "explorer.exe", cls="XamlExplorerHostIslandWindow", rect=(0, 0, 1280, 800))
    yield "the task view is closed first", mail(rule("press escape", dict(gone=3)), windows=(over_all,), front=3), "focus", dict(hwnds=[12])
    yield "the task view stays", mail(windows=(over_all,), front=3), "focus", dict(hwnds=[12])
    yield "no window comes after a stop", mail(later=[[0.0, [dict(voice="stop")]]]), "focus", dict(hwnds=[12, -11])

    # ---- the pen
    for text, size in (("ABCDEFGHIJKLM", 28), ("NOPQRSTUVWXYZ", 40), ("0123456789", 28), ("Hello World", 28), ("a.b,c:d;e!f?g-h+i=j/", 60), ("(k)l'm\"n°o%p*q<r>s_t#u&v", 33), ("Two\nlines", 10), ("“ab” – x × …", 28), ("நன்றி", 28), ("ß", 28), ("tiny", 1)):
        yield f"the pen writes {text!r}", mail(), "pen", dict(what="letters", args=[400, 300, text, size])
    for args in ([400, 300, 50], [400, 300, 50, 20], [10, 10, 3], [400, 300, 900]):
        yield f"the pen draws a ring {args}", mail(), "pen", dict(what="circle", args=args)
    yield "the pen draws a box", mail(), "pen", dict(what="box", args=[10, 20, 300, 200])
    yield "the pen draws a tiny box", mail(), "pen", dict(what="box", args=[10, 20, 13, 22])

    # ---- windows
    folder = win(41, "Papers", "explorer.exe", cls="CabinetWClass", page="papers")
    papers = dict(papers=dict(title="Papers", rows=[row("Address: C:\\Papers", 50021, 100, 10, 500, 24), row("Plan.txt", ROW, 100, 100, 400, 24)]))
    trips = dict(trips=dict(title="Trips", rows=[row("Address: C:\\Trips", 50021, 100, 10, 500, 24)]))
    yield "minimise this", mail(), "run", dict(text="minimize this window")
    yield "minimise what stays", piece([dict(MAIL, stubborn=True)], pages=PAGES), "run", dict(text="minimize this window")
    yield "maximise this", mail(), "run", dict(text="maximize this window")
    yield "maximise what is large", piece([dict(MAIL, maximised=True)], pages=PAGES), "run", dict(text="maximize this")
    yield "restore this", piece([dict(MAIL, maximised=True)], pages=PAGES), "run", dict(text="restore this window")
    yield "restore what is normal", mail(), "run", dict(text="restore this window")
    yield "minimise everything", mail(windows=(folder,)), "run", dict(text="minimize all windows")
    yield "the desktop, but one stays", mail(windows=(dict(folder, stubborn=True),)), "run", dict(text="show the desktop")
    yield "the desktop, but one is of the administrator", mail(windows=(dict(folder, stubborn=True, elevated=True),)), "run", dict(text="show the desktop")
    yield "close this window", mail(), "run", dict(text="close this window")
    ask = win(14, "Mail", "mail.exe", pid=110, owner=11, popup=False, rect=(300, 280, 700, 440), page="question")
    yield "close, and it asks in a window", mail(rule("close 11", dict(add=ask))), "run", dict(text="close this window")
    yield "close, and it asks inside", piece([FAR], pages=PAGES, rules=[rule("close 12", dict(page=[12, "question"]))]), "run", dict(text="close this window")
    yield "close, and it stays", mail(rule("close 11")), "run", dict(text="close this window")
    yield "close a command line", piece([win(5, "Commands", "cmd.exe")]), "run", dict(text="close this window")
    yield "close while it hangs", piece([dict(MAIL, silent=-1.0)], pages=PAGES), "run", dict(text="close this window")
    said = "close this window\nYou asked: Notepad asks: Do you want to save changes to Notes? Say “Save”, “Don't save” or “leave it open”.\nThe user answered: "
    for answer in ("save it", "don't save", "leave it open"):
        gone = [rule(f"click {name}", dict(gone=12)) for name in ("Save", "Don't save")] + [rule("click Cancel", dict(page=[12, "note"]))]
        yield "answer: " + answer, piece([asks], pages=PAGES, rules=gone), "run", dict(text=said + answer)
    yield "answer a question that is gone", piece([FAR], pages=PAGES), "run", dict(text=said + "save it")
    yield "back in a folder", piece([folder], pages={**papers, **trips}, rules=[rule("press alt+left", dict(page=[41, "trips"]))]), "run", dict(text="go back")
    yield "back where nothing says where it is", mail(), "run", dict(text="go back")
    yield "nothing is open", piece([win(99, "Freefall", "pythonw.exe", pid=77)], own=77), "run", dict(text="minimize this window")
    yield "close with our own window in front", mail(windows=(own,), front=99, own=77), "run", dict(text="close this window", focus=11)
    yield "a secure screen", mail(later=[[0.0, [dict(shut=True)]]]), "run", dict(text="minimize this window")

    # ---- scrolling
    yield "scroll a page", web(), "run", dict(text="scroll down")
    yield "scroll at the end", web(active=2), "run", dict(text="scroll down")
    yield "scroll to the top", web(active=2), "run", dict(text="scroll to the top")
    wheel = piece([win(5, "Map", "map.exe", page="p")], pages=dict(p=dict(rows=[row("Map", TEXT, 100, 100)], films=[])), rules=[rule("scroll down", dict(value=[5, "Map", "moved"]))])
    yield "scroll with the wheel", wheel, "run", dict(text="scroll down")
    yield "scroll with the wheel, and nothing moves", wheel, "run", dict(text="scroll up a bit")
    yield "scroll what is covered", mail(windows=(dict(over, rect=[300, 250, 800, 600]),), front=11), "run", dict(text="scroll down")

    # ---- tabs
    yield "a new tab", web(), "run", dict(text="open a new tab")
    yield "the next tab", web(), "run", dict(text="next tab")
    yield "the tab before", web(), "run", dict(text="previous tab")
    yield "only one tab", web(tabs=TABS[:1]), "run", dict(text="next tab")
    yield "close the tab", web(active=1), "run", dict(text="close this tab")
    yield "close the page", web(active=1), "run", dict(text="close this")
    yield "close the last tab", web(tabs=TABS[1:2]), "run", dict(text="close this tab")
    yield "close the last empty tab", web(tabs=[["New tab", "", "empty"]]), "run", dict(text="close this tab")
    yield "a tab that does not close", web(rule("press ctrl+w")), "run", dict(text="close this tab")
    yield "a closed tab again", piece([dict(browser(21, *TABS[:1]), shut=[dict(title="Gmail", url="https://mail.example.org/", page="gmail")])], pages=PAGES), "run", dict(text="reopen the closed tab")
    yield "no tab was closed", web(), "run", dict(text="reopen the closed tab")
    yield "all but this tab", web(active=1), "run", dict(text="close all other tabs")
    yield "all but one of its name", web(), "run", dict(text="close all tabs except gmail")
    yield "all but one that is not there", web(), "run", dict(text="close all tabs except zebra")
    leave = win(22, "Leave site?", "msedge.exe", pid=210, owner=21, rect=(300, 200, 700, 400), page="leave")
    stays = dict(PAGES, leave=dict(rows=[row("Changes may not be saved", TEXT, 320, 240, 200), row("Leave", BUTTON, 320, 300), row("Cancel", BUTTON, 460, 300)]))
    yield (
        "a tab asks before it goes",
        dict(web(rule("close tab Gmail", dict(later=[0.05, [dict(add=leave)]])), rule("click Leave", dict(gone=22), dict(untab=[21, "Gmail"]))), pages=stays),
        "run",
        dict(text="close all other tabs"),
    )
    yield "back in the browser", piece([dict(browser(21, *TABS), tabs=[dict(title="Shop", url="https://shop.example.com/milk", page="shop", active=True, past=["https://en.example.net/"])])], pages=PAGES, sites=[dict(url="https://en.example.net/", title="Wiki", page="cats", takes=0.3)]), "run", dict(text="go back")
    yield "nothing to go back to", web(), "run", dict(text="go back")
    yield "tabs without a browser", mail(), "run", dict(text="open a new tab")
    yield "a tab while a key is held", web(later=[[0.0, [dict(hold=[0x11, True])]], [1.1, [dict(hold=[0x11, False])]]]), "run", dict(text="next tab")
    yield "a tab while a key hangs", web(later=[[0.0, [dict(hold=[0x10, True])]]]), "run", dict(text="next tab")
    editor = win(51, "Code", "editor.exe", page="code")
    code = dict(code=dict(rows=[row("main.txt", TAB, 10, 40, 160), row("Close main.txt", BUTTON, 140, 44, 20, 20), row("other.txt", TAB, 180, 40, 160, selected=True), row("Close other.txt", BUTTON, 310, 44, 20, 20)]))
    less = dict(less=dict(rows=[row("main.txt", TAB, 10, 40, 160, selected=True), row("Close main.txt", BUTTON, 140, 44, 20, 20)]))
    yield "close a file in an editor", piece([editor], pages={**code, **less}, rules=[rule("press ctrl+w", dict(page=[51, "less"]))]), "run", dict(text="close this")

    # ---- apps
    paint = dict(add=win(61, "Untitled - Paint", "mspaint.exe"))
    apps = [["calculator", "calc!App"], ["paint", "paint!App"], ["blue mail", "BlueMail"], ["photos", "photos!App"], ["windows terminal", "term!App"]]
    yield "open Paint", mail(rule("open mspaint.exe", dict(later=[0.8, [paint]])), apps=apps), "run", dict(text="open paint")
    yield "open Paint, which is open", mail(windows=(win(61, "Untitled - Paint", "mspaint.exe", minimised=True),), apps=apps), "run", dict(text="open paint")
    yield "open Paint, and nothing comes", mail(rule("open mspaint.exe")), "run", dict(text="open paint")
    yield "Windows cannot start it", mail(), "run", dict(text="open paint")
    calc = win(62, "Calculator", "applicationframehost.exe", inner=dict(hwnd=63, title="Calculator", cls="Windows.UI.Core.CoreWindow", exe="calculatorapp.exe", pid=630, rect=[0, 0, 300, 400]))
    yield "open the calculator", mail(rule("open calc.exe", dict(later=[0.5, [dict(add=calc)]]))), "run", dict(text="open calculator")
    yield "open an app of the Start menu", mail(rule("open explorer.exe shell:AppsFolder\\photos!App", dict(later=[0.5, [dict(add=win(64, "Photos", "photosapp.exe"))]])), apps=apps), "run", dict(text="open photos")
    yield "open an app that is there by its maker's name", mail(front=12, apps=apps), "run", dict(text="open blue mail")
    yield "something else comes up", mail(rule("open explorer.exe", dict(later=[0.5, [dict(add=win(65, "Welcome", "setup.exe"))]])), apps=apps), "run", dict(text="open photos")
    yield "open a folder", mail(rule("open explorer.exe", dict(later=[0.4, [dict(add=folder)]]))), "run", dict(text="open file explorer")

    # ---- a song or a film on the page
    yield from music()

    # ---- which window
    claude = [win(n, title, "claude.exe", product="Claude", pid=700) for n, title in ((71, "Port the app - Claude"), (72, "Holiday plans in Spain - Claude"))]
    many = [
        browser(21, ("Cats - Wiki", "https://en.example.net/", "cats"), ("Gmail", "https://mail.example.org/", "gmail"), pid=210),
        *claude,
        win(73, "ChatGPT", "chatgpt.exe", product="ChatGPT"),
        win(74, "notes.txt - Notepad", "notepad.exe", minimised=True),
        win(75, "Budget 2026.xlsx - Excel", "excel.exe", product="Microsoft Excel"),
        win(76, "Film", "player.exe", float=True, bare=True, rect=(900, 500, 1200, 700)),
        win(77, "Palette", "paint.exe", tool=True),
        win(78, "Commands", "cmd.exe"),
        win(99, "Freefall", "pythonw.exe", pid=990),
        win(2, "Program Manager", "explorer.exe", cls="Progman"),
    ]
    stage = piece(many, own=990, pages=PAGES, apps=[["blender", "b"], ["microsoft to do", "todo"]])
    names = "claude|cloud code|claude 2|claude 3|second claude|the other claude window|holiday plans in spain|holiday spain plans|chat gpt|charger pt|notepad|excel|budget|gmail|cats|edge|browser|film|commands|the|claude window|microsoft edge|port app|note pad|blender|another browser".split("|")
    yield "which window: find", stage, "which", dict(how="find", phrases=names)
    yield "which window: find, with Claude in front", dict(stage, front=71), "which", dict(how="find", phrases=names)
    says = [
        "go to claude", "switch to the second claude window", "okay, go to the other claude window", "go to chat gpt", "go back to notepad", "open excel", "show me the excel window",
        "go to cloud code", "switch back", "previous window", "go to the last app", "go to microsoft to do", "go to blender", "go to gmail.com", "go to claude and type hello", "switch to edge",
        "focus on budget 2026", "go to holiday plans in spain", "bring up notepad", "go to the settings",
    ]  # fmt: skip
    yield "which window: said plainly", stage, "which", dict(how="clear", phrases=says)
    yield "which window: said plainly, with Claude in front", dict(stage, front=71), "which", dict(how="clear", phrases=says)
    yield "which window: put away", stage, "which", dict(how="away", phrases=["minimize claude", "hide the second claude window", "put away notepad", "minimize everything", "hide the music", "please minimise excel", "minimize 50%"])
    yield "which window: nearly", stage, "which", dict(how="nearly", phrases=["go to Charger PT", "open exel", "switch to clawed", "go to youtube", "go to chatgpt", "show me the note bad", "open blender"])
    yield "which window: before", stage, "which", dict(how="before", phrases=[1, 2, 3, 9])
    yield "which window: told", stage, "which", dict(how="told", phrases=[21, 71, 73])
    yield "which window: names", stage, "which", dict(how="name", phrases=[21, 71, 73, 74, 75, 76, 99])
    yield "which window: reach", stage, "which", dict(how="reach", phrases=[72, 74, 21])
    asked = [
        [words, "any", strict]
        for words in ("this", "it", "that window", "the previous app", "the other window", "claude", "chat gpt", "strategy pt", "notepad", "browser", "this browser", "excel", "cats", "zebra", "the current app", "this zebra", "not pad", "edge", "claude window", "")
        for strict in (False, True)
    ] + [["cats", "browser", False], ["gmail", "browser", False], ["", "browser", False]]
    yield "which window: resolve", stage, "which", dict(how="resolve", phrases=asked)
    yield "which window: resolve, with Claude in front", dict(stage, front=72), "which", dict(how="resolve", phrases=asked)


VIDEO = "https://www.youtube.com/watch?v="


def song(n, title, who, y=None, address=None, **more):
    """A line of a list: the button that shows under the pointer, the name, and who sings it."""
    y = 200 + 70 * n if y is None else y
    return [
        row(title, LINK, 200, y, 300, 30, value=address or f"https://music.youtube.com/watch?v=song{n}&list=PL7", **more),
        row(f"Play {title}", BUTTON, 40, y - 5, 40, 40, **more),
        row(who, LINK, 520, y, 160, 30, value=f"https://music.youtube.com/channel/{who.replace(' ', '')}", **more),
    ]


def playing(title, artist="", state="Playing", source="Edge"):
    return dict(plays=[dict(source=source, state=state, title=title, artist=artist)])


def music():
    """Everything is invented, the songs as well."""
    page = row("Evening songs - YouTube Music", DOC, 0, 100, 1000, 600, value="https://music.youtube.com/playlist?list=PL7")
    songs = [*song(0, "Silver Lines", "The Band"), *song(1, "Parsley", "Ada Finch"), *song(2, "Blue Door", "Omar Vale")]
    list_ = dict(list=dict(rows=[page, *songs]))
    film = row("A long way home - YouTube", DOC, 0, 100, 1000, 600, value=VIDEO + "home1")
    player = row("Play (k)", BUTTON, 100, 500, 60, 40)
    watch = dict(watch=dict(rows=[film, player, row("Next", BUTTON, 180, 500, 60, 40)]))
    cookies = [row("We use cookies and other data", TEXT, 200, 300, 500, 40), row("Reject all", BUTTON, 200, 380, 150, 40), row("Accept all", BUTTON, 400, 380, 150, 40), row("Manage cookies", LINK, 600, 380, 150, 40, value="https://x.example/")]

    def on(page, *rules, title="Evening songs", url="https://music.youtube.com/playlist?list=PL7", **more):
        pages = more.pop("pages", {**list_, **watch})
        return piece([browser(21, (title, url, page))], pages=pages, rules=list(rules), **more)

    def start(what, after=0.8):
        return rule("click *", dict(later=[after, [what]]))

    first = "Play number 1 on this page"
    clip = "Play the video on this page"
    yield "play the first song", on("list", rule("click Play Silver Lines", dict(later=[0.8, [playing("Silver Lines", "The Band")]]))), "play", dict(text=first)
    yield "play the third song", on("list", rule("click Play Blue Door", dict(later=[0.8, [playing("Blue Door")]]))), "play", dict(text="Play number 3 on this page")
    yield "play a song that is not there", on("list"), "play", dict(text="Play number 9 on this page")
    yield "play this playlist", on("list", rule("click *", dict(later=[0.5, [playing("Parsley", "Ada Finch")]]))), "play", dict(text="Play this playlist")
    yield "the song plays already", on("list", playing=playing("Silver Lines", "The Band")["plays"]), "play", dict(text=first)
    yield "something else plays, and is paused first", on("list", start(playing("Silver Lines", "The Band")), playing=playing("Old Film", source="Player")["plays"]), "play", dict(text=first)
    yield "it does not begin", on("list", rule("click *")), "play", dict(text=first)
    yield "something else goes on", on("list", start(playing("Rain", "Nobody"))), "play", dict(text=first)
    yield "it is loaded, but paused", on("list", rule("click Play Silver Lines", playing("Silver Lines", state="Paused"))), "play", dict(text=first)
    yield "play the video", on("watch", start(playing("A long way home")), title="A long way home - YouTube", url=VIDEO + "home1"), "play", dict(text=clip)
    yield "play the video, and nothing begins", on("watch", rule("click *"), title="A long way home - YouTube", url=VIDEO + "home1"), "play", dict(text=clip)
    yield "play the video, and another title is told", on("watch", start(playing("home, the film")), title="A long way home - YouTube", url=VIDEO + "home1"), "play", dict(text=clip)
    yield "no player and no video", on("none", pages=dict(none=dict(rows=[film, row("Hello", TEXT, 100, 200)]))), "play", dict(text=clip)
    yield "nobody is in front", piece([win(12, "Notes", "notes.exe", minimised=True)], front=0), "play", dict(text=clip)
    yield "a window that may not be used", piece([win(12, "Passwords", "keepass.exe")]), "play", dict(text=clip)
    yield "stop while it plays", on("list", rule("click *"), later=[[3.0, [dict(voice="stop")]]]), "play", dict(text=first)
    yield "stop before it is pressed", on("list", later=[[0.05, [dict(voice="stop")]]]), "play", dict(text=first)

    # an advertisement comes first
    ad = dict(ad=dict(rows=[film, row("Sponsored", TEXT, 100, 420), player]), adskip=dict(rows=[film, row("Ad 1 of 2", TEXT, 100, 420), row("Skip ad", BUTTON, 700, 480, 120, 40)]))
    clips = {**list_, **ad, "clips": dict(rows=[row("Clips", DOC, 0, 100, 1000, 600, value="https://www.youtube.com/@band/videos"), row("Silver Lines", LINK, 100, 200, 300, 40, value=VIDEO + "s1"), row("Blue Door", LINK, 100, 300, 300, 40, value=VIDEO + "s2")])}
    where = dict(title="Clips", url="https://www.youtube.com/@band/videos", pages=clips)
    begins = [dict(page=[21, "ad"]), playing("Buy more shoes")]
    ends = dict(later=[6.0, [dict(drop=[21, "Sponsored"]), playing("Silver Lines", "The Band")]])
    yield "an advertisement first", on("clips", rule("click Silver Lines", *begins, ends), **where), "play", dict(text=first)
    there = [dict(visit=VIDEO + "s1"), dict(page=[21, "ad"]), playing("Buy more shoes")]
    yield "an advertisement on the page of the song", on("clips", rule("click Silver Lines", *there, ends), sites=[dict(url=VIDEO + "s1", title="Silver Lines - YouTube", page="ad")], **where), "play", dict(text=first)
    yield "an advertisement that never ends", on("clips", rule("click Silver Lines", *begins), **where), "play", dict(text=first)
    skip = [rule("click Silver Lines", dict(page=[21, "adskip"]), playing("Buy more shoes")), rule("click Skip ad", dict(page=[21, "watch"]), playing("Silver Lines", "The Band"))]
    yield "an advertisement that can be skipped", on("clips", *skip, title="Clips", url="https://www.youtube.com/@band/videos", pages={**clips, **watch}), "play", dict(text=first)

    # the page wants an account, or shows the song first
    wall = dict(wall=dict(rows=[film, row("Sign up free to listen", TEXT, 200, 300, 400, 60), row("Sign up", BUTTON, 200, 400)]))
    yield "the page wants an account", on("clips", rule("click Silver Lines", dict(page=[21, "wall"])), title="Clips", url="https://www.youtube.com/@band/videos", pages={**clips, **wall}), "play", dict(text=first)
    inside = dict(inside=dict(rows=[row("Silver Lines - Songs", DOC, 0, 100, 1000, 600, value="https://songs.example/track/7"), row("Play Silver Lines", BUTTON, 300, 300, 200, 40)]))
    yield "a link that opens the page of the song", on("clips", rule("click Silver Lines", dict(page=[21, "inside"])), rule("click Play Silver Lines", dict(later=[0.6, [playing("Silver Lines")]])), title="Clips", url="https://www.youtube.com/@band/videos", pages={**clips, **inside}), "play", dict(text=first)
    yield "the page of the song does not play either", on("clips", rule("click Silver Lines", dict(page=[21, "inside"])), rule("click Play Silver Lines"), title="Clips", url="https://www.youtube.com/@band/videos", pages={**clips, **inside}), "play", dict(text=first)

    # what lies over it
    gone = [dict(drop=[21, one["title"]]) for one in cookies]
    asks = dict(asks=dict(rows=[page, *cookies]))
    comes = [dict(row=[21, one]) for one in songs]
    yield "a question about cookies comes first", on("asks", rule("click Reject all", *gone, *comes), start(playing("Silver Lines")), pages=asks), "play", dict(text=first)
    yield "a question about cookies that stays", on("asks", rule("click Reject all"), pages=asks), "play", dict(text=first)
    over = dict(over=dict(rows=[page, *songs, row("We use cookies", TEXT, 55, 180, 20, 60), *[dict(one, rect=[one["rect"][0], one["rect"][1] + 200, *one["rect"][2:]]) for one in cookies]]))
    yield "a question about cookies lies over the song", on("over", rule("click Reject all", *gone, dict(drop=[21, "We use cookies"])), start(playing("Silver Lines")), pages=over), "play", dict(text=first)
    cover = dict(cover=dict(rows=[page, *songs, row("Try it for free for three months", CELL, 55, 180, 20, 60)]))
    yield "something lies over the song", on("cover", pages=cover), "play", dict(text=first)
    yield "something lies over the song, and goes away when it scrolls", on("cover", rule("scroll", dict(drop=[21, "Try it for free for three months"])), start(playing("Silver Lines")), pages=cover), "play", dict(text=first)
    for at in (0.27, 0.31, 0.35, 0.39, 0.43):
        yield f"the song moves, {at}", on("list", start(playing("Silver Lines")), later=[[at, [dict(shift=[21, "Play Silver Lines", 0, 140]), dict(shift=[21, "Silver Lines", 0, 140]), dict(shift=[21, "The Band", 0, 140])]]]), "play", dict(text=first)
        yield f"the song is gone, {at}", on("list", later=[[at, [dict(drop=[21, "Play Silver Lines"]), dict(drop=[21, "Silver Lines"])]]]), "play", dict(text=first)
        yield f"another window comes before it is pressed, {at}", on("list", later=[[at, [dict(add=win(33, "Update", "update.exe", rect=(100, 100, 900, 600)))]]]), "play", dict(text=first)
    twins = dict(twins=dict(rows=[page, *song(0, "Silver Lines", "The Band"), *song(1, "Silver Lines", "Ada Finch"), *song(2, "Blue Door", "Omar Vale")]))
    yield "two films", on("two", pages=dict(two=dict(rows=[row("Films", DOC, 0, 100, 1000, 600, value="https://www.youtube.com/@films/videos"), row("Short film", LINK, 100, 200, 300, 40, value=VIDEO + "f1"), row("Long film", LINK, 100, 300, 300, 40, value=VIDEO + "f2")])), title="Films", url="https://www.youtube.com/@films/videos"), "play", dict(text=clip)
    yield "two songs with one name", on("twins", pages=twins), "play", dict(text="Play this song on this page")
