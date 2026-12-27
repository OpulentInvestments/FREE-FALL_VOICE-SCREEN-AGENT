"""Scenes for migration/listen.py: what is said, and what the speech service does. All of it invented."""

SOUNDS = dict(two=[2, 8000], one=[1, 8000], quiet=[1, 5000], click=[0.2, 300], long=[35, 8000], half=[0.5, 7000], three=[3, 6000], huge=[62, 4000])
OUT = []


def scene(title, who, *steps, **more):
    says = more.get("says", {})
    wait = 0.1 if says.get("status") else 5  # it was waited for already, and nobody comes
    OUT.append(dict(title=title, who=who, sounds=SOUNDS, steps=[["back", wait], *(list(one) for one in steps)], **more))


def scenes():
    sarvam()
    ahead()
    server()
    alone()
    return OUT


def sarvam():
    live = dict(live="on the way")
    for who in ("sarvam", "plan"):
        scene("what it is asked for", who, ("stream", "one"), ("read", "one"), ("spent",), words=["Meera", "Thirumalai", "Meera", "x" * 80, "Asha & Söhne"])
    scene("many words", "sarvam", ("read", "half"), words=[f"word{n}" for n in range(70)], code="auto")
    scene("another language", "sarvam", ("read", "half"), code="bho")
    scene("words on the way and the finished ones", "sarvam", ("stream", "two"), ("so far",), ("read", "two", dict(rank=1)), ("read", "two"), ("read", "two"), ("stream", "quiet"), ("read", "quiet"), ("spent",), says=live)
    scene("a click that nobody asks about is closed", "sarvam", ("stream", "click"), ("stream", "one"), ("read", "one"))
    scene("a long phrase is one piece", "sarvam", ("read", "long"), ("spent",))
    scene("a very long one", "sarvam", ("read", "huge"))
    scene("names of the screen are compared here", "sarvam", ("read", "one", dict(names=["Asha Rao"])), says=dict(words="Open Ashurao."), code="en")
    scene("own words too", "sarvam", ("read", "one"), says=dict(words="Call kavin"), words=["Kaveen"], code="en")
    scene("nobody spoke", "sarvam", ("read", "one"), says=dict(words="ம்"))
    scene("a word that is only a noise in English", "sarvam", ("read", "one"), says=dict(words="Okay."), code="en")
    scene("passwords and sleep stay here", "sarvam", ("here", True), ("asked", True), ("stream", "one"), ("read", "one"), ("asked", False), ("read", "one"), ("windows", dict(call=["hey leo", 0.9])), ("read", "one"), ("windows", dict(call=["hey leo", 0.44])), ("read", "one"),
          says=dict(words="Hey Leo."), near=dict(spell=["alpha seven", 0.9], call=["", 0.0]))  # fmt: skip
    scene("letters of a password in English", "sarvam", ("asked", True), ("read", "one"), says=dict(words="எஸ் ஏ"))
    scene("a number while a code is asked for", "sarvam", ("asked", True), ("read", "one"), says=dict(words="four eight two nine"), code="en")
    refused = dict(tries=[0.1, 0.4, 30], back=0.3)
    for code in (1003, 1011, 4000):
        scene("it hangs up at once", "sarvam", ("read", "one"), ("read", "one"), says=dict(code=code), near=dict(call=["stop", 0.9]), times=refused)
    for status in (401, 402, 403, 404, 429, 500):
        scene("it says no to the greeting", "sarvam", ("read", "one"), says=dict(status=status), near=dict(call=["stop", 0.9]), times=refused)
        scene("the gateway says no to the greeting", "plan", ("read", "one"), says=dict(status=status), near=dict(call=["stop", 0.5]), times=refused)
    for code in (4401, 4402, 1003):
        scene("the gateway hangs up", "plan", ("read", "one"), ("read", "one"), says=dict(code=code), near=dict(call=["hey ada", 0.9]), times=refused)
    scene("credits are used up in the middle", "plan", ("stream", "one"), ("read", "one"), ("hang up", 4402), ("read", "one"), near=dict(call=["", 0.0]), times=refused)
    scene("a connection that breaks off is made again", "sarvam", ("stream", "one"), ("hang up", 0), ("back", 5), ("read", "one"), ("hang up", 1000), ("back", 5), ("read", "quiet"))
    scene("without an answer the words on the way count", "sarvam", ("stream", "one"), ("read", "one"), says=dict(dumb=True, live="on the way"), times=dict(slow=0.3))
    scene("something else than a greeting", "sarvam", ("read", "half"), says=dict(hello='{"event": "error"}'), times=dict(back=0.2, tries=[0.1, 0.4, 1]), loose=True)
    scene("they go on after a pause", "sarvam", ("begin", "two", 6), ("so far",), ("settle",), ("settle",), ("so far",), ("more", "two", 6, 8), ("begin", "two", 9), ("so far",), ("more", "two", 9, 14), ("read", "two", dict(frames=14)), ("spent",), says=live)
    scene("a phrase that was asked for already", "sarvam", ("begin", "two", 8), ("settle",), ("read", "two", dict(frames=8, rank=1)), ("read", "two", dict(frames=8)), says=live)
    scene("more than three phrases", "sarvam", *[("begin", name, 4) for name in ("one", "quiet", "three", "half", "two")], ("read", "one", dict(frames=4)), ("read", "two", dict(frames=4)))
    scene("much too quiet, and it sounds like a call", "sarvam", ("read", "one", dict(apart=True)), ("windows", dict(call=["hey ada", 0.6])), ("read", "one", dict(apart=True)), says=dict(words="Hey Ada."), near=dict(call=["", 0.0]))
    scene("a secret that is asked for in the middle of a phrase", "sarvam", ("begin", "two", 4), ("here", True), ("more", "two", 4, 8), ("here", False), ("more", "two", 8, 10), ("so far",), ("settle",))


