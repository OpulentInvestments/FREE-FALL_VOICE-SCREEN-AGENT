"""What the tests of the Python app ask of the hands, as pieces for the invented Windows: tests/benchmark/test_guard.py, test_onpage.py,
test_switching.py, test_everyday.py and test_offline.py. All names are invented."""

from plays import BUTTON, CELL, DOC, EDIT, LINK, ROW, TAB, TEXT, browser, piece, row, rule, win
from plays.hands import *  # noqa: F403  the ways to play them
from plays.hands import __dict__ as _hands, playing, song

globals().update({name: act for name, act in _hands.items() if name.startswith("do_")})
del globals()["all"]

APPS = [["davinci resolve", "x"], ["cloud drive", "y"], ["paint", "paint!App"]]


def desk(*windows, **more):
    return piece(list(windows), **more)


def one(rows, *rules, exe="talk.exe", title="Talk", **more):
    """A single window with these controls."""
    return piece([win(5, title, exe, page="p", rect=(0, 0, 1200, 760))], pages=dict(p=dict(rows=rows)), rules=list(rules), **more)


def lines(*names, kind=CELL):
    return [row(name, kind, 10, 100 + 60 * n, 300, 50) for n, name in enumerate(names)]


# ---- test_guard: names that are there more than once
def same_names():
    opens = rule("click *", dict(row=[5, row("A new line", TEXT, 700, 40, 200, 20)]), dict(title=[5, "Another title"]))
    for said, there in (
        ("Asha", ("Asha Rao see you", "Asha Rao Work the slides", "Ravi")),
        ("Ravi", ("Asha Rao see you", "Asha Rao Work the slides", "Ravi")),
        ("Asha", ("Asha (Work)", "Asha (Home)")),
        ("Invoice", ("Invoice 2025.pdf", "Invoice 2026.pdf")),
        ("Asher", ("Asha Rao", "Asha Rao Work")),
        ("Asha", ("Asha 9:05 PM see you", "Asha (Work)")),
        ("Standup", ("Standup 10:30", "Standup 14:00")),
        ("Rao", ("Asha Rao", "Tom Rao")),
        ("Marina", ("Mary Ann Smith",)),
        ("Martin", ("Marie Tan",)),
        ("Daniela", ("Dan Ali",)),
    ):
        yield f"same names: {said} of {', '.join(there)}", one(lines(*there), opens), "click", dict(name=said, wait=0.6)
    links = [row(name, LINK, 10, 100 + 60 * n, 300, 20) for n, name in enumerate(("Wikipedia, the free encyclopedia", "Wikipedia German"))]
    yield "same names: the first of a list of results", one(links, opens), "click", dict(name="Wikipedia", wait=0.6)
    heard = lines("Kaveen Anna", "Kaveen Kumar") + [row(name, TEXT, 20, 105 + 60 * n, 200, 20) for n, name in enumerate(("Kaveen Anna", "Kaveen Kumar"))]
    yield "same names: misheard, and two fit", one(heard, opens), "click", dict(name="Kavin", wait=0.6)
    for name, rows in (
        ("a button and its word", [row("Reply", BUTTON, 600, 100, 80, 30), row("Reply", TEXT, 610, 105, 50, 20)]),
        ("a picture and its name", [row("Mars", LINK, 100, 100, 200, 100), row("Mars", LINK, 120, 120, 60, 20)]),
        ("a word somewhere else", [row("Reply", BUTTON, 600, 100, 80, 30), row("Reply", TEXT, 100, 600, 50, 20)]),
        ("one that is grey", [row("Reply", BUTTON, 600, 100, 80, 30), row("Reply", BUTTON, 600, 300, 80, 30, enabled=False)]),
        ("one with a longer name", [row("Reply", BUTTON, 600, 100, 80, 30), row("Reply to all", BUTTON, 600, 300, 80, 30)]),
    ):
        yield f"one thing with two parts: {name}", one(rows, opens), "click", dict(name=rows[0]["title"], wait=0.6)
    for name in ("Allow", "Install", "Run anyway", "Subscribe", "Sign out", "Don't save", "Send", "Delete", "Accept", "Pay now", "Buy"):
        yield f"no door is opened by its name alone: {name}", one([row(name, BUTTON, 600, 100, 80, 30)], opens), "click", dict(name=name, wait=0.6)
    button = [row("Save", BUTTON, 600, 100, 80, 30)]
    yield "the picture of a silent app", one(button, rule("click Save", dict(silent=[5, 1.0]), dict(add=win(6, "Talk", "talk.exe", cls="Ghost", pid=50, page="p", rect=(0, 0, 1200, 760))), dict(later=[1.4, [dict(gone=6), dict(title=[5, "Saved"])]]))), "click", dict(name="Save")
    yield "an app that takes its time to save", one(button, rule("click Save", dict(silent=[5, 6.0]), dict(later=[6.1, [dict(row=[5, row("Save", TEXT, 10, 5, 100, 20)])]]))), "click", dict(name="Save")
    yield "an app that never answers again", one(button, rule("click Save", dict(silent=[5, 400.0]))), "click", dict(name="Save")


