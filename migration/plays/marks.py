"""What the AI draws around the things in its list: test_drawing.py by meaning, for the whole agent. And windows that answer only the second time, or do not tell what lies at
a place, from test_agent.py and test_checks.py."""

from plays import BUTTON, DOC, EDIT, IMAGE, LINK, ROW, TEXT, browser, piece, row, rule, win
from plays.desk import do_work  # noqa: F401

SETTINGS = [row("Personalization", ROW, 40, 100, 200, 40), row("Background", BUTTON, 330, 400, 640, 60), row("Colors", BUTTON, 330, 470, 640, 60), row("Back", BUTTON, 10, 10, 40, 40)]
WORDS = "Click here"


def all():
    def draw(title, *answers, task="mark it", rows=SETTINGS, **more):
        there = win(11, "Settings", "systemsettings.exe", rect=(0, 0, 1000, 800), page="home", **more)
        return title, piece([there], pages=dict(home=dict(rows=rows)), screen=[0, 0, 1280, 900]), "work", dict(task=task, answers=list(answers))

    yield draw("a frame and its words with the same name", "draw box1 box: #2\nwrite box1 at #2: Click here\ndone: Marked the Background row.")
    yield draw("a frame and its words, and there is a picture", "look", "draw box1 box: #2\nwrite box1 at #2: Click here\ndone: Marked the Background row.")
    yield draw("an arrow and its words", "look", "draw mark arrow: #4\nwrite mark at #4: back\ndone: Marked.")
    for n in (1, 2, 3, 4):
        for kind in ("circle", "box", "arrow", "line", "underline"):
            yield draw(f"{kind} around number {n}", "look", f"draw ring {kind}: #{n}\ndone: ok")
        yield draw(f"words at number {n}", "look", f"write tip at #{n}: Click here\nwrite tip2 at #{n}: This is where you change the picture behind all of your windows\ndone: ok")
    yield draw("the words can be changed later", "look", "draw box1 box: #2\nwrite box1 at #2: here", "write box1: there\ndone: ok")
    yield draw("places without a picture", "draw box1 box: 300,300 to 900,400\ndone: Marked.", "stuck: x", task="highlight it")
    yield draw("places with a picture", "look", "draw box1 box: 300,300 to 900,400\ndraw a circle: 500,500 to 560,560\ndraw b arrow: 100,100 to 330,400\ndraw c line: 10,10 to 50,90 to 200,40\ndone: Marked.", task="highlight it")
    yield draw("a number that is not there", "look", "draw box1 box: #44\ndone: Marked.", "stuck: x")
    yield draw("colours and widths", "look", "draw box1 red box: #2\ndraw ring thick blue circle: #3\nwrite tip at #4 in green, size 40: back\ndone: ok")
    yield draw("all of it is erased", "look", "draw box1 box: #2\nwrite box1 at #2: here", "erase box1", "draw m box: #3", "erase all\ndone: ok")

    def click(title, rows, *answers, **more):
        there = browser(11, ("Planner", "https://planner.example/", "home"), rect=(0, 0, 1000, 800), **more)
        pages = dict(home=dict(rows=rows), sent=dict(rows=[row("The message was sent", TEXT, 100, 100, 300)]))
        return title, piece([there], pages=pages, rules=[rule("click *", dict(page=[11, "sent"]))]), "work", dict(task="Send it", answers=list(answers))

    send = row("Send message", BUTTON, 100, 100, 120, 30)
    go = ("click Send message", "done: The message was sent.")
    for name, over in dict(
        words=row("Send", TEXT, 110, 105, 40, 20, top=True), sign=row("", IMAGE, 104, 104, 20, 20, top=True), larger=row("Send message now", LINK, 60, 90, 900, 300, top=True),
        advert=row("Advert", TEXT, 0, 90, 900, 60, top=True), nothing=row("", DOC, 0, 88, 1000, 700, top=True), other=row("Subscribe", BUTTON, 90, 90, 300, 60, top=True),
    ).items():  # fmt: skip
        yield click(f"over the button lies: {name}", [send, over], *go)
        for vague in ("none", "error"):
            yield click(f"over the button lies: {name}, and nobody can tell ({vague})", [send, over], *go, vague=vague)
    for many in (1, 2, 3, 5):
        yield click(f"the window cannot be read {many} times", [send], *go, stumbles=many)
        yield draw(f"a window of Windows cannot be read {many} times", "look", "draw box1 box: #2\ndone: ok", stumbles=many)
    # Where something is filled in or signed in to, a password field is looked for
    for name, rows in dict(field=[row("Email", EDIT, 100, 100, 200, 30, value="a@example.org")], button=[row("Sign in", BUTTON, 100, 100)], neither=[row("Next", BUTTON, 100, 100)]).items():
        hidden = row("Password", EDIT, 100, 200, 200, 30, value="", sealed=True)
        yield click(f"a password field, and beside it: {name}", [*rows, hidden], "look", "wait", "done: ok")
