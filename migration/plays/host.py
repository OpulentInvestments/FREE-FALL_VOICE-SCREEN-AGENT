"""The way of a task through its process: plain commands that Windows carries out alone, single steps, and the AI that sees the screen."""

import os
import sys
from types import SimpleNamespace

from plays import BUTTON, DOC, EDIT, LINK, ROW, TEXT, browser, piece, row, rule, win
from plays.desk import Desk
from plays.eyes import APPS, MANY, PLANNER, PLANS, STARTS, edge, whatsapp


def do_host(p, now, text="", sees=False, step=None, memo=None, focus=0, answers=(), before=(), ways=(), **more):
    from ffdrive import eyes, host

    desk = Desk(p, now, list(answers), **more)
    stop = SimpleNamespace(is_set=now.stop, set=lambda: setattr(now, "stopped", True))
    vars(desk).update(
        stop=stop, provider=None, reason=None, actions=0, listed=0, planned=dict(model=0, rules=0), on_stop=[], replies={},
        flight=p.flight(now), wait_step=lambda timeout=5: dict(cmd="step", **step),
    )  # fmt: skip
    out = {}

    def emit(ev, **told):
        if ev == "result":
            told.pop("total_ms")
            return out.update(told)
        if ev == "trace" and told["stage"] == "start":
            return
        if ev == "start":
            told = dict(mode="drive", model="")
        elif ev == "route":
            told = dict(kind=told["kind"])
        elif ev == "failure":
            told = {}
        now.emit(ev, **told)

    host.Control, host.emit = lambda: desk, emit
    host.arm_hooks, host.own_line, os.getppid = lambda ctl: None, lambda: None, lambda: now.own
    for what, *args in before:
        if what == "prepare":
            eyes.prepare(now.own, *args)
        elif what == "begin":
            eyes.begin(now.own, *args[:2], lambda: len(args) > 2)
        elif what == "wait":
            p.sleep(*args)
    import json

    args = ["--text", text, "--ui-pid", str(now.own), "--cloud-provider", "openai", "--cloud-model", "m-1", "--cloud-apps", "x.exe"]
    if focus:
        args += ["--focus-hwnd", str(focus)]
    args += ["--step"] if step else ["--inside", "--see", "--memo", json.dumps(memo or {})] if sees else ["--eyes"]
    args += [f"--{way}" for way in ways]
    sys.argv = ["host", *args]
    host.main()
    return out


SAVES = dict(home=dict(rows=[row("Save", BUTTON, 40, 140), row("Cancel", BUTTON, 180, 140), row("Title", EDIT, 40, 200, 300, 34, value="", focused=True)]), done=dict(rows=[row("It is saved", TEXT, 40, 140)]))
TWICE = dict(home=dict(rows=[row("Reply", LINK, 40, 140), row("Reply", LINK, 40, 240), row("Hello", TEXT, 40, 300)]))