# ---- test_guard: windows in which nothing is done, and the way out of them
NOTE = win(3, "a.txt - Notepad", "notepad.exe", cls="Notepad", page="note", pid=1003)
NOTE2 = win(4, "b.txt - Notepad", "notepad.exe", cls="Notepad", page="note", pid=1004)
OTHER = win(9, "Untitled - Paint", "mspaint.exe", page="empty")
CLOSED = [
    win(20, "Task Manager", "taskmgr.exe", cls="TaskManagerWindow", elevated=True, page="empty"),
    win(21, "PowerShell", "windowsterminal.exe", page="empty"),
    win(22, "Bitwarden", "bitwarden.exe", page="empty"),
    win(23, "Sign in to your account - Microsoft Edge", "msedge.exe", page="empty"),
]
PAGES = dict(empty=dict(rows=[row("Go on", BUTTON, 40, 140)]), note=dict(rows=[row("Text editor", DOC, 10, 60, 900, 600, value="hello", focused=True)]))


def closed():
    for blocked in CLOSED:
        for text in ("Switch to Notepad", "Show the desktop", "Close this window", "scroll down", "Minimize this window", "Maximize this window", "go back", "Open a new tab"):
            yield f"{blocked['title']}: {text}", desk(blocked, NOTE, OTHER, pages=PAGES), "run", dict(text=text)
        yield f"{blocked['title']}: a click by name", desk(blocked, NOTE, pages=PAGES), "click", dict(name="Go on", wait=0.5)
    yield "an administrator's window among others", desk(CLOSED[0], NOTE, OTHER, pages=PAGES), "run", dict(text="Minimize everything")
    for exe, title in (("explorer.exe", "Music"), ("msedge.exe", "Enter payment details"), ("consent.exe", "User Account Control"), ("claude.exe", "Claude"), ("notepad.exe", "a.txt - Notepad")):
        yield f"where names may be clicked: {title}", desk(win(24, title, exe, page="empty"), pages=PAGES), "click", dict(name="Go on", wait=0.5)


# ---- test_guard: closing
MENU = [row("File", BUTTON, 0, 0, 50, 20), row("Close", BUTTON, 850, 0, 40, 20), row("hello", EDIT, 0, 30, 900, 600)]


def asks(*names, says="Do you want to save changes to a.txt?"):
    return [row(says, TEXT, 300, 300, 300, 20), *(row(name, BUTTON, 300 + 100 * n, 350, 80, 30) for n, name in enumerate(names))]


