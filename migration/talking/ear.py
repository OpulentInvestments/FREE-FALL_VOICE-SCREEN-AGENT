"""How it listens: the microphone, the ear process, what the ear tells, asleep, only by name, its own voice in the microphone, the lock screen,
and questions without a plan."""

from . import ASK, END, NOW, over, result, talk, tell

HEARING, QUIET, READY, NOTHING = (("ear", dict(event=event)) for event in ("hearing", "quiet", "ready", "nothing"))
SARVAM = dict(ear_server="sarvam", ear_far=True)
HERE = dict(ear_server="")
ON = ("toggle",), READY


def final(text, **more):
    return "ear", dict(event="final", text=text, **more)


def partial(text, paused=False):
    return "ear", dict(event="partial", text=text, paused=paused)


def say(text, *partials, **more):
    """One phrase, as the ear tells it."""
    return HEARING, *(partial(one) for one in partials), QUIET, final(text, **more)


def world(**what):
    return "world", what


def ear(title, *steps, **more):
    talk(title, *steps, ear=True, **more)


def talks():
    # ---- on and off
    ear("it is switched on, hears and works", *ON, ("wait", 0.3), *say("Open my mail", "Open", "Open my", ms=312), NOW, *over("done", "Your mail is open."), ("wait", 8.0), ("toggle",), ("wait", 5.0))
    ear("switched off while it gets ready", ("toggle",), ("wait", 0.2), ("toggle",), ("wait", 30.0))
    ear("switched off during a task", *ON, *say("Open my mail"), NOW, ("toggle",), NOW, *over("done", "Your mail is open."), ("wait", 1.0))
    ear("switched off asleep", *ON, *say("Go to sleep."), ("toggle",), ("wait", 0.1), ("toggle",), READY, *say("Open my mail"), NOW)
    ear("nobody has agreed to it yet", ("toggle",), NOW, set=dict(local_direct_tasks=False))
    ear("listening is not wanted at all", ("toggle",), NOW, set=dict(gemini_continuous=False))
    ear("the app closes", *ON, *say("Open my mail"), NOW, ("closes",), ("wait", 5.0))
    ear("the app closes with an ear that waits", ("keep",), ("closes",), ("wait", 5.0))

    # ---- the microphone
    ear("no microphone at first", world(broken=True), ("toggle",), ("wait", 3.0), ("wait", 6.0), world(broken=False), ("wait", 4.0), READY, ("wait", 1.0))
    ear("no microphone, and it is given up", world(broken=True), ("toggle",), ("wait", 5.0), ("toggle",), world(broken=False), ("wait", 9.0))
    ear("the microphone is taken away", *ON, ("wait", 1.0), world(broken=True), ("wait", 0.1), ("wait", 9.0), world(broken=False), ("wait", 4.0), READY, *say("Open my mail"), NOW)
    ear("the microphone is taken away asleep", *ON, *say("Go to sleep."), world(broken=True), ("wait", 5.0), world(broken=False), ("wait", 4.0), READY, *say("Open my mail"), *say("Wake up."))
    ear("the microphone gives nothing", *ON, ("wait", 1.0), world(level=None), ("wait", 3.9), ("wait", 0.3), world(level=0), ("wait", 4.0), READY)
    ear("a muted microphone", *ON, ("wait", 1.0), world(silent=10.0), ("wait", 0.1), world(silent=10.2), ("wait", 0.1), world(silent=0.0), ("wait", 0.1))
    ear("a muted microphone asleep", *ON, *say("Go to sleep."), world(silent=11.0), ("wait", 0.1), *say("Wake up."), ("wait", 0.1))
    ear("its sound is cleaned, or not", *ON, ("wait", 0.1), ("set", "clean_sound", False), ("wait", 0.1), ("set", "clean_sound", True), world(cleaning=True), ("wait", 0.1), *say("Open my mail", ms=512), NOW)

    # ---- the ear process
    ear("the ear is loaded ahead of time", ("keep",), ("waiting ear", dict(event="ready")), ("wait", 1.0), ("toggle",), ("wait", 1.0), *say("Open my mail"), NOW, ("toggle",), ("wait", 1.0))
    ear("the ear that waits has died", ("keep",), ("waiting ear dies",), ("toggle",), ("wait", 1.0), READY)
    ear("nothing is loaded without a yes", ("keep",), ("wait", 1.0), set=dict(local_direct_tasks=False))
    ear("the ear dies once", *ON, HEARING, ("ear dies",), ("wait", 0.7), ("wait", 0.2), READY, *say("Open my mail"), NOW)
    ear("the ear dies again and again", *ON, *[step for n in range(4) for step in (("ear dies",), ("wait", 3.0))], READY, *[step for n in range(4) for step in (("ear dies",), ("wait", 3.0))], ("wait", 4.0), READY, set=HERE, model=True)
    ear("the ear dies again and again, and a server listens", *ON, *[step for n in range(4) for step in (("ear dies",), ("wait", 3.0))], ("wait", 4.0), READY, set=SARVAM)
    ear("an ear that works makes good what went wrong before", *ON, ("ear dies",), ("wait", 1.0), READY, *say("Scroll down"), NOW, *over("done", "Scrolled down."), ("ear dies",), ("wait", 1.0), READY)
    ear("no ear can be started", world(deaf=True), ("toggle",), ("wait", 1.0), ("wait", 9.0), world(deaf=False), ("wait", 9.0), READY, set=HERE, model=True)
    ear("no ear can be started, and a server listens", world(deaf=True), ("toggle",), ("wait", 9.0), world(deaf=False), ("wait", 5.0), READY, set=SARVAM)
    ear("the ear hangs while it gets ready", ("toggle",), ("wait", 24.9), ("wait", 0.2), ("wait", 1.0), READY)
    ear("the ear hangs with a phrase", *ON, HEARING, QUIET, ("wait", 24.9), ("wait", 0.2), ("wait", 1.0), READY, ("wait", 1.0))
    ear("the model takes long to load", ("toggle",), *[step for n in range(4) for step in (("wait", 20.0), ("ear", dict(event="loading")))], ("wait", 20.0), READY, ("wait", 40.0))
    ear("the graphics card fails", *ON, ("ear", dict(event="error", why="local", text="broken")), READY, *say("Open my mail"), NOW, set=HERE, model=True)
    ear("the processor fails as well", *ON, ("ear", dict(event="error", text="broken")), READY, ("ear", dict(event="error", text="The ear stopped working (KeyError).")), ("wait", 4.0), READY, set=HERE, model=True)
    ear("the ear fails without a word", *ON, ("ear", dict(event="error")), ("wait", 4.0), READY, set=SARVAM)
    ear("lines that nobody can read", *ON, ("garbled", 20), *say("Scroll down"), NOW, *over("done", "Scrolled down."), ("garbled", 1), ("wait", 1.0), READY, ("garbled", 1))
    ear("the ear wants to begin anew", *ON, ("ear", dict(event="retry")), ("wait", 1.0), READY)
    ear("an ear that takes nothing any more", *ON, ("wait", 0.1), world(full=True), ("wait", 0.1), world(full=False), ("wait", 1.0), READY, ("wait", 0.1))
    ear("what the ear says about itself", *ON, ("ear", dict(event="state", text="Reconnecting…")), ("ear", dict(event="state", text="Listening")), *say("Open my mail"), NOW, ("ear", dict(event="state", text="Reconnecting…")), ("ear", dict(event="something")), *over("done", "Your mail is open."))
    ear("another language", *ON, ("again",), ("wait", 0.1), READY, ("keep",), ("again",), READY, ("wait", 1.0))
    ear("a longer pause", ("keep",), *ON, ("wait", 0.1), ("set", "pause", 1.5), ("wait", 0.1), READY, ("wait", 1.0))
    ear("who thinks is changed", *ON, ("wait", 0.1), ("set", "cloud_provider", "openai"), ("wait", 0.1), ("wait", 4.0), READY, set=dict(openai_direct_tasks=True, cloud_models=dict(openai="model-2")))
    ear("the user takes the yes back", *ON, ("wait", 0.1), ("set", "local_direct_tasks", False), ("wait", 0.1), ("wait", 9.0), ("set", "local_direct_tasks", True), ("wait", 4.0), READY)
    ear("how the ear is started", ("toggle",), ("set", "ear_far", True), ("again",), ("set", "speech_auto", False), ("set", "speech", "ta"), ("again",), ("set", "ear_server", "wss://ear.example.com"), ("again",), ("set", "ear_far", False), ("again",), ("set", "pause", 2), ("again",), set=dict(ear_server="sarvam", speech="hi"), model=True)

    # ---- what is heard
    ear("words that are still coming", *ON, HEARING, partial("Write"), partial("Write to"), partial("Write to Asha that", True), partial("Write to Asha that I am late", True), QUIET, final("Write to Asha that I am late."), NOW, spare=True)
    ear("opened while they speak", *ON, HEARING, partial("Open"), partial("Open Paint and"), partial("Open Paint and draw a house", True), QUIET, final("Open Paint and draw a house."), NOW, HEARING, partial("Open Notepad and"), QUIET, NOTHING, spare=True)
    ear("a task holds still while they speak", *ON, *say("Open my mail"), NOW, HEARING, partial("The"), partial("The second one", True), QUIET, final("The second one."), NOW, HEARING, QUIET, NOTHING, *over("done", "The second mail is open.", heard=1), spare=True)
    ear("a sound and no words", *ON, HEARING, QUIET, ("wait", 1.0), NOTHING, ("wait", 5.0), HEARING, QUIET, NOTHING, HEARING, QUIET, NOTHING, *say("Scroll down"), NOW, *over("done", "Scrolled down."), HEARING, QUIET, NOTHING, HEARING, QUIET, NOTHING, ("wait", 61.0), *say("Scroll down"), NOW, *over("done", "Scrolled down."), HEARING, QUIET, NOTHING, HEARING, QUIET, NOTHING)
    ear("sounds far apart", *ON, *[step for n in range(3) for step in (HEARING, QUIET, NOTHING, ("wait", 16.0))])
    ear("the ear has said why already", *ON, *[step for n in range(3) for step in (HEARING, QUIET, ("ear", dict(event="nothing", told=True)))])
    ear("too long ago", *ON, ("ear", dict(event="notice", text="That was too long ago. Please say it again.")), ("ear", dict(event="notice", text="Something else.", told=True)), *[("ear", dict(event="notice", text="That was too long ago. Please say it again."))] * 2, READY, set=HERE, model=True)
    ear("too quiet", *ON, HEARING, QUIET, ("ear", dict(event="faint")), ("wait", 3.0), HEARING, QUIET, ("ear", dict(event="faint")), ("wait", 3.0), HEARING, QUIET, ("ear", dict(event="faint")), ("wait", 13.0), HEARING, QUIET, ("ear", dict(event="faint")), ("wait", 5.0))
    ear("too quiet asleep", *ON, *say("Go to sleep."), HEARING, QUIET, ("ear", dict(event="faint")), ("ear", dict(event="notice", text="Something.")), ("wait", 3.0))
    ear("seconds of speech cost something", *ON, ("ear", dict(event="usage", meters=dict(speech=2.5))), ("ear", dict(event="usage", meters=dict(speech=1.25))), set=SARVAM)
    ear("a password is not shown", *ON, HEARING, partial("My password is marigold"), QUIET, ("wait", 0.1), HEARING, partial("the code is 4711 8890"), QUIET)
    ear("the name that the user gave it", *ON, *say("Hey Eida, scroll down", "Hey Eida"), NOW, *over("done", "Scrolled down."), *say("Ada"), *say("Hey Ada, are you there?"))
    ear("not for the app, again and again", *ON, *[step for n in range(6) for step in (*say(f"Blah blah number {n} of it"), NOW, *(over("done", "", none=True) if n < 4 else ()))], ("wait", 1.0))
    ear("nothing in it", *ON, HEARING, QUIET, final("  "), final("Hm."), ("ear", dict(event="partial", text=" ")))

    # ---- stop, always
    ear("stop while the ai answers", *ON, *say("Open my mail"), NOW, ASK, *say("Stop."), NOW, ("model", "click 7: Open"), NOW, result("stopped", "Stopped."), END, NOW)
    ear("stop with a yes that is waited for", *ON, *say("Send it"), NOW, tell("confirm", id="c1", summary="Send this to Asha Rao"), *say("Stop."), NOW, result("stopped", "Stopped."), END, NOW)
    ear("yes by voice", *ON, *say("Send it"), NOW, tell("confirm", id="c1", summary="Send this to Asha Rao"), ("wait", 1.0), *say("Yes, please."), NOW, *over("done", "It is sent."))
    ear("no by voice", *ON, *say("Send it"), NOW, tell("confirm", id="c1", summary="Send this to Asha Rao"), ("wait", 1.0), *say("No."), NOW)
    ear("emergency stop", *ON, *say("Open my mail"), NOW, *say("Emergency stop!"), ("wait", 1.0), *say("Go to sleep."), *say("Emergency stop."), ("wait", 1.0))
    ear("wait, and go on", *ON, *say("Open my mail"), NOW, *say("Wait."), result("stopped", "Stopped."), END, NOW, *say("Go on."), NOW, *over("done", "Your mail is open."))

    ear("the buttons for stop end the task, and not the listening", *ON, *say("Open my mail"), NOW, ("button", "stop"), ("wait", 0.1), result("stopped", "Stopped."), END, NOW, *say("Open my mail"), NOW, ("button", "emergency"), ("wait", 1.0), *say("Are you there?"))

    # ---- asleep
    ear("words for sleeping", *ON, *[step for text in ("Sleep.", "Go to sleep now, please.", "Tata tata tata stop listening.", "Okay bye bye, stop listening") for step in (*say(text), *say("Wake up."))], *[step for text in ("Tell him to stop listening", "Don't stop listening") for step in (*say(text), NOW)])
    ear("who may wake it", *ON, *say("Go to sleep."), *[step for text in ("Ada is my friend.", "Hey you.", "Tell Ada that I am late.", "Start the car.", "Hey Eida") for step in say(text)])
    ear("asleep and awake", *ON, *say("Stop listening."), HEARING, partial("Open Paint and"), QUIET, final("Open Paint and draw"), *say("Wake up the kids at seven."), *say("I had a free fall dream."), *say("Freefall, wake up."), *say("Mute the mic."), *say("Hey Ada"), *say("Go to sleep."), *say("Hey Ada, open my mail"), NOW, spare=True)
    ear("stop works asleep", *ON, *say("Open my mail"), NOW, *say("Go to sleep."), *say("Stop."), NOW, result("stopped", "Stopped."), END, NOW, *say("Stop."))
    ear("it breaks off asleep", *ON, *say("Go to sleep."), ("ear dies",), ("wait", 1.0), READY, HEARING, QUIET, NOTHING, *say("Are you there?"))
    ear("a question while it sleeps", *ON, *say("Send it"), NOW, *say("Go to sleep."), tell("confirm", id="c1", summary="Send this to Asha Rao"), ("wait", 1.0), *say("Yes."), *say("Ada, yes."), NOW, set=dict(voice_replies=True))

    # ---- only by its name
    ear("three minutes without a request", *ON, ("wait", 179.0), ("wait", 2.0), HEARING, partial("And now the weather"), QUIET, final("And now the weather for tomorrow."), *say("Hey Ada, open my mail"), NOW, *over("done", "Your mail is open."), ("wait", 170.0), *say("Scroll down"), NOW, *over("done", "Scrolled down."), ("wait", 170.0), set=SARVAM)
    ear("the television", *ON, ("wait", 30.0), *[step for n in range(4) for step in (*say(f"And then they went number {n} home"), NOW, *over("done", "", none=True), ("wait", 6.0))], ("wait", 21.0), *say("The weather is fine."), *say("Wake up."), set=SARVAM)
    ear("it is told only twice", *ON, *[step for n in range(3) for step in (("wait", 181.0), *say("Hey Ada"))], set=SARVAM)
    ear("it always listens", *ON, ("wait", 400.0), set=dict(rest_after=0, **SARVAM))
    ear("the ear of this pc costs nothing", *ON, ("wait", 400.0), set=HERE, model=True)
    ear("enough for today", *ON, ("wait", 25.0), *say("Hey Ada, scroll down"), NOW, *over("done", "Scrolled down."), ("wait", 26.0), *say("Hey Ada"), ("wait", 26.0), set=dict(day_limit=100, cloud_usage=dict(daily=dict(date="2026-12-27", credits=120))), **dict())
    ear("while something goes on it listens", *ON, *say("Write to Asha"), NOW, *over("asked", "What shall I write?"), ("wait", 200.0), *say("That I am late"), NOW, *over("done", "It is written."), ("wait", 100.0), ("wait", 81.0), set=SARVAM)
    ear("a sentence is not cut in two", *ON, ("wait", 175.0), HEARING, ("wait", 10.0), QUIET, ("wait", 1.0), final("Open my mail"), NOW, set=SARVAM)
    ear("how much costs something", *ON, ("wait", 200.0), *say("Stop."), ("set", "rest_after", 0), ("wait", 0.1), set=SARVAM)

    ear("who listens is changed by voice", ("keep",), *ON, *[step for text in ("Listen on the server", "Listen on this PC again", "Switch to the server", "Switch to Hindi", "Detect my language automatically", "Wait longer", "Keep it") for step in (*say(text), ("wait", 0.5), READY)], set=dict(ear_server="sarvam"), model=True)

    # ---- signs for the ear process
    ear("signs", *ON, ("wait", 0.1), ("asked", "What is the password for the shop?"), ("wait", 0.1), ("asked", "Which one do you mean?"), ("wait", 0.1), ("asked", ""), *say("Go to sleep."), ("wait", 0.1), *say("Wake up."), ("wait", 0.1))

    # ---- its own voice
    talks_aloud = dict(voice_replies=True)
    ear("its own voice in the microphone", *ON, *say("How long is the film"), NOW, *over("done", "The film is about two hours long."), ("wait", 0.5), *say("The film is about two hours long."), ("wait", 0.2), *say("The film is about to ours long open Paint and draw a house"), NOW, ("speaks", False), ("wait", 3.0), *say("The film is about two hours long."), NOW, set=talks_aloud)
    ear("somebody talks into it", *ON, *say("How long is the film"), NOW, *over("done", "The film is about two hours long."), HEARING, partial("The film"), partial("The film is about stop"), QUIET, final("Stop"), ("wait", 1.0), set=talks_aloud)
    ear("a headset", *ON, *[step for n in range(3) for step in (*say("What are you doing?"), HEARING, ("wait", 0.3), partial("Scroll the page"), QUIET, final("Say that again"), ("wait", 0.2))], *say("What are you doing?"), HEARING, set=talks_aloud)
    ear("it answers a question with the words of the question", *ON, *say("Open it"), NOW, *over("asked", "Do you mean Notepad?"), ("speaks", False), ("wait", 0.5), *say("Notepad."), NOW, set=talks_aloud)
    ear("too soon for an answer with the words of the question", *ON, *say("Open it"), NOW, *over("asked", "Do you mean Notepad?"), ("speaks", False), ("wait", 0.15), *say("Notepad."), NOW, set=talks_aloud)
    ear("its own words are no yes", *ON, *say("Send it"), NOW, tell("confirm", id="c1", summary="Send this to Asha Rao"), HEARING, ("wait", 1.0), QUIET, final("Send this to Asha Rao. Shall I?"), NOW, HEARING, QUIET, final("Send this to Asha Rao. Shall I? Yes."), NOW, set=talks_aloud)
    ear("a headset, while it tells something", *ON, *[step for n in range(2) for step in (*say("What are you doing?"), ("speaks", False), ("wait", 0.05), *say(f"And now the page number {n}"), NOW, *over("done", "It is there."), ("speaks", False), ("wait", 1.0))], *say("What are you doing?"), HEARING, QUIET, final("Say that again"), set=talks_aloud)
    ear("read on", *ON, *say("Read it to me"), NOW, *over("done", "The first part tells how the town was built by the river a long time ago. The second part is about the harbour and the ships that came from everywhere. The third part is about the great fire, and how they built the town again. The last part is about the people who live there now, and what they do."), ("speaks", False), ("wait", 1.0), *say("Read on."), ("speaks", False), ("wait", 1.0), *say("Say that again."), set=talks_aloud)

    # ---- the lock screen
    ear("locked for a moment", *ON, ("wait", 0.1), world(desktop="Winlogon"), ("wait", 1.5), world(desktop="Default"), ("wait", 0.1))
    ear("locked", *ON, ("wait", 0.1), world(desktop="Winlogon"), ("wait", 2.5), ("wait", 100.0), world(desktop="Default"), ("wait", 0.1), *say("Open my mail"), NOW)
    ear("windows asks for permission", *ON, ("wait", 0.1), world(desktop="Winlogon", prompted=True), ("wait", 2.5), world(desktop="Default", prompted=False), ("wait", 0.1))
    ear("locked asleep", *ON, *say("Go to sleep."), world(desktop="Winlogon"), ("wait", 10.0), world(desktop="Default"), ("wait", 0.1))

    # ---- only questions
    view = dict(mode="view")
    answer = "answered", dict(answer="A ball of ice and dust.", usage=dict(input=1, output=1))
    ear("only questions, by voice", *ON, *say("What is a comet?"), NOW, answer, NOW, ("wait", 1.0), *say("No, a planet"), NOW, answer, NOW, set=view)
    ear("only questions, one after the other", *ON, *say("What is a comet?"), NOW, *say("What is a planet?"), NOW, NOW, set=view)
    ear("only questions, and stop", *ON, *say("What is a comet?"), NOW, *say("Never mind."), ("wait", 2.0), *say("Pause"), set=view)
    ear("only questions, and nothing private", *ON, *say("My password is marigold"), *say("..."), set=view)
    ear("only questions, and no answer", *ON, *say("What is a comet?"), NOW, ("answered", dict(error="There is no internet at the moment.")), NOW, set=dict(voice_replies=True, **view))

    # ---- the first start
    ear("the first start hears, and sends nothing", ("first", True), ("switch",), NOW, READY, ("wait", 0.1), HEARING, partial("Open Paint and"), QUIET, final("Open Paint and draw a house"), NOW, *say("Speak louder"), ("wait", 0.1), ("first", False), ("wait", 0.1), set=dict(local_direct_tasks=False), spare=True)
