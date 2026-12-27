"""Which phrases are about what the user wants kept, which may be the name of an own command, and how a fact is said back."""

from types import SimpleNamespace as NS

START = {"paint": "paint-id", "snipping tool": "snip-id", "photos": "photos-id", "command prompt": "cmd-id", "obs studio": "obs-id"}
WANTED = {name: 6000 for name in ("remember.yours", "remember.sentence", "private.request", "private.numbers")}
NAMES = [
    "stop", "help", "go to sleep", "open Notepad", "show numbers", "start dictation", "seven", "click save", "forget everything", "wake up", "good morning", "lights", "my mail", "party", "tea time", "one two buckle my shoe", "banana", "work", "guten Morgen", "காலை வணக்கம்", "அடுத்த பாட்டு",
    "keep it", "log me in", "set up hands-free", "start with Windows", "check my sign-in", "speak faster", "speaks lower", "read in the code", "make a new password", "scroll down", "take a screenshot", "louder", "back", "drive mode", "restart Freefall", "twenty five", "a hundred", "123",
    "show all commands", "save my card", "type hello", "play some music", "captions at the top", "settings", "enter the code", "export my passwords", "open paint", "open obs studio", "go to youtube", "youtube", "photos", "my other half", "what is five plus five", "next step", "let me finish",
]


def more(notes):
    from common import made, phrases, spoiled

    from ffdesk import own, private, remember, setup
    from ffdrive import launcher, memory

    launcher.start_apps = launcher.known_apps = lambda *a: START
    launcher._start_apps = dict(START)
    memory.load, memory.words = lambda: dict(facts=[], commands={}, learned=[]), lambda: []
    texts = [*phrases(), *NAMES, *made(remember, 40), *made(private, 12), *made(setup, 12)]
    for part in (own.SLEEP, own.WAKE, own.REPEAT, own.MORE, own.HELP, own.STATE, own.DID, own.HEARD, own.MODES, remember.KNOW, remember.HERE, remember.ALONE, remember.FIXED, setup.KEEP, setup.UNDO, setup.ALL, setup.SETTINGS):
        texts += sorted(part)
    texts = list(dict.fromkeys([*texts, *spoiled(texts, 3000)]))
    out = []
    d = NS(listener=NS(tell=lambda text, *a: out.append(["half", text])), say=lambda text, *a: None, s=dict(quiet=True))
    d.plan = NS(known=remember.quick.__globals__ and __import__("ffdesk.plan", fromlist=["Plan"]).Plan.known, busy=False, asked="", hold="")
    d.pending_q = None
    one = remember.Remember(d)
    one.command = lambda whole, phrase, request: out.append(["command", phrase, request])
    one.word = lambda text: out.append(["word", text])
    one.fact = lambda text: out.append(["fact", text])
    one.quiet = lambda on: out.append(["company", on])
    one.tell_all = lambda only: out.append(["all", only])
    one.forget = lambda what: bool(out.append(["forget", what])) or True
    memory.matches = lambda asked: out.append(["about", asked]) or [("word", "x")]
    for text in texts:
        remember.yours(text), remember.sentence(text), private.request(text), private.numbers(text)
        notes.add("remember.fixed", [text], one.taken.__func__ and remember.bare(text) in remember.FIXED)
        notes.add("remember.complete", [text], bool(one.complete(text)))
        notes.add("remember.taken", [text], one.taken(text, remember.bare(text)))
        out.clear()
        one.stop()
        did = one.whole(text)
        some = [line for line in out if not (line[0] == "half" and line[1].startswith("Okay"))]
        if some and some[0][0] == "half":
            some[0].append(one.half[2])
        notes.add("remember.whole", [text], some[0] if did and some else None)
    facts = ["my doctor is Dr. Rao", "my doctor's name is Dr. Rao", "I like tea", "Kaveen is my brother", "Asha has two cats", "We were in Goa", "The office opens at nine", "my wife is Priya", "is it", "my name was Omar", "When I say mum, I mean Asha", "என் பெயர் ஆஷா"]
    asked = ["my doctor", "my name", "doctor", "I like tea", "tea", "that I like tea", "Kaveen", "my brother", "Asha", "cats", "Goa", "the office", "my wife", "Priya", "", "name", "my doctor's name", "Dr. Rao", "mum", "ஆஷா"]
    for what in asked:
        for fact in facts:
            notes.add("remember.meant", [what, fact], remember.Remember.meant(what, fact))