def closing():
    save = asks("Save", "Don't save", "Cancel")
    pages = dict(
        PAGES, menu=dict(rows=MENU), inside=dict(rows=MENU + save), beside=dict(rows=[row("Close", BUTTON, 850, 0, 40, 20), *save]), old=dict(rows=asks("Yes", "No", "Cancel", says="Save changes?")),
        tells=dict(rows=asks("Save", "Don't save", "Cancel", says="The password is zebra")),
    )  # fmt: skip
    note = dict(NOTE, page="menu")
    box = win(8, "Notepad", "notepad.exe", cls="#32770", pid=1003, owner=3, rect=(300, 300, 900, 500), page="beside")
    inside, beside = rule("close 3", dict(page=[3, "inside"])), rule("close 3", dict(add=box))
    own = win(30, "Freefall", "pythonw.exe", cls="Qt", pid=77, rect=(0, 0, 400, 300))
    for text in ("Close this window", "close it", "close the current window", "close this app", "quit this", "close Notepad"):
        yield f"with our own window in front: {text}", desk(own, note, OTHER, pages=pages, own=77), "run", dict(text=text, focus=3)
    paper = win(7, "Freefall ideas.txt - Notepad", "notepad.exe", cls="Notepad", page="menu")
    yield "a document that is called like the app", desk(paper, OTHER, pages=pages, own=77), "run", dict(text="Close this window")
    yield "it asks inside of its window", desk(note, OTHER, pages=pages, rules=[inside]), "run", dict(text="Close Notepad")
    yield "it asks in a second window", desk(note, OTHER, pages=pages, rules=[beside]), "run", dict(text="Close Notepad")
    yield "it asks with yes and no", desk(note, OTHER, pages=pages, rules=[rule("close 3", dict(add=dict(box, title="Editor", page="old")))]), "run", dict(text="Close Notepad")
    yield "a secret stands in the question", desk(note, OTHER, pages=pages, rules=[rule("close 3", dict(page=[3, "tells"]))]), "run", dict(text="Close Notepad")
    question = "Notepad asks: Do you want to save changes to a.txt? Say “Save”, “Don't save” or “leave it open”."
    after = [rule("click Save", dict(gone=8), dict(gone=3)), rule("click Don't save", dict(gone=8), dict(gone=3)), rule("click Cancel", dict(gone=8), dict(page=[3, "menu"]))]
    for said in ("Save", "save it please", "Don't save.", "do not save it", "discard it", "leave it open", "go back", "no, keep it open"):
        text = f"Close Notepad\nYou asked: {question}\nThe user answered: {said}"
        yield f"the answer inside: {said}", desk(dict(note, page="inside"), OTHER, pages=pages, rules=after), "run", dict(text=text)
        yield f"the answer in a second window: {said}", desk(box, note, OTHER, pages=pages, rules=after), "run", dict(text=text)
    text = f"Close Notepad\nYou asked: {question}\nThe user answered: Save"
    yield "the window waits behind its question", desk(box, dict(note, page="inside", stubborn=True), OTHER, pages=pages, rules=after), "run", dict(text=text)
    yield "the question does not come to the front", desk(OTHER, dict(box, stubborn=True), dict(note, stubborn=True), pages=pages, rules=after), "run", dict(text=text)
    yes = "Notepad asks: Save changes? Say “leave it open”, or tell me whether you want that."
    yield "the answer and what comes after it", desk(box, note, OTHER, pages=pages, rules=after), "run", dict(text=f"Close Notepad and open Paint\nYou asked: {question}\nThe user answered: save")
    yield "an answer to buttons called yes and no", desk(dict(box, title="Editor", page="old"), note, pages=pages, rules=[rule("click Yes", dict(gone=8), dict(gone=3))]), "run", dict(text=f"Close Notepad\nYou asked: {_question(yes)}\nThe user answered: yes")
    hangs = dict(note, silent=-1.0)
    for text in ("Close Notepad", "Maximize Notepad", "Switch to Notepad", "scroll down in Notepad"):
        yield f"an app that hangs: {text}", desk(OTHER, hangs, pages=pages), "run", dict(text=text)
    yield "an app that hangs may be put away", desk(hangs, OTHER, pages=pages), "run", dict(text="Minimize this window")


def _question(other):
    """As Python itself asks when the buttons say only yes and no."""
    from ffdrive import window_actions as WA

    return WA._question("Notepad", "Save changes?", ["Yes", "No", "Cancel"]) or other


# ---- test_guard: a key that hangs
SHOP = [("Shop", "https://shop.example.com/", "empty"), ("Gmail", "https://mail.example.org/", "note")]


