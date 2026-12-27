"""Writing by voice, and changing words that stand in a field: into fields of every kind, while the words are still being said, and at random."""

import json
import random
from types import SimpleNamespace

from plays import BUTTON, CHECK, COMBO, DOC, EDIT, TEXT, browser, piece, row, rule, win

BACK = 0x08


def field(p):
    """What stands in the field with the cursor, and where the cursor is."""
    front = p.wu.foreground()
    try:
        now = front and p.stage("caret", front, None)
    except OSError as why:
        return str(why)
    if not isinstance(now, dict):
        return now
    text, before = now["text"], now["before"]
    return [text if len(text) < 2000 else [len(text), text[-40:]], before if before is None else len(before), now["chosen"][:2000], now["after"], now["lines"], now["name"]]


def wire(p, names):
    """The eyes of dictate.py look at the stage. `names`: the user's own words."""
    from ffdrive import dictate

    def place(win, size=400, whole=False):
        found = p.stage("caret", win, None if whole else size)
        return SimpleNamespace(**found) if isinstance(found, dict) else found

    dictate.place = place
    dictate.choose = lambda win, first, last: p.stage("choose_words", win, first, last)
    dictate.own_words = lambda: list(names)
    return dictate


def do_hands(p, now, steps, names=(), focus=0):
    """Several steps, one after the other. `mark`: the step is about the phrase that was written last."""
    dictate = wire(p, names)
    newest, stops = [], p.voice.heard

    def heard(words):
        what, _, more = words.partition(" ")
        if what == "words":
            newest[:] = [json.loads(more)]
        else:
            stops(words)

    p.voice.heard = heard
    out, mark = [], {}
    for kind, order in steps:
        order = dict(order)
        if "wait" in order:
            p.sleep(order.pop("wait"))
        if kind == "press":  # the user does it
            codes = order["codes"]
            p.stage("send", [["key", code, False, False] for code in codes] + [["key", code, True, False] for code in reversed(codes)])
            continue
        if order.pop("mark", False):
            order.update(mark)
        hands = dictate.Hands(now.emit, now.stop, ui_pid=now.own, focus_hwnd=focus)
        hands.flight = p.flight(now)
        hands.word = lambda name: newest.pop() if newest else None
        result = hands.run(kind, "", **order)
        if result.get("sum"):
            mark = dict(n=result["n"], sum=result["sum"])
        out.append([p.written(result), field(p)])
    return out


# ---- fields

FIELD = dict(x=40, y=140, w=600, h=200)


def page(text="", kind=EDIT, name="Message", others=(), **how):
    """One page with this field, and the cursor in it."""
    more = {one: how.pop(one) for one in ("focused", "readonly", "sealed", "enabled") if one in how}
    if how.get("lines") is None:
        how["lines"] = kind != DOC
    field = row(name, kind, *FIELD.values(), **dict(dict(value=text, focused=True), **more))
    return dict(home=dict(rows=[field, *others], editors={name: how}))


def word(text="", kind=DOC, exe="winword.exe", **how):
    """A window of a program with one field."""
    more = {one: how.pop(one) for one in ("later", "rules", "own") if one in how}
    return piece([win(31, "Letter - Editor", exe, page="home")], pages=page(text, kind, **how), **more)


def web(text="", kind=EDIT, title="Planner", url="https://planner.example/new", **how):
    more = {one: how.pop(one) for one in ("later", "rules", "own") if one in how}
    return piece([browser(21, (title, url, "home"))], pages=page(text, kind, **how), **more)


def write(*text, **more):
    return "dictate", dict(text=list(text), **more)


def edit(act, *words, **more):
    return "edit", dict(act=act, **dict(zip("ab", words)), **more)


def tested():
    """What the tests of the Python app write, and into what."""
    import sys
    from pathlib import Path

    from ffdrive import dictate

    sys.path.insert(0, str(Path(dictate.__file__).resolve().parents[1] / "tests/benchmark"))
    import test_dictation

    return [(before, heard, how) for how, all_ in (("heard", test_dictation.WRITTEN), ("typed", test_dictation.TYPED)) for before, heard, _ in all_]