def ahead():
    """The finished words are asked for at the first short pause, not only when the phrase is over: `hear` plays the whole ear."""

    def one(title, script, says, **about):
        more = {key: about.pop(key) for key in ("near", "times") if key in about}
        steps = [("here", True)] if about.pop("here", False) else []
        scene(title, "sarvam", *steps, ("hear", script, about), code="auto", says=dict(dict(live="on the way"), **says), **more)

    come = dict(words="Tell her that I come tomorrow.")
    one("the finished words are there before the pause is over", [10, -14], come)
    one("who goes on after a short pause is heard as one sentence", [8, -3, 8, -14], dict(words=[[1.5, "Open YouTube."], [99, "Open YouTube and look for the moon."]]))
    for words in ("Open YouTube Music and play.", "Write a mail to.", "Search for."):
        one("a full stop of the service does not end half a sentence", [8, -16], dict(words=words))
    one("a known command counts as soon as its words are finished", [8, -14], dict(live="scroll", words="Scroll down."))
    one("a known command is asked for even earlier", [8, -14], dict(live="Scroll down", words="Scroll down."))
    one("what closes something gets a moment more", [8, -14], dict(live="Close this.", words="Close this."))
    one("the words on the way are told at the pause", [8, -14], dict(live="Open YouTube", words="Open YouTube Music."))
    one("stop waits for nothing", [8, -14], dict(live="Stop", dumb=True), times=dict(slow=0.4))
    one("somebody who pauses often is not paid for again and again", [6, -3, 6, -3, 6, -3, 6, -14], come)
    one("a long phrase is sent once", [85, -3, 6, -14], come)
    one("a dictated one is sent once", [6, -14, 8, -3, 8, -14], dict(live="", words=[[0.95, "Start dictation."], [99, "Tell her that I come tomorrow."]]))
    one("who set a longer pause gets it", [8, -14], come, pause=10)
    one("what stays on this PC is not asked for", [8, -14], come, here=True, near=dict(call=["", 0.0]))
    one("a call while it sleeps", [8, -14], dict(words="Hey Ada, open my mail."), here=True, near=dict(call=["hey ada ...", 0.8]))
    one("a service that does not answer ahead changes nothing", [8, -14], dict(live="Tell her that I come tomorrow", dumb=True), times=dict(slow=0.3))