def keys():
    web = lambda **more: desk(browser(1, *SHOP), pages=PAGES, **more)
    held = lambda *more: [[0.0, [dict(hold=[0x11, True])]], *more]
    yield "a key hangs, and is let go after two seconds", web(later=held()), "run", dict(text="next tab")
    yield "a key that comes up by itself is waited for", web(later=held([0.5, [dict(hold=[0x11, False])]])), "run", dict(text="next tab")
    yield "a key that stays down", web(later=held(), hang=[0x11]), "run", dict(text="next tab")
    yield "a stop while a key is down", web(later=held([0.5, [dict(voice="stop")]])), "run", dict(text="next tab")
    yield "a key hangs while something is written", desk(NOTE, pages=PAGES, later=held(), hang=[0x11]), "put", dict(hwnd=3, text="Hello")
    yield "a key hangs while something is pressed", desk(NOTE, pages=PAGES, later=held()), "step", dict(kind="press", text="ctrl+s")


# ---- test_offline: input that does not arrive
def refused():
    points = [[400, 400], [401, 400]]
    for name, more in (("Windows takes no input", dict(refuses=True)), ("the pointer stays where it is", dict(stuck=True))):
        there = lambda: desk(NOTE, pages=PAGES, cursor=[5, 5], **more)
        yield f"{name}: go there", there(), "move", dict(how="glide", points=points)
        yield f"{name}: drag", there(), "move", dict(how="drag", points=[[100, 100], [400, 400]])
        yield f"{name}: a line", there(), "move", dict(how="trace", points=[[100, 100], [200, 180], [400, 400]])
        yield f"{name}: a click", there(), "aim", dict(exe="notepad.exe", point=[400, 300])
        yield f"{name}: point", there(), "point", dict(kind="point", how="click", x=400, y=300, hwnd=3)
        yield f"{name}: press", there(), "step", dict(kind="press", text="ctrl+s")
        yield f"{name}: write", there(), "step", dict(kind="note", text="Milk")
        yield f"{name}: scroll", there(), "run", dict(text="scroll down")


# ---- test_everyday and test_switching: which window
EDGE1 = browser(1, ("Weather", "https://weather.example/", "empty"))
EDGE2 = browser(2, ("Maps", "https://maps.example/", "empty"))
FILES = [win(5, "Music", "explorer.exe", cls="CabinetWClass", page="empty"), win(6, "Work", "explorer.exe", cls="CabinetWClass", page="empty")]


def which_one():
    small = lambda one: dict(one, minimised=True)
    for name, windows, text in (
        ("the last one that was used", (OTHER, EDGE2, EDGE1), "Open Edge"),
        ("of any browser", (OTHER, EDGE1, EDGE2), "open the browser"),
        ("of Notepad", (OTHER, NOTE2, NOTE), "Open Notepad"),
        ("of the file manager", (OTHER, *FILES), "open file explorer"),
        ("out of the taskbar", (OTHER, small(EDGE1), small(EDGE2)), "Open Edge"),
        ("one that can be seen first", (OTHER, small(EDGE1), EDGE2), "Open Edge"),
        ("the one in front stays", (EDGE2, EDGE1), "Open Edge"),
        ("not the page for signing in", (OTHER, win(7, "Sign in - Microsoft Edge", "msedge.exe", page="empty"), EDGE1), "Open Edge"),
        ("switch to it", (OTHER, EDGE1, EDGE2, NOTE, NOTE2), "switch to edge"),
        ("go back to it", (OTHER, EDGE1, EDGE2, NOTE, NOTE2), "go back to edge"),
        ("switch to Notepad", (OTHER, EDGE1, EDGE2, NOTE, NOTE2), "switch to notepad"),
        ("close is asked", (OTHER, NOTE, NOTE2), "close notepad"),
        ("close the tab is asked", (OTHER, EDGE1, EDGE2), "close the tab"),
        ("two apps of one name", (OTHER, win(7, "Planner", "alpha.exe", page="empty"), win(8, "Planner", "beta.exe", page="empty")), "minimize planner"),
    ):
        yield f"which window: {name}", desk(*windows, pages=PAGES, apps=APPS), "run", dict(text=text)
    # A small video that always stays on top is not what somebody works in, and a dialog belongs to its window
    film = win(31, "Film", "player.exe", rect=(900, 40, 1200, 220), float=True, bare=True, page="empty")
    dialog = win(33, "Save as", "notepad.exe", cls="#32770", pid=1003, owner=3, rect=(200, 200, 700, 500), page="empty")
    yield "a film on top is not what they work in", desk(film, NOTE, EDGE1, pages=PAGES, front=31), "run", dict(text="Minimize this window")
    yield "a dialog belongs to its window", desk(EDGE1, NOTE, dialog, pages=PAGES, front=33), "run", dict(text="Minimize this window")
    menu = win(34, "Menu", "notepad.exe", pid=1003, owner=3, popup=True, rect=(100, 100, 300, 400), page="empty")
    yield "a click into the menu of the window", desk(NOTE, menu, pages=PAGES, front=3), "aim", dict(exe="notepad.exe", point=[200, 300])
    theirs = dict(menu, owner=9, pid=90, exe="mspaint.exe", title="Tools")
    yield "a click into the menu of another one", desk(NOTE, theirs, OTHER, pages=PAGES, front=3), "aim", dict(exe="notepad.exe", point=[200, 300])