def said(*told, pace=0.3, first=0.05):
    """Words that come while they are being said. "|" at the end: they pause. The last one is all of the phrase."""
    out = []
    for n, one in enumerate(told):
        last = n == len(told) - 1
        words = dict(text=one, final=True) if last else dict(text=one.rstrip("|"), paused=one.endswith("|"))
        out.append([round(first + pace * n, 4), [dict(voice="words " + json.dumps(words, ensure_ascii=False))]])
    return out


LIVE = "dictate", dict(text=[], live=True)
DEAR = "Dear Asha,\n"
MADE = [
    "Dear Asha comma new line I will come tomorrow", "I am late today.", "See you tomorrow.", "Is that okay?", "new line", "full stop", "question mark", "open quote hello close quote", "and a half",
    "Tomorrow.", "Meier.", "asha at sign example dot com", "nine eight seven six five", "new paragraph the next point", "I", "we meet on Friday", "well hyphen known", "- a list", "நாளைக்கு வரேன்", "முற்றுப்புள்ளி",
    "मैं कल आऊंगा।", "एक दो तीन", "🙂 it is fine", "capital k seven", "literal comma", "the word comma is short", "percent sign",
]  # fmt: skip
TEXTS = [
    "", "Dear Asha,\n", "Tea and milk and tea.", "I like tea a lot", "Hello, how are you? I said hallo.", "one\ntwo\nthree", "Mr Meier met Meier", "The code is K7.", "It’s “fine”, don’t worry", "நான் நாளைக்கு வரேன்",
    "यह अच्छा है। यह ठीक है।", "a  b   c", "Milk\nEggs\n\nBread\n", "x", "Straße und Strasse", "tea tea tea tea", "She said 🙂 and left 🙂",
]  # fmt: skip