def all():
    def page(pages, rules=(), windows=None, **more):
        return piece(windows or [edge()], pages=dict(MANY, **pages), rules=list(rules), apps=APPS, **more)

    saves = page(SAVES, [rule("click Save", dict(page=[11, "done"]))])

    # ---- plain commands
    yield "scroll", page(dict(home=dict(rows=SAVES["home"]["rows"], far=0.0))), "host", dict(text="scroll down")
    yield "a new tab", page({}), "host", dict(text="open new tab")
    yield "make it bigger", page({}), "host", dict(text="Make it bigger")
    yield "minimize this", page({}, windows=[edge(), whatsapp()]), "host", dict(text="minimize this")
    yield "close it", page({}, windows=[whatsapp(), edge()]), "host", dict(text="close it")
    yield "close it, and it asks", page(dict(ask=dict(rows=[row("Save changes?", TEXT, 220, 240), row("Save", BUTTON, 220, 300), row("Don't save", BUTTON, 360, 300)])), [rule("close 31", dict(add=win(32, "Notes", "whatsapp.root.exe", pid=310, rect=(200, 200, 600, 400), page="ask", owner=31)))], windows=[whatsapp(), edge()]), "host", dict(text="close it")
    yield "leave everything", page({}), "host", dict(text="close it\nYou asked: Shall I close the window?\nThe user answered: no")
    yield "an app", page({}, STARTS), "host", dict(text="open notepad")
    yield "an app that does not come", page({}), "host", dict(text="open notepad")
    yield "an app, and Windows asks for something", page({}, STARTS, later=[[0.0, [dict(shut=True)]]]), "host", dict(text="open notepad", before=[["wait", 0.1]])
    yield "a name on the screen", saves, "host", dict(text="click Save")
    yield "a name on the screen, from the window of before", dict(saves, windows=[win(93, "Settings", "xenode.exe", pid=990), edge()], front=93, own=990), "host", dict(text="click Save", focus=11)
    yield "a name that is there twice", page(TWICE), "host", dict(text="click Reply")
    yield "a name that is not there", saves, "host", dict(text="click Archive", answers=["click Cancel", "done: ok"])
    yield "a name that weighs", page(dict(home=dict(rows=[row("Delete", BUTTON, 40, 140), row("Hello", TEXT, 40, 200)]))), "host", dict(text="click Delete", answers=["click Delete", "done: ok"], yes=[True])
    yield "a chat with an ai is left alone", page(SAVES, windows=[win(71, "Port the app - Claude", "claude.exe", product="Claude", page="home")]), "host", dict(text="click Save", answers=["done: ok"])
    yield "a chat with an ai that is named", page(dict(home=dict(rows=[row("Claude settings", BUTTON, 40, 140), row("Hello", TEXT, 40, 200)])), windows=[win(71, "Port the app - Claude", "claude.exe", product="Claude", page="home")]), "host", dict(text="click Claude settings", answers=["done: ok"])
    video = dict(film=dict(rows=[row("A long way home - YouTube", DOC, 0, 100, 1000, 600, value="https://www.youtube.com/watch?v=home1"), row("Play (k)", BUTTON, 100, 500, 60, 40)]))
    starts = rule("click *", dict(later=[0.8, [dict(plays=[dict(source="Edge", state="Playing", title="A long way home", artist="")])]]))
    film = [browser(21, ("A long way home - YouTube", "https://www.youtube.com/watch?v=home1", "film"))]
    yield "the film on the page", page(video, [starts], windows=film), "host", dict(text="Play the video on this page")
    yield "no film on the page", page(SAVES), "host", dict(text="Play the video on this page", answers=["stuck: There is no video."])
    yield "the film, and Windows asks for something", page(video, [starts], windows=film, later=[[0.0, [dict(shut=True)]]]), "host", dict(text="Play the video on this page", before=[["wait", 0.1]])
    yield "a greeting", page({}), "host", dict(text="hello")
    yield "a stray word", page({}), "host", dict(text="banana")
    yield "what a stray word meant", saves, "host", dict(text='banana\nYou asked: I heard "banana". What would you like me to do?\nThe user answered: click Save')
    yield "more than a plain command", saves, "host", dict(text="Fill in the title please", answers=["type Title: Lunch", "done: ok"])
    for at in (0.02, 0.2, 0.32, 0.4, 0.5):
        yield f"stop a click after {at}", dict(saves, later=[[at, [dict(voice="stop")]]]), "host", dict(text="click Save")
        yield f"stop an app after {at}", page({}, STARTS, later=[[at, [dict(voice="stop")]]]), "host", dict(text="open notepad")
        yield f"stop scrolling after {at}", page(dict(home=dict(rows=SAVES["home"]["rows"], far=0.0)), later=[[at, [dict(voice="stop")]]]), "host", dict(text="scroll down")

    # ---- the AI that sees the screen
    plan = piece([edge()], pages=PLANNER, rules=PLANS)
    yield "a task", plan, "host", dict(text="Create an event", sees=True, answers=["click New event", "done: The form is open."])
    yield "a task that goes on", plan, "host", dict(text="Create an event", sees=True, memo=dict(story=["open planner.example: it is in front"], context="Time: Friday"), answers=["click New event", "done: ok"])
    yield "a task that asks", plan, "host", dict(text="Create an event", sees=True, answers=["ask: For which day?"])
    yield "a task that fails", plan, "host", dict(text="Create an event", sees=True, answers=["stuck: I cannot do that.", "stuck: no"])
    yield "a task without an answer of the ai", plan, "host", dict(text="Create an event", sees=True, answers=["error: the model did not answer"] * 3)
    yield "a task that is stopped", dict(plan, later=[[1.0, [dict(voice="stop")]]]), "host", dict(text="Create an event", sees=True, answers=["click New event", "done: ok"])
    yield "a task that is stopped later", dict(plan, later=[[2.5, [dict(voice="stop")]]]), "host", dict(text="Create an event", sees=True, answers=["click New event", "done: ok"])
    yield "a task that asks before everything", dict(plan, pages=dict(home=dict(rows=[row("Delete", BUTTON, 40, 140), row("Old plan", TEXT, 40, 200)]))), "host", dict(text="Delete the old plan", sees=True, ways=["ask-first"], answers=["click Delete", "done: ok"], yes=[True])
    yield "a task with a picture each time", plan, "host", dict(text="Create an event", sees=True, ways=["picture-always"], answers=["click New event", "done: ok"])
    yield "words while a task runs", dict(plan, later=[[1.2, [dict(voice="said on Friday")]]]), "host", dict(text="Create an event", sees=True, answers=["click New event", "click New event", "done: ok"])
    yield "opened while they were still speaking", page({}, STARTS), "host", dict(text="Open Notepad", sees=True, before=[["begin", "notepad", "Open Notepad"]], answers=["done: ok"])
    yield "opened while they were still speaking, and more", page({}, STARTS), "host", dict(text="Open Notepad and write hi", sees=True, before=[["begin", "notepad", "Open Notepad"]], answers=["type: hi", "done: ok"])
    yield "nothing is open", piece([], front=0), "host", dict(text="Create an event", sees=True, answers=["done: ok"])

    # ---- single steps
    yield "press a key", saves, "host", dict(step=dict(kind="press", arg="ctrl+s"))
    yield "press a key that nobody knows", saves, "host", dict(step=dict(kind="press", arg="hyper+q"))
    yield "press a key, with nothing in front", piece([], front=0), "host", dict(step=dict(kind="press", arg="ctrl+s"))
    yield "press a key after a small window", dict(saves, windows=[dict(win(81, "Film", "film.exe", rect=(700, 400, 1000, 600), float=True)), edge()], front=81), "host", dict(step=dict(kind="press", arg="ctrl+s"))
    at = lambda x, y, **more: dict(x=x, y=y, hwnd=11, **more)  # noqa: E731
    yield "click a place", saves, "host", dict(step=dict(kind="point", arg="", how="click", **at(100, 155)))
    yield "click a place with a key", saves, "host", dict(step=dict(kind="point", arg="", how="click", hold=["ctrl"], **at(100, 155)))
    yield "right click a place", saves, "host", dict(step=dict(kind="point", arg="", how="right", **at(100, 155)))
    yield "click a place outside", saves, "host", dict(step=dict(kind="point", arg="", how="click", **at(1100, 755)))
    files = page(dict(home=dict(rows=[row("Report", ROW, 40, 140, 300, 40), row("Archive", ROW, 40, 300, 300, 40)])))
    yield "drag from here to there", files, "host", dict(step=dict(kind="drag", arg="", start=at(100, 160), end=at(100, 320)))
    yield "drag, and stop", dict(files, later=[[0.5, [dict(voice="stop")]]]), "host", dict(step=dict(kind="drag", arg="", start=at(100, 160), end=at(100, 320)))
    yield "scroll on and on", page(dict(home=dict(rows=SAVES["home"]["rows"], far=0.0))), "host", dict(step=dict(kind="roll", arg="", way="down", **at(500, 400)))
    yield "a step, and Windows asks for something", dict(saves, later=[[0.0, [dict(shut=True)]]]), "host", dict(step=dict(kind="press", arg="ctrl+s"), before=[["wait", 0.1]])
    yield "a step that nobody knows", saves, "host", dict(step=dict(kind="jump", arg=""))
    yield "a step, and stop", dict(saves, later=[[0.0, [dict(voice="stop")]]]), "host", dict(step=dict(kind="press", arg="ctrl+s"), before=[["wait", 0.1]])