SETUP, CHECK_ = "Holiday plans in Spain — Claude", "Garden shed drawing — Claude"
CLAUDES = [
    win(11, "(11) YouTube and 7 more pages - Personal - Microsoft​ Edge", "msedge.exe", page="empty"),
    win(12, SETUP, "claude.exe", page="empty"),
    win(14, "Project Manager", "resolve.exe", cls="Qt652QWindowIcon", product="DaVinci Resolve", page="empty"),
    win(13, CHECK_, "claude.exe", page="empty"),
    win(16, "LocalSend", "localsend_app.exe", product="localsend", page="empty"),
    win(15, "Twinkle Tray Panel", "twinkle tray.exe", product="Twinkle Tray", tool=True, page="empty"),
]


def switching():
    find = ["Claude 1", "Claude 2", "claude 2", "Claude: Garden shed drawing", "Holiday plans in Spain", "holiday plan in spane", "the second Claude window", "1st cloud window", "DaVinci Resolve", "davinci resolve app", "resolve", "LocalSend", "local send", "Edge", "Blender", "window of my dreams", "Claude 7", "Claude", "the other Claude window", "another cloud window"]
    clear = ["Go to 1st cloud window.", "switch to the other Claude window", "Go to this Holiday plans in Spain.", "Okay, go to DaVinci Resolve", "switch to LocalSend", "go to history", "go to the first link", "open the second post", "go to google.com", "Go to Clark", "open Claude and write hello", "open a new window", "go home", "go to youtube", "go back to the app before", "Switch to the previous window.", "go back", "go to the cloud drive app", "close the other Claude window", "go to cloud", "not this Claude, the other Claude window", "I said go to cloud code.", "go to cloud port"]
    away = ["minimize the cloud", "Minimize Claude.", "minimise the second Claude window", "hide LocalSend", "minimize DaVinci Resolve", "minimize the music to 10%", "hide the chat list", "minimize everything", "minimize Blender", "minimize Claude and open Edge", "minimize this", "hide my messages"]
    nearly = ["Go to Charger PT", "open flawed code", "go to chatgpt", "go to the first tab", "open the mail", "what is this", "go to weather", "scroll down on the chat"]
    chatgpt = win(20, "ChatGPT", "chatgpt.exe", product="ChatGPT", page="empty")
    for name, windows, front in (
        ("Edge in front", CLAUDES, 11), ("the first Claude in front", CLAUDES, 12), ("the second Claude in front", CLAUDES, 13), ("only one Claude", [w for w in CLAUDES if w["hwnd"] != 13], 11), ("ChatGPT as well", [*CLAUDES, chatgpt], 11),
        ("one Claude is put away", [dict(w, minimised=w["hwnd"] == 12) for w in CLAUDES], 11), ("both are put away", [dict(w, minimised=w["hwnd"] in (12, 13)) for w in CLAUDES], 11),
    ):  # fmt: skip
        there = desk(*windows, front=front, pages=PAGES, apps=APPS)
        for how, words in (("find", find), ("clear", clear), ("away", away), ("nearly", nearly), ("before", [1, 2, 3]), ("told", [front]), ("name", [w["hwnd"] for w in windows])):
            yield f"{name}: {how}", there, "which", dict(how=how, phrases=words)
    over = win(40, "Task View", "explorer.exe", cls="XamlExplorerHostIslandWindow", rect=(0, 0, 1280, 800))
    yield "to the front although Task View is open", desk(over, NOTE, OTHER, pages=PAGES, front=40, rules=[rule("press escape", dict(gone=40))]), "focus", dict(hwnds=[9])
    search = win(41, "Search", "searchhost.exe", rect=(0, 0, 1280, 800))
    yield "to the front although Start is open", desk(search, NOTE, OTHER, pages=PAGES, front=41, rules=[rule("press escape", dict(gone=41))]), "focus", dict(hwnds=[9])


