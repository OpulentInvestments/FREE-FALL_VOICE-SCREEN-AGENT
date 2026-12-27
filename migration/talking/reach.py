"""Numbers on everything that can be pressed, the grid, dragging, scrolling on, held keys, and things that are clicked by their names. After
test_reach.py. `desk`: the windows with what is in them, from top to bottom."""

from . import NOW, over, talk, tell

BUTTON, CHECK, COMBO, EDIT, LINK, IMAGE, ROW, LIST, SLIDER, TAB, TEXT, CUSTOM, TREE, DOC, HEADER = 50000, 50002, 50003, 50004, 50005, 50006, 50007, 50008, 50015, 50019, 50020, 50025, 50024, 50030, 50035


def c(title, x, y, w=80, h=24, kind=BUTTON, **more):
    return dict(title=title, kind=kind, rect=[x, y, w, h], enabled=True, selected=False) | more


def win(hwnd=42, title="Test", exe="notepad.exe", rect=(0, 0, 1000, 700), rows=(), cls="Notes", **more):
    return dict(hwnd=hwnd, title=title, exe=exe, cls=cls, pid=more.pop("pid", hwnd * 10), rect=list(rect), rows=list(rows), **more)


PLAIN = [
    c("Save", 100, 100), c("Cancel", 200, 100), c("Delete account", 300, 100), c("Name", 100, 160, 300, 30, EDIT), c("", 100, 200, 300, 30, EDIT, enabled=False), c("Only text", 100, 240, 200, 20, TEXT),
    c("Remember me", 100, 280, 160, 24, CHECK), c("Help", 500, 100, 60, 20, LINK), c("Volume", 500, 160, 200, 20, SLIDER), c("Off", 500, 200, 80, 24, enabled=False), c("Tiny", 600, 600, 3, 3), c("Half outside", 960, 300, 90, 30), c("Pay now", 300, 280, 100, 30),
]  # fmt: skip
FILES = [c(name, 200, 100 + 30 * n, 700, 28, ROW) for n, name in enumerate(("Report.docx", "Voice test.wav", "Voice memo.wav", "Documents", "Holiday.jpg"))] + [c("Recycle Bin", 20, 500, 150, 28, TREE), c("Name", 200, 70, 200, 24, HEADER)]
PAGE = [
    c("Page", 0, 90, 1000, 610, DOC), c("Inbox", 20, 120, 100, 24, LINK), c("Inbox", 20, 120, 100, 24, TEXT), c("", 24, 124, 16, 16, IMAGE), c("Reply", 300, 200), c("Reply", 300, 300), c("Reply", 300, 400), c("", 500, 200, 10, 10, ROW), c("Send", 600, 640),
    c("Big card", 600, 120, 300, 200, CUSTOM), c("Small thing", 620, 340, 60, 30, CUSTOM), c("", 700, 340, 32, 32, IMAGE), c("", 760, 340, 5, 5, IMAGE), c("Asha: can you pay the bill for the lunch of yesterday please", 20, 500, 260, 40, LINK),
]  # fmt: skip
MANY = [c(f"Cell {n}", 10 + (n % 20) * 48, 40 + (n // 20) * 30, 40, 20) for n in range(170)]
TWICE = [
    c("Song", 100, 100, 400, 40, ROW), c("Song", 110, 105, 200, 24, LINK), c("", 104, 104, 32, 32, IMAGE), c("Search", 100, 200, 300, 30, COMBO), c("", 104, 204, 280, 22, EDIT), c("Play", 460, 105, 30, 30), c("", 100, 300, 300, 100, CUSTOM), c("", 100, 300, 300, 100, ROW),
    c("Inside", 120, 320, 80, 30),
]  # fmt: skip


def one(rows=PLAIN, **more):
    return dict(windows=[win(rows=rows, **more)])


FOLDER = one(FILES, exe="explorer.exe", title="Music")
EDGE = one(PAGE, exe="msedge.exe", cls="Chrome_WidgetWin_1", title="Mail")
EMPTY = one([], exe="game.exe")


def say(*all_):
    return [step for said in all_ for step in (("say", said), NOW)]


def t(title, desk, *steps, **more):
    talk(title, *steps, desk=desk, **{"voice": True, **more})


DONE = (*over("done", "Clicked."), NOW)


def talks():
    # ---- numbers
    for name, desk in (("a window", one()), ("files", FOLDER), ("a page", EDGE), ("many", one(MANY)), ("things twice", one(TWICE)), ("nothing", EMPTY)):
        t(f"numbers on {name}", desk, *say("Show numbers", "More numbers", "more", "the other numbers", "Hide the numbers"))
    for said in ("show numbers", "Show all numbers", "display the numbers here", "show me the numbers on the screen", "shownumbers", "show numbers on the taskbar", "numbers", "Show me the numbers of last month"):
        t(f"asked for: {said}", one(), *say(said, "two"))
    for said in ("three", "3", "number three", "click three", "click number three", "tap on 3", "double click three", "Double-click 3", "right click three", "right-click number three", "move to three", "move the mouse to three", "choose three", "click three there", "the third one", "the second", "play the first one", "the last", "I meant the second one", "i want number four", "take the tenth", "ninety nine", "zero", "twenty", "three four", "tree", "to", "for", "open number two", "seven of nine", "the number is three", "one and two", "click", "right click", "double click", "it is three o'clock", "Save"):
        t(f"a number: {said}", one(), *say("Show numbers", said), *over("done", "Clicked."), NOW)
    t("right click waits for its number", one(), *say("Show numbers", "right click", "four"), *DONE, *say("Show numbers", "four"), *DONE)
    t("a number that is not there", one(), *say("Show numbers", "ninety", "two"), *DONE)
    for said in ("no", "none", "none of them", "hide them", "close the numbers", "hide the grid", "turn off all these numbers", "stop", "cancel", "never mind"):
        t(f"away: {said}", one(), *say("Show numbers", said, "two"))
    t("hiding what is not there", one(), *say("Hide the numbers", "close the grid", "turn off the numbers"))
    t("nothing is taken while there are none", one(), *say("two"))
    t("they go with their window", one(), *say("Show numbers"), ("rect", 42, [30, 30, 1030, 730]), ("wait", 0.5), *say("two"), ("wait", 11.0), *say("two"))
    t("they go with another window", dict(windows=[win(rows=PLAIN), win(77, "Other", "other.exe", (200, 200, 900, 650), [c("Other", 300, 300)])]), *say("Show numbers"), ("front", 77), ("wait", 0.5), *say("two"))
    t("they go when something else is done", one(), *say("Show numbers", "Open the calculator and add two and two"), ("wait", 0.5), *DONE)
    for number in ("three", "thirteen", "eleven", "seven", "nine"):
        for answer in ("yes", "no", "okay", "pay", "delete it"):
            t(f"asked first: {number} {answer}", one(), *say("Show numbers", number, answer), *DONE)
    t("a chat that mentions money is just opened", EDGE, *say("Show numbers", "the last"), *DONE, *say("Show numbers", "the second"), *DONE)
    t("a click that fails", one(), *say("Show numbers", "one"), *over("failed", "It moved. Say “show numbers” again."), NOW)
    t("a click that fails without a word", one(), *say("Show numbers", "one"), *over("failed", ""), NOW)
    t("a click that says something", one(), *say("Show numbers", "one"), *over("done", "Clicked. It asks: “Discard?”", say=True), NOW)
    menu = win(50, "", "notepad.exe", (300, 120, 500, 400), [c("Copy", 310, 130, 180, 26, 50011), c("Paste", 310, 160, 180, 26, 50011)], cls="#32768", pid=420, owner=42, popup=True)
    t("a menu that is open comes too", dict(windows=[menu, win(rows=PLAIN)], front=42), *say("Show numbers"), ("gone", 50), ("wait", 0.5), *say("one"))
    t("the menu itself", dict(windows=[menu, win(rows=PLAIN)], front=42), *say("Show numbers", "three"), *DONE)
    t("a window that is covered", dict(windows=[win(rows=PLAIN), win(77, "Over", "over.exe", (90, 90, 290, 140), [])], front=42), *say("Show numbers"))
    t("the window of an administrator", dict(windows=[win(rows=PLAIN, elevated=True)]), *say("Show numbers", "Show grid", "five", "click"))
    t("view mode", one(), *say("Show numbers", "Show grid", "Hold shift", "Start scrolling"), set=dict(mode="view"))
    t("again", one(), *say("Show numbers", "one"), *DONE, *say("Again."), *DONE, *say("Show grid", "five", "click"), *DONE, *say("once more"), *DONE)
    t("a paused task stays paused", one(), *say("Fill the office list for me"), tell("progress", now="", story=["it looked"]), *say("wait"), *over("stopped", "Stopped."), NOW, *say("Show numbers", "one"), *DONE, *say("Continue"), NOW)
    t("while a task works", one(), *say("Fill the office list for me", "Show numbers", "Show grid", "Start scrolling"))
    t("without a voice", one(), ("type", "Show numbers"), NOW, ("type", "2"), NOW, *DONE, voice=False)

    # ---- by name
    for said in ("right click Report", "double click voice test", "right click voice", "Double-tap on Holiday", "click Report", "tap Documents", "drag Report to Documents", "drag Report onto the recycle bin", "drag and drop voice test into documents", "drag voice to Documents", "drag nothing to Documents", "drag this window to the left", "right click something else", "click voice", "right click the button Save", "move Report to Documents"):
        t(f"files: {said}", FOLDER, *say(said, "yes"), *DONE)
    for said in ("click Save", "right click Save", "double click Name", "click Reply", "right click Reply", "click the third Reply", "click Inbox", "double click the link Inbox", "click Pay now", "right click Pay now", "click"):
        t(f"a page: {said}", EDGE if "Reply" in said or "Inbox" in said else one(), *say(said, "two"), *DONE)
    t("rows that somebody else has found", one(), *say("Click Reply for me"), tell("progress", now="", story=["it looked"]), *over("many", "I see “Reply” 3 times. Which one do you mean?", rows=[c("Reply", 300, y) for y in (200, 300, 400)]), NOW, *say("two"), *DONE, *say("continue"))
    t("songs are played and checked", EDGE, *say("Play Silver Lines"), tell("progress", now="", story=["it looked"]), *over("many", "Which one?", rows=[c(f"Silver Lines {n}", 300, 100 * n, request=f"play result {n}") for n in (1, 2, 3)]), NOW, *say("the second one"), NOW, *DONE)

    # ---- the grid
    for said in ("show grid", "Show the grid", "mouse grid", "open grid", "grid five", "grid 5 3", "grid five three", "show me the grid on the screen", "mousegrid", "grid on screen two", "grid on the other screen", "grid next monitor", "grid on monitor 1 five", "first screen grid", "grid last screen", "grid of the city", "grid 0", "a grid with numbers of last year"):
        t(f"the grid: {said}", one(), *say(said, "five", "click"), *DONE)
    t("deeper and back", one(), *say("Show grid", "five", "three", "undo that", "back", "back", "back", "five nine", "1", "2 3", "undo"))
    t("too small to see", one(), *say("Show grid", "five five five five five five five five", "click"), *DONE)
    t("no such field", one(), *say("Show grid", "zero", "five zero", "ten", "twelve", "twenty three"))
    for said in ("click", "double click", "right click", "move the mouse", "click there", "tap", "mark", "click five", "double click nine", "right click 2 2", "mark three", "choose", "select five"):
        t(f"in the grid: {said}", one(), *say("Show grid", "one", said), *DONE)
    for field in ("one four", "two four", "one five", "one eight", "six", "seven"):
        for answer in ("yes", "no"):
            t(f"what lies there: {field} {answer}", one([c("Pay now", 0, 0, 1000, 700)] if field == "six" else PLAIN), *say("Show grid", field, "click", answer), *DONE)
    for how in ("click", "right click", "move"):
        t(f"a window that lists nothing: {how}", EMPTY, *say("Show grid", "one", how, "yes"), *DONE)
    t("no, not there", EMPTY, *say("Show grid", "one", "click", "no"))
    t("nothing at that place", one(rect=(0, 0, 400, 300)), *say("Show grid", "nine", "click", "drag"))
    t("away again", one(), *say("Show grid", "five", "hide the grid", "five", "Show grid", "stop", "five"))

    # ---- dragging
    for said in ("drag one to two", "drag 1 to 2", "drag number one onto number four", "drag one to ninety", "drag it to 2", "drag", "drag here", "drop it here", "drag one to Documents"):
        t(f"with numbers: {said}", FOLDER, *say("Show numbers", said), *DONE)
    t("a mark and a number", FOLDER, *say("Show numbers", "mark one", "drag to three"), *DONE, *say("Again"), *DONE)
    t("a mark and the grid", one(), *say("Show grid", "one", "mark", "nine", "drag"), *DONE)
    t("a mark and a field at once", one(), *say("Show grid", "mark one", "drag to nine five"), *DONE)
    t("a mark without a grid", one(), *say("Show grid", "mark one", "hide the grid", "drag here", "Show grid", "mark five", "stop", "drag here"))
    t("from a number to the grid", FOLDER, *say("Show numbers", "mark two", "Show grid", "nine", "drag"), *DONE)
    t("the grid where nothing is listed", EMPTY, *say("Show grid", "mark one", "nine", "drop it there"), *DONE)
    t("over the bin", FOLDER, *say("Show numbers", "mark one", "Show grid", "seven", "drag", "yes"), *DONE)
    t("not over the bin", FOLDER, *say("drag Report to the Recycle Bin", "no"))

    # ---- scrolling on
    for said in ("start scrolling", "keep scrolling down", "Start scrolling up", "go on scrolling", "keep on scrolling the page upwards"):
        t(f"it scrolls: {said}", one(), *say(said, "faster", "slower", "wait", "go on", "the other way", "up", "scroll down again"), *over("done", "That is the end of the page.", say=True), NOW)
    for said in ("stop", "stop scrolling", "thats far enough", "Open Paint", "two", "It was a nice day yesterday", "Show numbers", "Show grid", "click Save", "Start scrolling up", "again"):
        t(f"while it scrolls: {said}", one(), *say("Start scrolling", said), *over("done", "Stopped."), ("wait", 0.5), *DONE)
    t("scrolling where the grid is", one(), *say("Show grid", "seven", "start scrolling"), *over("done", "Stopped."), NOW)
    t("scrolling without a window", dict(windows=[]), *say("start scrolling", "Show numbers", "Show grid", "five", "click"))

    # ---- held keys
    for said in ("Hold shift", "hold down the control key", "keep shift and control pressed", "press and hold alt", "hold the windows key", "hold option", "hold on", "hold it", "hold the line"):
        t(f"held: {said}", one(), *say(said, "press a", "Show numbers", "one"), *DONE, *DONE, *say("release everything"))
    for said in ("release shift", "let go of control", "release everything", "release it", "let go", "release all keys", "release them", "release the prisoners"):
        t(f"released: {said}", one(), *say("hold shift and control", said, "press a"), *DONE)
    t("nothing to release", one(), *say("release shift", "release everything", "let go of it"))
    t("for good", one(), *say("hold shift", "press delete", "no", "press delete", "yes"), *DONE)
    t("deleted for good is named", one(), *say("hold shift", "press delete", "delete"), *DONE)
    t("time ends it", one(), *say("hold control"), ("wait", 59.0), *say("press c"), *DONE, ("wait", 59.0), ("wait", 2.0), *say("press c"), *DONE)
    t("a stop ends it", one(), *say("hold control", "stop", "press c"), *DONE)
    t("forbidden keys stay forbidden", one(), *say("hold control and alt", "press delete", "hold windows", "press l", "press r"), *DONE)
    t("no drag with a held key", FOLDER, *say("hold control", "drag Report to Documents", "release everything", "drag Report to Documents"), *DONE)
    t("a held key goes with a plain click", one(), *say("hold control", "click Save"), *DONE, *say("click Cancel"), *DONE)