def all():
    def one(title, stage, *steps, **more):
        return title, stage, "hands", dict(steps=list(steps), **more)

    # ---- writing
    yield one("several phrases become one text", word(DEAR), write("I will come", "Tomorrow.", "Is that okay?"))
    yield one("one after the other", word(DEAR), write("I will come"), write("Tomorrow."), write("Is that okay?"))
    yield one("into a page", web("Hello"), write("comma how are you question mark"))
    yield one("the user's own words", word("I met"), write("Meier."), names=["Meier"])
    yield one("words that are not their own", word("I met"), write("Tomorrow."), names=["Meier"])
    yield one("a new line in a program", word("Hello"), write("new line"), write("there"))
    yield one("a new line in a chat never sends", web("Hello", rules=[rule("press enter", dict(page=[21, "sent"]))]), write("new line"), write("there"))
    yield one("a new line in Notepad", word("Hello", exe="notepad.exe"), write("new line there"))
    yield one("a new line in a field with one line", web("Hello", lines=False), write("new line"))
    yield one("several lines in a field with one line", web("", lines=False), write("Dear Asha, new line, how are you?"))
    yield one("in the middle of a text", word("I home", at=2), write("go"))
    yield one("in the middle of a word", word("I amhome", at=4), write("at"))
    yield one("before a small letter", word("I am and you too", at=5), write("late."))
    yield one("before a big letter", word("I am. You too", at=6), write("Late."))
    yield one("before a number", word("Room 7", at=5), write("number"))
    yield one("over a selection", word("I like tea a lot", chosen="tea"), write("coffee"))
    yield one("the same again over a selection", word("I met Mr Meyer in India", chosen="Meyer"), write("Meier.", like=True))
    yield one("a small word over a big one", word("Tea is good", chosen="Tea"), write("coffee.", like=True))
    yield one("a sentence over a sentence", word("I am late. See you.", chosen="See you."), write("Come soon.", like=True))
    yield one("the end first", word("I met Mr Meyer in India", at=3), write("He is well.", end=True))
    yield one("the end first, over a selection", word("I met Mr Meyer in India", chosen="met"), write("saw", end=True))
    yield one("the end first, and nothing to write", word("I met Mr Meyer in India", at=3), write(end=True))
    yield one("typed as it was said", web("", lines=False), write("berlin.", how="typed"))
    yield one("typed behind something", web("Dear", lines=False), write("Asha comma", how="typed"))
    yield one("a spelled word", word("the code is"), write("K7", how="spelled"), write("x", how="glue"), write("9", how="glue"))
    yield one("a spelled word over a selection", word("I met Mr Meyer today", chosen="Meyer"), write("meier", how="spelled", like=True))
    yield one("a spelled small word over a selection", word("I met mr meyer today", chosen="meyer"), write("meier", how="spelled", like=True))
    yield one("nothing to write", word("Hello"), write())
    yield one("only blanks", word("Hello"), write("  "))
    yield one("a string and no list", word("Hello"), ("dictate", dict(text="my friend")))
    yield one("signs of other languages", word("நான்"), write("நாளைக்கு வரேன் முற்றுப்புள்ளி"), write("மாலை வணக்கம்"))
    yield one("letters outside of the first plane", word("It is"), write("fine 🙂"), write("🙂🙂 yes"))
    yield one("into a list to choose from", word("", kind=COMBO, lines=False), write("Chennai"))
    yield one("a long text", word("tea " * 300), write("And more of it. " * 12))
    yield one("a field that takes a whole text at once", word("Hello", classic=True), write("my friend new line and neighbour"), edit("undo"), edit("redo"))
    yield one("Notepad takes a whole text at once", word("Hello", exe="notepad.exe", classic=True), write("my friend"), write("new line and you"))

    # ---- where nothing can be written
    yield one("nothing has the cursor", word("Hello", focused=False), write("my friend"), edit("undo"), edit("replace", "Hello", "Bye"))
    yield one("a button has the cursor", piece([win(31, "Letter", "winword.exe", page="home")], pages=dict(home=dict(rows=[row("Save", BUTTON, 40, 40, focused=True)]))), write("my friend"))
    for name, act in (("text", write("my friend")), ("letters", write("x7", how="spelled")), ("words while they are said", LIVE), ("a change", edit("replace", "a", "b")), ("undo", edit("undo"))):
        yield one(f"never into a password: {name}", web("tiger", sealed=True, name="Password", later=said("my dear.", "my dear friend.")), act)
    yield one("a text that is only to be read", word("Hello", readonly=True), write("my friend"))
    yield one("a field that is off", word("Hello", enabled=False), write("my friend"))
    yield one("a web page is no field", web("", kind=DOC, title="News", name="News"), write("my friend"))
    yield one("no window", piece([], front=0), write("my friend"))
    yield one("our own window in front", piece([win(93, "Settings", "xenode.exe", pid=990), win(31, "Letter", "winword.exe", page="home")], pages=page("Hello"), own=990), write("my friend"), focus=31)
    yield one("our own window in front, and nothing before", piece([win(93, "Settings", "xenode.exe", pid=990)], pages={}, own=990), write("my friend"))
    yield one("a page to sign in may be written on", web("", title="Sign in to your account", lines=False, name="Email"), write("asha at sign example dot com", how="typed"))
    yield one("a guarded window", piece([win(31, "Vault", "keepass.exe", page="home")], pages=page("Hello")), write("my friend"))
    yield one("a chat with an ai", piece([win(31, "Chat", "claude.exe", page="home", product="Claude")], pages=page("Hello")), write("my friend"))
    yield one("a program of the administrator", piece([win(31, "Setup", "setup.exe", page="home", elevated=True)], pages=page("Hello")), write("my friend"))
    yield one("Windows asks for something", word("Hello", later=[[0.0, [dict(shut=True)]]]), write("my friend", wait=0.05))
    yield one("Windows asks for something in the middle", word("Hello", later=[[0.03, [dict(shut=True)]]]), write("my dear friend and neighbour"))
    for at in (0.0, 0.01, 0.05, 0.1, 0.4):
        yield one(f"another window comes after {at}", piece([win(31, "Letter", "winword.exe", page="home"), win(32, "Other", "other.exe")], pages=page("Hello"), later=[[at, [dict(front=32)]]]), write("my dear friend and neighbour"))
        yield one(f"stop after {at}", word("Hello", later=[[at, [dict(voice="stop")]]]), write("my dear friend and neighbour"))
        yield one(f"the window is gone after {at}", word("Hello", later=[[at, [dict(gone=31)]]]), write("my dear friend and neighbour"))
    yield one("the window does not answer", word("Hello", later=[[0.0, [dict(silent=[31, 9.0])]]]), write("my friend", wait=0.05))
    yield one("it does not answer for a moment", word("Hello", later=[[0.02, [dict(silent=[31, 0.6])]]]), write("my friend"))

    # ---- fields with ways of their own
    yield one("a field that does not tell where the cursor is", word("Hello", mute=True), write("Asha"), edit("replace", "Hello", "Bye"), edit("undo"))
    yield one("a field that does not tell, and is empty", word("", mute=True), write("Asha"), edit("undo"), edit("undo"))
    yield one("a field that does not tell, and takes nothing", word("Hello", mute=True, deaf=True), write("Asha and Ravi"))
    yield one("words that do not arrive", word("Hello", deaf=True), write("my friend and neighbour"))
    yield one("words that arrive late", word("Hello", late=0.5), write("my friend and neighbour"), write("too"))
    yield one("words that arrive much too late", word("Hello", late=2.5), write("my friend and neighbour"))
    yield one("a field with little room", word("Hello", most=12), write("my friend and neighbour"))
    yield one("a field with almost enough room", word("Hello", most=26), write("my friend and neighbour"))
    yield one("the app corrects a word", word("", fixes=[["teh ", "the "], ["hte ", "the "]]), write("I saw teh cat and hte dog in the garden"))
    for words in ("teh cat", "teh old cat", "teh", "I saw teh cat", "I saw teh cat and teh dog", "come to teh garden with all of us today", "a teh b teh c teh d"):
        yield one(f"the app corrects behind something: {words}", word("Hello.", fixes=[["teh", "the"]]), write(words), edit("scratch", mark=True))
        yield one(f"the app corrects a lot behind something: {words}", word("Hello.", fixes=[["teh", "them"]]), write(words), edit("scratch", mark=True))
    yield one("the app corrects very much", word("", fixes=[["a", "zzzz"]]), write("banana and ananas"))
    yield one("other quotation marks", word("", fixes=[['"', "”"], ["'", "’"]]), write("open quote it's fine close quote he said"), edit("select", "it's fine"))
    yield one("a list goes on by itself", word("- tea", fixes=[["\n", "\n- "]]), write("new line milk"), write("new line bread"))

    # ---- into the field that was named
    fields = [row("Address", EDIT, 40, 20, 300, 24), row("Title", EDIT, 40, 60, 300, 24), row("My note", EDIT, 40, 100, 300, 24), row("Save", BUTTON, 40, 400, 80, 30)]
    form = dict(home=dict(rows=fields, editors={"My note": dict(lines=True), "Title": {}}))
    for place in ("my note", "the title", "the note", "my diary", "titel", "the message box", "the document", "send", "address"):
        yield one(f"into {place}", piece([win(31, "Form", "form.exe", page="home")], pages=form), write("buy milk", place=place))
        yield one(f"into {place}, on a page", piece([browser(21, ("Form", "https://form.example/", "home"))], pages=form), write("buy milk", place=place))
    only = dict(home=dict(rows=[row("Search notes", EDIT, 40, 20, 300, 24), row("Body", EDIT, 40, 60, 300, 200)], editors={"Body": dict(lines=True)}))
    for place in ("my notes", "my note", "the body", "search notes", "the text"):
        yield one(f"beside a search: {place}", piece([win(31, "Notes", "notes.exe", page="home")], pages=only), write("buy milk", place=place))
    yield one("the field with the cursor is the note", word("Tea", name="Body"), write("and milk", place="my note"))
    yield one("the cursor in a search is not in the note", word("", name="Search notes", lines=False), write("buy milk", place="my note"))
    bar = "press", dict(codes=[0x11, 0x4C])
    yield one("the cursor in the address bar is not in the note", piece([browser(21, ("Form", "https://form.example/", "home"))], pages=page("Tea", name="Body")), bar, write("and milk", place="my note"))
    yield one("into the address bar", piece([browser(21, ("Form", "https://form.example/", "home"))], pages=page("Tea", name="Body")), bar, write("example dot com", how="typed"))
    yield one("the address bar in a new tab", piece([browser(21, ("New tab", "https://form.example/", "home"))], pages=page("Tea", name="Body")), bar, write("example dot com", how="typed", look=True))
    yield one("a document", piece([win(31, "Letter", "winword.exe", page="home")], pages=page("Tea", kind=DOC, focused=False, name="Page 1 content")), write("and milk", place="my document"))
    yield one("a document on a page", piece([browser(21, ("Doc", "https://doc.example/", "home"))], pages=page("Tea", kind=DOC, focused=False, name="Page 1 content")), write("and milk", place="my document"))
    yield one("a field that comes later", piece([win(31, "Form", "form.exe", page="empty")], pages=dict(form, empty=dict(rows=[])), later=[[0.5, [dict(page=[31, "home"])]]]), write("buy milk", place="my note"))

    # ---- into the only one there is
    chat = [row("Search", EDIT, 40, 20, 300, 24), row("Type a message", EDIT, 40, 600, 700, 40), row("Asha Rao", TEXT, 40, 80, 300, 24)]
    talk = dict(home=dict(rows=chat, editors={"Type a message": dict(lines=True)}))
    for exe in ("whatsapp.root.exe", "msedge.exe", "chrome.exe"):
        yield one(f"the message box of {exe}", piece([win(31, "Chat", exe, page="home")], pages=talk), write("on my way", look=True, how="typed"))
    yield one("the message box, from the address bar", piece([browser(21, ("Chat", "https://chat.example/", "home"))], pages=talk), bar, write("on my way", look=True, how="typed"))
    yield one("a new tab has the cursor in the address bar", piece([browser(21, ("New tab", "", "home"))], pages=dict(home=dict(rows=[]))), write("weather in chennai", look=True, how="typed"))
    yield one("two fields, and none is for a message", piece([win(31, "Form", "form.exe", page="home")], pages=form), write("on my way", look=True, how="typed"))
    yield one("the cursor is there already", word("Hello"), write("my friend", look=True, how="typed"))

    # ---- into what was opened for it
    empty = dict(note=dict(title="Untitled - Notepad", rows=[row("Text editor", DOC, 0, 60, 800, 500, value="", focused=True)], editors={"Text editor": dict(classic=True)}))
    full = dict(note=dict(title="Bills - Notepad", rows=[row("Text editor", DOC, 0, 60, 800, 500, value="Milk 40", focused=True)]))
    pad = win(41, "Untitled - Notepad", "notepad.exe", cls="Notepad", page="note")
    other = win(31, "Letter", "winword.exe", page="home")
    yield one("into Notepad that was opened", piece([pad, other], pages=dict(page("Hello"), **empty)), write("buy milk", opened=True, how="typed"))
    yield one("Notepad with something of theirs", piece([pad, other], pages=dict(page("Hello"), **full)), write("buy milk", opened=True, how="typed"))
    yield one("into Notepad that comes later", piece([win(5, "", "explorer.exe", cls="Progman")], pages=empty, front=5, later=[[0.9, [dict(add=pad)]]]), write("buy milk", opened=True, how="typed"))
    yield one("into Word that comes later", piece([win(5, "", "explorer.exe", cls="Progman")], pages=page(""), front=5, later=[[0.9, [dict(add=other)]]]), write("buy milk", opened=True))
    yield one("nothing comes that could be written on", piece([win(5, "", "explorer.exe", cls="Progman")], pages={}, front=5), write("buy milk", opened=True, how="typed"))
    yield one("only a search was opened", piece([win(31, "Look", "look.exe", page="home")], pages=page("", name="Search the web", lines=False)), write("buy milk", opened=True, how="typed"))
    yield one("words come while it opens", piece([win(5, "", "explorer.exe", cls="Progman")], pages=empty, front=5, later=[[0.7, [dict(add=pad)]], *said("buy", "buy milk and", "buy milk and bread", pace=0.5)]), ("dictate", dict(text=[], live=True, opened=True, how="typed")))

    # ---- while the words are being said
    talks = {
        "as they come": ("I will.", "I will come to.", "I will come to Morrow at.", "I will come tomorrow at nine.|", "I will come tomorrow at nine because.", "I will come tomorrow at nine because I can."),
        "marks": ("Dear Asha new.", "Dear Asha new line.", "Dear Asha new line how are.", "Dear Asha new line how are you stop.|", "Dear Asha, new line, how are you?"),
        "taken back": ("send it to.", ""),
        "all of it at once": ("I will come tomorrow.",),
        "nothing": ("", ""),
        "only one word": ("Hello.", "Hello"),
        "another beginning": ("the cat sat on.", "a dog sat on the mat.", "A dog sat on the mat."),
        "tamil": ("நான் நாளை.", "நான் நாளைக்கு வர.", "நான் நாளைக்கு வரேன்.", "நான் நாளைக்கு வந்தேன்"),
        "hindi": ("मैं कल आ.", "मैं कल आऊं.|", "मैं कल आऊंगा।"),
        "urdu": ("میں کل.", "میں کل آؤں گا.|", "میں کل آؤں گا۔"),
        "a pause and more": ("I am here.|", "I am here.|", "I am here and there.|", "I am here and there now"),
        "it goes to and fro": ("a b c.|", "a b.|", "a b c d.|", "a.|", "a b c d e"),
        "emoji": ("so 🙂 good.|", "so 🙂 good 🙂 and.|", "so good and well"),
    }
    for name, told in talks.items():
        for kind, stage in (("a program", word), ("a page", web)):
            for before in ("", DEAR, "Then"):
                yield one(f"words while they are said: {name}, in {kind}, after {before!r}", stage(before, later=said(*told)), LIVE, edit("scratch", mark=True))
        yield one(f"words that come very fast: {name}", word("Hello.", later=said(*told, pace=0.02)), LIVE)
        yield one(f"words in one line: {name}", web("", lines=False, later=said(*told)), LIVE)
        yield one(f"words in the middle: {name}", word("I home", at=2, later=said(*told)), LIVE)
        yield one(f"words in a field that does not tell: {name}", word("Hello", mute=True, later=said(*told)), LIVE)
        yield one(f"words in a field that takes nothing: {name}", word("Hello", deaf=True, later=said(*told)), LIVE)
        yield one(f"words that arrive late: {name}", word("Hello", late=0.4, later=said(*told)), LIVE)
        yield one(f"a field that takes away whole letters: {name}", word("", whole=True, later=said(*told)), LIVE, edit("scratch", mark=True))
        yield one(f"typed while they are said: {name}", web("", lines=False, later=said(*told)), ("dictate", dict(text=[], live=True, how="typed", look=True)))
        yield one(f"the app corrects while they are said: {name}", word("", fixes=[["cat", "Cat"], ["tomorrow", "Tomorrow"], ["a", "A"]], later=said(*told)), LIVE)
    for n, (before, heard, how) in enumerate(tested()):
        parts = heard.split()
        yield one(f"word by word {n}", word(before, later=said(*(" ".join(parts[:k]) for k in range(1, len(parts) + 1)), heard, pace=0.1)), ("dictate", dict(text=[], live=True, how=how)), names=["Meier"])
    yield one("an ear that falls silent", word("", later=said("good morning to.", "good morning to all of.", "x")[:2]), LIVE)
    yield one("an ear that says nothing at all", word("Hello"), LIVE)
    yield one("stop while they are said", word("Hello", later=[*said("my dear friend and.|", "my dear friend and you"), [0.2, [dict(voice="stop")]]]), LIVE)
    yield one("another window while they are said", piece([win(31, "Letter", "winword.exe", page="home"), win(32, "Other", "other.exe")], pages=page("Hello"), later=[*said("my dear.|", "my dear friend and.|", "my dear friend"), [0.3, [dict(front=32)]]]), LIVE)
    yield one("words behind a selection", word("I like tea a lot", chosen="tea", later=said("coffee and.", "coffee and milk")), LIVE)
    yield one("the end first, while they are said", word("I like tea", at=2, later=said("and.", "and milk")), ("dictate", dict(text=[], live=True, end=True)))

    # ---- changing
    yield one("take back the last phrase", word("Dear Asha,"), write("I am late."), edit("scratch", mark=True), edit("scratch", mark=True))
    yield one("take it back where it is not", word("Dear Asha,"), write("I am late."), ("edit", dict(act="scratch", n=3, sum="0000")))
    yield one("take back what nobody has written", word("Dear Asha,"), edit("scratch"))
    yield one("the last phrase", word("Dear Asha."), write("See you."), edit("phrase", mark=True), write("Bye.", like=True))
    yield one("replace once", word("Hello, how are you? I said hallo."), edit("replace", "how", "where"), edit("replace", "hello", "good morning"))
    yield one("replace, and go on at the end", word("tea and milk"), edit("replace", "tea", "coffee"), write("and bread"))
    yield one("replace, and stay in the middle", word("tea and milk", at=3), edit("replace", "milk", "bread"), write("x"))
    for which in (0, 1, 2, 3, 4, "first", "last", "all", "both"):
        yield one(f"replace {which}", word("tea and tea and tea"), edit("replace", "tea", "iced tea"), edit("replace", "tea", "iced tea", which=which))
    yield one("what is not there", word("tea and milk"), edit("replace", "water", "juice"), edit("select", "water"), edit("range", "tea", "water"), edit("range", "water", "tea"))
    yield one("a similar word", word("Mr Meier is here"), edit("replace", "Meyer", "Maier"), edit("select", "Mayer"))
    yield one("a big letter stays", word("Tea is good. tea is hot"), edit("replace", "tea", "coffee", which="all"))
    yield one("a big letter in the middle", word("I met Asha today"), edit("replace", "Asha", "ravi"), edit("replace", "ravi", "asha", like=True))
    yield one("select", word("Tea and milk and bread"), edit("select", "milk"), edit("range", "tea", "milk"), edit("delete"))
    yield one("select over several lines", word("one\ntwo\nthree\nfour"), edit("range", "two", "four"), edit("delete"))
    yield one("select everything", word("one\ntwo"), edit("all"), write("new"))
    yield one("the last word", word("Mr Meier met Meier. "), edit("word"), write("Meyer", how="spelled", like=True))
    yield one("the last word with a sign in it", word("a well-known, it's fine-ish."), edit("word"))
    yield one("no last word", word(" ... "), edit("word"))
    yield one("delete a word", word("Tea and cold milk."), edit("delete", "milk"), edit("delete", "tea"), edit("delete", "cold"))
    yield one("delete a word before another", word("one two three"), edit("delete", "one"), edit("delete", "three"))
    yield one("delete nothing", word("Tea and milk"), edit("delete"), edit("replace", "", "x"))
    yield one("delete what is selected", word("Tea and milk", chosen="and "), edit("delete"))
    yield one("replace what is selected", word("Tea and milk", chosen="and"), edit("replace", "", "or"))
    yield one("undo and redo", word("Tea"), write("and milk"), edit("undo"), edit("redo"), edit("undo"), edit("undo"))
    yield one("undo what does not come back", word("Tea", back="none"), write("and milk"), edit("undo"))
    yield one("undo letter by letter", word("Tea", back="letters"), write("and milk"), edit("undo"))
    yield one("a change that goes wrong is taken back", word("tea and milk", fixes=[["juice", "te"]]), edit("replace", "milk", "juice"))
    yield one("a change that goes wrong in small steps", word("tea and milk", fixes=[["juic", "te"]], back="letters"), edit("replace", "milk", "juice"))
    yield one("a change that goes wrong for good", word("tea and milk", fixes=[["juice", "te"]], back="none"), edit("replace", "milk", "juice"))
    yield one("a change that does nothing", word("tea and milk", deaf=True), edit("replace", "milk", "juice"), edit("delete", "milk"))
    yield one("a change that is seen late", word("tea and milk", late=0.4), edit("replace", "milk", "juice"))
    for how in ("no", "wrong", "fault"):
        yield one(f"words cannot be selected: {how}", word("tea and milk", chooses=how), edit("replace", "milk", "juice"), edit("select", "tea"))
    yield one("words that are spelled in another way", word("It’s “fine”, don’t worry"), edit("replace", "don't", "do not"), edit("select", "it's fine"))
    yield one("words over an end of a line", word("one\ntwo three"), edit("replace", "one two", "both"), edit("select", "two three"))
    yield one("the same line twice", word("tea\nmilk\ntea\nmilk"), edit("select", "milk", which=2), edit("range", "tea", "milk"))
    yield one("a text in Tamil", word("நான் நாளைக்கு வரேன். நாளைக்கு பார்க்கலாம்"), edit("replace", "நாளைக்கு", "இன்னைக்கு", which="last"), edit("delete", "நான்"))
    yield one("a very long text", word("tea ", times=50001), edit("replace", "tea", "milk", which="all"), write("and more of it"))
    yield one("a change in a password", web("tiger", sealed=True, name="Password"), edit("replace", "tiger", "x"), edit("undo"), edit("all"))
    for at in (0.0, 0.01, 0.03, 0.06):
        yield one(f"stop a change after {at}", word("tea and milk and tea", later=[[at, [dict(voice="stop")]]]), edit("replace", "tea", "coffee", which="all"))
        yield one(f"another window during a change after {at}", piece([win(31, "Letter", "winword.exe", page="home"), win(32, "Other", "other.exe")], pages=page("tea and milk and tea"), later=[[at, [dict(front=32)]]]), edit("replace", "tea", "coffee", which="all"))

    # ---- at random
    dice = random.Random(41)
    ways = [{}, {}, {}, dict(classic=True), dict(late=0.1), dict(whole=True), dict(back="letters"), dict(mute=True), dict(most=60), dict(fixes=[["teh", "the"], ["i ", "I "]]), dict(chooses="no"), dict(at=3), dict(at=0)]
    for n in range(260):
        text, how, steps, later, clock = dice.choice(TEXTS), dict(dice.choice(ways)), [], [], 0.0
        words = text.split() or ["tea"]
        for _ in range(dice.randint(1, 5)):
            what = dice.random()
            some = " ".join(words[(at := dice.randrange(len(words))) : at + dice.randint(1, 3)])
            if what < 0.34:
                steps.append(write(*dice.sample(MADE, dice.randint(1, 3)), how=dice.choice(["heard"] * 5 + ["typed", "spelled", "glue"]), like=dice.random() < 0.2, end=dice.random() < 0.3))
            elif what < 0.5:
                steps.append(edit("replace", some, dice.choice(["coffee", "Meier", "a new thing", "நாளை", ""]), which=dice.choice([None, None, "all", "first", "last", 1, 2]), like=dice.random() < 0.2))
            elif what < 0.6:
                steps.append(edit(dice.choice(["select", "delete"]), some, which=dice.choice([None, "first", "last", "all"])))
            elif what < 0.66:
                steps.append(edit("range", dice.choice(words), dice.choice(words)))
            elif what < 0.9:
                steps.append(edit(dice.choice(["undo", "redo", "scratch", "scratch", "phrase", "word", "delete", "all"]), mark=dice.random() < 0.8))
            else:
                steps.append(write(dice.choice(MADE), look=True, how="typed"))
        yield one(f"at random {n}", (word if dice.random() < 0.6 else web)(text, **how), *steps, names=dice.choice([[], ["Meier", "Asha"]]))
    for n in range(140):
        phrase = dice.choice(MADE + ["I will come tomorrow at nine because I can", "Dear Asha comma new line how are you question mark", "நான் நாளைக்கு வரேன் நீ எப்ப வர", "मैं कल नौ बजे आऊंगा और तुम"]).split()
        told = []
        for k in range(1, len(phrase) + 1):
            if dice.random() < 0.75:
                now = phrase[:k]
                if dice.random() < 0.2:
                    now[dice.randrange(k)] = dice.choice(["tree", "நாள", "to", "है", "comma", "new"])
                told.append(" ".join(now) + dice.choice(["", ".", ".|", "|"]))
        told.append(dice.choice([" ".join(phrase), " ".join(phrase) + ".", " ".join(phrase[:-1]), ""]))
        how = dict(dice.choice(ways))
        text = dice.choice(TEXTS)
        yield one(f"said at random {n}", (word if dice.random() < 0.6 else web)(text, later=said(*told, pace=dice.choice([0.02, 0.1, 0.3])), **how), ("dictate", dict(text=[], live=True, how=dice.choice(["heard", "heard", "typed"]))), edit("scratch", mark=True))