def server():
    hello = dict(hello='{"address": ""}')
    scene("the sound goes there while somebody talks", "server", ("stream", "two"), ("read", "two"), ("read", "two"), says=hello)
    scene("a part of it is there already", "server", ("begin", "two", 5), ("read", "two", dict(frames=5, rank=2)), ("more", "two", 5, 8), ("read", "two", dict(frames=12, rank=1)), ("read", "two"), says=hello)
    scene("a long phrase is cut where it is quietest", "server", ("read", "long"), says=hello)
    scene("names are compared here", "server", ("read", "one", dict(names=["Asha Rao"])), says=dict(hello, words="open Ashurao"))
    scene("something newer came in between", "server", ("read", "one", dict(rank=2)), says=dict(hello, skips=True))
    scene("something more important waits", "server", ("read", "one", dict(rank=2, hurry=True)), ("says", dict(dumb=False)), ("read", "one"), says=dict(hello, dumb=True))
    scene("it hangs", "server", ("read", "one"), says=dict(hello, dumb=True), times=dict(slow=0.3, back=0.3), near=dict(call=["stop", 0.9]), loose=True)
    scene("a password never goes there", "server", ("here", True), ("asked", True), ("begin", "two", 5), ("more", "two", 5, 20), ("read", "two"), ("windows", dict(spell=["capital mike alpha seven", 0.1])), ("read", "two"), ("windows", dict(spell=["capital nine alpha", 0.95])), ("read", "two"),
          says=hello, near=dict(spell=["capital mike alpha seven", 0.9]))  # fmt: skip
    scene("while it sleeps only its name is let through", "server", ("here", True), ("begin", "two", 20), ("read", "two"), ("windows", dict(call=["hey ada", 0.2])), ("read", "two"), ("windows", dict(call=["hey ada ...", 0.8])), ("read", "two"), ("windows", dict(call=["stop", 0.9])), ("read", "two"), ("windows", dict(call=["stop", 0.5])), ("read", "two"),
          says=dict(hello, words="Hey Ada, open my mail."), near=dict(call=["", 0.0]))  # fmt: skip
    scene("the server goes away and comes back", "server", ("read", "one"), ("server", "goes"), ("read", "one"), ("windows", dict(call=["hey leo", 0.4])), ("read", "one"), ("server", "comes"), ("back", 5), ("read", "one"), ("read", "one"), says=hello, near=dict(call=["stop", 0.9]), times=dict(back=0.2))
    scene("it does not know the key", "server", ("read", "one"), ("read", "one"), says=dict(status=401), near=dict(call=["hey ada", 0.6]), times=dict(back=0.2))
    for known in ("", "127.0.0.1"):
        scene("a shorter way", "server", ("read", "half"), says=dict(hello='{"address": "127.0.0.1"}'), address=known)


def alone():
    """The speech model of this PC takes over when there is one."""
    here = dict(back=0.2, tries=[0.1, 0.4, 30])
    for who in ("sarvam", "server"):
        for model in ("fine", "slow", "broken"):
            near = dict(model=model, whole="Open my mail.", call=["stop", 0.9])
            scene("the speech model of this PC takes over", who, ("server", "goes"), ("read", "one"), ("read", "one"), says=dict(hello='{"address": "", "event": "session.begin"}'), near=near, times=here)
        scene("it does not know the key, and this PC has a model", who, ("read", "one"), says=dict(status=401), near=dict(model="fine", whole="Open my mail."), times=here)
    scene("a secret with the model of this PC", "sarvam", ("here", True), ("asked", True), ("read", "one"), ("asked", False), ("read", "one"), near=dict(model="fine", whole="எஸ் ஏ", latin="S A"))