# ---- test_onpage: playing
YTM = "https://music.youtube.com/"
LIST = row("Evening Walks - YouTube Music", DOC, 0, 80, 1200, 690, value=YTM + "playlist?list=L1")
SONGS = [*song(0, "Silver Lines", "Tara Quill"), *song(1, "Copper Moon", "Omar Vey"), *song(2, "Twenty One Steps", "Ada Finch")]
FIRST, CLIP, ALL = "Play number 1 on this page", "Play the video on this page", "Play this playlist"


def page(rows, *rules, title="Evening Walks", url=YTM + "playlist?list=L1", **more):
    pages = dict(p=dict(rows=rows), **more.pop("pages", {}))
    return piece([dict(browser(21, (title, url, "p")), rect=[0, 0, 1200, 760])], pages=pages, rules=list(rules), **more)


def played():
    starts = lambda title, who="", after=1.0, **more: dict(later=[after, [playing(title, who, **more)]])
    press = lambda *what, times=0: rule("click Play Silver Lines", *what, times=times)
    silver = press(starts("Silver Lines", "Tara Quill"))
    yield "a song is played, and the player confirms it", page([LIST, *SONGS], silver), "play", dict(text=FIRST)
    yield "nothing is claimed that does not play", page([LIST, *SONGS], press(starts("Something Else", "Nobody"))), "play", dict(text=FIRST)
    wall = [row("Start listening with a free account", TEXT, 600, 400, 300, 40), row("Sign up free", BUTTON, 600, 460, 200, 40), row("Log in", BUTTON, 600, 520, 200, 40)]
    yield "the page wants an account first", page([LIST, *SONGS], press(dict(later=[1.0, [dict(row=[21, one]) for one in wall]]))), "play", dict(text=FIRST)
    offer = row("Sign in to save this queue", BUTTON, 600, 400, 300, 40)
    yield "a page that only offers to sign in", page([LIST, *SONGS], press(dict(later=[0.3, [dict(row=[21, offer])]]), starts("Silver Lines", "Tara Quill", 2.4))), "play", dict(text=FIRST)
    ad = [row("Sponsored 1 of 2 ·", TEXT, 471, 656, 98, 15), row("My Ad Center", BUTTON, 599, 649, 14, 29)]
    begins = [dict(later=[1.0, [playing("Fresh Soap", "Soap Works"), *[dict(row=[21, one]) for one in ad]]])]
    over = lambda after: dict(later=[after, [dict(drop=[21, ad[0]["title"]]), dict(drop=[21, ad[1]["title"]]), playing("Silver Lines", "Tara Quill")]])
    for name, more in (("short", [over(6.0)]), ("long", [over(41.0)]), ("without an end", [])):
        yield f"an advertisement that is {name}", page([LIST, *SONGS], press(*begins, *more)), "play", dict(text=FIRST)
        there = [dict(later=[0.9, [dict(value=[21, LIST["title"], YTM + "watch?v=song0&list=PL7"])]])]
        yield f"an advertisement that is {name}, with the song in the address", page([LIST, *SONGS], press(*begins, *there, *more)), "play", dict(text=FIRST)
    skip = row("Skip", BUTTON, 989, 604, 86, 37)
    yield "the skip button of an advertisement", page([LIST, *SONGS], press(*begins, dict(later=[6.0, [dict(row=[21, skip])]])), rule("click Skip", dict(later=[0.4, over(0.0)["later"][1]]), dict(drop=[21, "Skip"]))), "play", dict(text=FIRST)
    yield "an advertisement is not the first song of a list", page([LIST, row("Play Evening Walks", BUTTON, 625, 660, 65, 65), *SONGS], rule("click Play Evening Walks", *begins, over(20.0))), "play", dict(text=ALL)
    yield "a list plays when the music changes", page([LIST, row("Play Evening Walks", BUTTON, 625, 660, 65, 65), *SONGS], rule("click Play Evening Walks", starts("Silver Lines", "Tara Quill")), playing=playing("Old Song", "Nobody")["plays"]), "play", dict(text=ALL)
    yield "what plays already is not started again", page([LIST, *SONGS], silver, playing=playing("Silver Lines", "Tara Quill")["plays"]), "play", dict(text=FIRST)
    yield "a player that waits", page([LIST, *SONGS], press(starts("Silver Lines", "Tara Quill", state="Paused"))), "play", dict(text=FIRST)
    banner = row("We use cookies to improve your experience", TEXT, 0, 150, 1200, 610, top=True)
    yield "a banner over the song", page([LIST, *SONGS, banner], silver), "play", dict(text=FIRST)
    yield "a banner that a turn of the wheel takes away", page([LIST, *SONGS, banner], silver, rule("scroll", dict(drop=[21, banner["title"]]))), "play", dict(text=FIRST)
    cookies = [row("This site stores data on your device", TEXT, 0, 90, 1200, 660, top=True), row("I accept", BUTTON, 900, 453, 220, 49, top=True), row("Reject all", BUTTON, 900, 505, 220, 49, top=True), row("Manage preferences, Opens the preference center dialog", BUTTON, 900, 557, 220, 49, top=True)]
    gone = rule("click Reject all", dict(later=[0.3, [dict(drop=[21, one["title"]]) for one in cookies]]))
    yield "a question about cookies is refused", page([LIST, *SONGS, *cookies], gone, silver), "play", dict(text=FIRST)
    yield "a question about cookies stays", page([LIST, *SONGS, *cookies], silver), "play", dict(text=FIRST)
    yield "a question about cookies, and nothing else is told", page([LIST, *cookies], rule("click Reject all", dict(later=[0.3, [*[dict(drop=[21, one["title"]]) for one in cookies], *[dict(row=[21, one]) for one in SONGS]]])), silver), "play", dict(text=FIRST)
    aside = [row("Accept all", BUTTON, 900, 700, 120, 40), row("Necessary cookies only", BUTTON, 1030, 700, 160, 40)]
    yield "a question that is not in the way stays", page([LIST, *SONGS, *aside], silver), "play", dict(text=FIRST)
    yield "a page that is still loading", page([LIST], silver, later=[[2.5, [dict(row=[21, one]) for one in SONGS]]]), "play", dict(text="Play number 2 on this page")
    news = [row("Home", LINK, 200, 120, 60, 30, value="https://news.example/news"), row("Playground closed after storm", LINK, 200, 300, 400, 60, value="https://news.example/news/articles/c0123456")]
    yield "a page without anything to play", page(news, title="News", url="https://news.example/"), "play", dict(text=FIRST)
    film = [row("Morning Fog - YouTube", DOC, 0, 90, 1200, 660, value="https://www.youtube.com/watch?v=w9"), row("Play", BUTTON, 598, 425, 69, 49), row("Play (k)", BUTTON, 180, 662, 40, 41), row("Next (SHIFT+n)", BUTTON, 280, 662, 52, 41)]
    where = dict(title="Morning Fog - YouTube", url="https://www.youtube.com/watch?v=w9")
    yield "the video of the page itself", page(film, rule("click Play", starts("Morning Fog", "Quiet Room")), **where), "play", dict(text=CLIP)
    yield "the video of the page itself does not begin", page(film, rule("click Play"), **where), "play", dict(text=CLIP)
    story = [*news, row("Play video", BUTTON, 700, 300, 60, 60)]
    yield "the video in a story", page(story, rule("click Play video", starts("Storm", "News")), title="News", url="https://news.example/today"), "play", dict(text=CLIP)
    yield "a stop while it waits for the music", page([LIST, *SONGS], press(), later=[[1.0, [dict(voice="stop")]]]), "play", dict(text=FIRST)


def all():
    yield from same_names()
    yield from closed()
    yield from closing()
    yield from keys()
    yield from refused()
    yield from which_one()
    yield from switching()
    yield from played()
