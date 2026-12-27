"""The desk and its plan, by the meaning of the tests of the Python app: test_plan.py, test_hooks.py, test_guard_desk.py and test_merged.py."""

from . import ASK, END, NOW, over, result, talk, tell

TOOK = tell("log", msg="you took over (left button): stopping")
SONG = dict(title="Silver Lines", artist="Tara Quill", source="MSEdge", state="Playing")
VOICE = dict(voice_replies=True)


def asks(summary):
    return tell("confirm", id="c1", summary=summary, reason="", app="Chat")


def talks():
    # ---- what is heard
    talk("nods while a task runs", ("say", "Sort the list for me."), NOW, *[("say", one) for one in ("Mm-hmm.", "MMMM.", "Right.", "Write.", "Uh-huh. Great.", "Okay.", "Yeah, nice.", "Hmm.")], NOW, voice=True)
    talk("a nod answers a question", ("say", "Keep this somewhere for me."), NOW, *over("asked", "Should I put it in Notepad?"), ("say", "Yeah, sure."), NOW, voice=True)
    talk("a typed request joins the running plan", ("type", "Open Paint"), ("type", "Open Calculator"), NOW, *over("done", "Paint is open."), *over("done", "Calculator is open."), ("wait", 1.0))
    talk("opening does not wait until they have finished", ("talks", True), ("say", "Open Paint"), ("say", "Press enter"), NOW, *over("done", "Paint is open."), ("wait", 0.5), ("talks", False), ("wait", 0.2), voice=True)
    talk("an answer while they talk", ("talks", True), ("say", "Put milk on the groceries list"), NOW, ASK, ("model", "click Add #3"), ("wait", 0.2), ("talks", False), ("wait", 0.2), voice=True)
    talk("a task that dies, and the next one", ("say", "Open Paint."), ("end", 1), NOW, ("say", "Open Calculator."), NOW, voice=True)
    talk("names of the app in front of it", ("say", "Freefall, open Paint"), NOW, *over("done", "Paint is open."), ("say", "Hey Ada, open the calculator"), NOW, *over("done", "The calculator is open."), ("say", "Ada"), ("say", "Hey Freefall"), voice=True)
    talk("are you there", ("say", "Are you there?"), ("say", "Say that again"), voice=True)
    for text in ("Sleep.", "Sleep now.", "Go to sleep now, please.", "Okay bye bye, stop listening"):
        talk(f"asleep: {text}", ("say", text), ("wait", 1.0), voice=True)
    talk("requests that sound like a secret", *[step for text in ("Open my bank.", "How do I reset my password?", "Call 98765 43210.") for step in (("say", text), NOW, *over("done", "Fine."))], voice=True)
    talk("questions about the world", *[step for text in ("What do you know about US politics?", "What do you know about my next meeting?", "What do you know about our solar system?") for step in (("say", text), NOW, *over("done", "A lot."))], voice=True)

    # ---- changes on the way
    talk("stop with three things to do", ("say", "Open Paint"), ("say", "Open Calculator"), ("say", "Scroll down"), ("say", "Stop."), ("wait", 0.1), *over("stopped", "Stopped."), ("say", "Open Calculator."), NOW, voice=True)
    talk("the button for stop, and it goes on listening", ("say", "Open Paint"), ("say", "Open Calculator"), ("button", "stop"), ("wait", 0.1), *over("stopped", "Stopped."), voice=True)
    talk("the button in the pill", ("say", "Open Paint"), ("say", "Open Calculator"), ("button", "pill"), ("wait", 0.1), *over("stopped", "Stopped."), voice=True)
    talk("a new command after they took over", ("say", "Open Paint"), ("say", "Open Calculator"), TOOK, *over("stopped", "you took over (left button)"), ("say", "Open Notepad."), NOW, *over("done", "Notepad is open."), voice=True)
    talk("they took over, and go on", ("say", "Open Paint"), ("say", "Open Calculator"), TOOK, *over("stopped", "you took over (left button)"), ("say", "Continue."), NOW, *over("done", "Paint is open."), *over("done", "It is open."), voice=True)
    talk("escape twice with three things to do", ("say", "Open Paint"), ("say", "Open Calculator"), ("say", "Scroll down"), tell("log", msg="Esc twice: stopping"), *over("stopped", "stopped by you"), voice=True)
    talk("what comes after a blocked step is left out", ("say", "Close this window"), ("say", "Open Paint"), NOW, *over("blocked", "I can't do that for you."), ("wait", 1.0), voice=True)
    talk("what comes after a failed task is left out", ("say", "Fill in the form."), ("say", "Press F5"), NOW, *over("failed", "There is no form."), ("wait", 1.0), voice=True)
    talk("after a sign-in the task goes on where it was, and then the next", ("say", "Add Dentist on Friday in that calendar over there"), tell("progress", now="", story=['click "New event": a form'], facts=["Friday"]), ("say", "Open Paint"), *over("asked", "This page wants you to sign in. Do it and say “continue”."), ("say", "Continue."), NOW, *over("done", "It is there."), ("wait", 0.1), voice=True)
    talk("a step of its own before a task that has not acted yet", ("say", "Fill the office list for me."), NOW, ("local", "point", "a click", dict(x=5, y=6)), ("wait", 0.1), *over("stopped", "Stopped."), NOW, *over("done", "Clicked."), NOW, voice=True)
    talk("a step of its own while a task has acted already", ("say", "Fill the office list for me."), NOW, ASK, ("model", "click Add #1"), ("local", "point", "a click", dict(x=5, y=6)), ("wait", 0.1), *over("done", "It is filled."), NOW, *over("done", "Clicked."), voice=True)
    talk("a long story is told whole once", *[step for n in range(3) for step in (("say", f"Look up match {n}"), NOW, *over("done", f"{n}: " + "Rovers v United on 21 January at 1:30 AM, " * 8 + "and the last one on 3 March."))], ("say", "Keep these as well"), NOW, voice=True)
    talk("what was found is old after a while", ("say", "Look one up"), tell("progress", now="", story=["it read"], facts=["Rovers v United, 21 Jan 1:30 AM, cup"], found="the page"), *over("done", "Here it is."), ("wait", 890.0), ("say", "Keep these as well"), NOW, *over("done", "Kept."), ("wait", 901.0), ("say", "And these"), NOW, voice=True)

    # ---- how long it may take
    alive = [step for n in range(62) for step in (tell("progress", now=f"part {n}", story=[f"line {n}"]), ("wait", 59.9))]  # not at the very moment in which it looks
    talk("nothing runs for ever", ("type", "Watch the auction"), NOW, *alive, ("end", 1), NOW)
    for loud in (True, False):
        talk(f"a task that says nothing any more is ended, aloud: {loud}", ("say", "Watch the auction"), NOW, tell("progress", now="I look", story=["it looked"]), ("wait", 127.3), ("end", 1), NOW, voice=True, set=dict(voice_replies=loud))
    talk("a plain command has its own limit", ("type", "Scroll down"), *[step for n in range(6) for step in (tell("route", kind="desktop"), ("wait", 45.0))])

    # ---- music
    took = [("wait", 0.1), *over("stopped", "Stopped."), NOW]
    free = tell("free", summary="An advertisement comes first, then “Midnight Rain”.")
    talk("louder during an advertisement", ("say", "I would like to hear Midnight Rain"), NOW, free, ("say", "Volume up."), *took, ("wait", 1.0), voice=True)
    talk("the next step does not wait for an advertisement", ("say", "I would like to hear Midnight Rain"), NOW, ("say", "Open Notepad"), free, *took, voice=True)
    talk("another step does not wait for an advertisement", ("say", "Play Midnight Rain"), NOW, free, ("say", "Open Notepad"), *took, voice=True)
    talk("a hand on the mouse during an advertisement", ("say", "I would like to hear Midnight Rain"), NOW, free, TOOK, *over("stopped", "You took over."), voice=True)
    talk("escape twice during an advertisement", ("say", "I would like to hear Midnight Rain"), NOW, free, tell("log", msg="Esc twice: stopping"), *over("stopped", "Stopped."), voice=True)
    talk("louder while a plain command runs", ("say", "Open Paint"), NOW, ("say", "Volume up."), NOW, *over("done", "Paint is open."), ("wait", 1.0), voice=True)
    question = "I can't find “Midnight Rain” on this page. Shall I search for it?"
    for answer in ("Yes, please.", "Yes, search for it.", "Search for it.", "Okay, search for it please.", "Open Paint."):
        talk(f"shall i search for it: {answer}", ("say", "Play Midnight Rain on the screen."), NOW, *over("asked", question), ("say", answer), NOW, *over("done", "Playing Midnight Rain."), voice=True)
    for words, state in (("Pause.", "Playing"), ("Continue.", "Paused"), ("Hold on.", "Playing"), ("Resume.", "Paused"), ("Stop.", "Playing"), ("Pause.", "Paused"), ("Stop.", "Paused")):
        talk(f"{words} It is {state.lower()}", ("say", words), NOW, ("wait", 1.0), voice=True, playing=[dict(SONG, state=state)])
    talk("pause is about the work while there is some", ("say", "Sort the list for me."), NOW, ("say", "Pause."), ("wait", 0.1), *over("stopped", "Stopped."), ("say", "Continue."), NOW, ("say", "Stop."), ("wait", 0.1), *over("stopped", "Stopped."), voice=True, playing=[SONG])
    for name, playing in (("one", [SONG]), ("one that is paused", [dict(SONG, state="Paused")]), ("none", []), ("two", [dict(SONG, state="Paused"), dict(SONG, title="Parsley", artist="")])):
        talk(f"what is playing: {name}", ("say", "What is playing?"), NOW, ("wait", 1.0), voice=True, playing=playing)

    # ---- steps of other parts
    talk("a step that nobody waits for", ("local", "point", "click 8", dict(x=5, y=6), "alone"), NOW, *over("failed", "It moved."), NOW, voice=True)
    talk("after stop nobody is told", ("local", "point", "click 7", dict(x=5, y=6)), NOW, ("say", "Stop"), ("wait", 0.1), *over("stopped", "Stopped."), NOW, voice=True)
    talk("several steps one after the other", *[("local", "drag", "a drag", dict(start=dict(x=n, y=2), end=dict(x=3, y=4)), "later") for n in range(3)], NOW, *over("done", ""), *over("done", ""), *over("done", ""), voice=True)
    talk("one of several does not work", *[("local", "drag", "a drag", dict(start=dict(x=n, y=2), end=dict(x=3, y=4)), "later") for n in range(3)], NOW, *over("failed", "It moved."), voice=True)
    talk("it is not done a second time", ("local", "point", "click 7", dict(x=5, y=6)), NOW, *over("done", "Clicked."), ("say", "Do it again."), NOW, voice=True)
    talk("escape twice during a step", ("local", "point", "click 7", dict(x=5, y=6)), NOW, tell("log", msg="Esc twice: stopping"), *over("stopped", "Stopped."), voice=True)
    talk("something came up before a step", ("local", "point", "click 7", dict(x=5, y=6)), ("say", "Open Paint"), NOW, *over("stopped", "Another window came up."), NOW, voice=True)

    # ---- a yes or a no
    for words in ("Yes.", "Okay.", "I'm allowing it.", "Pay it", "No, don't"):
        talk(f"pay now: {words}", ("say", "Pay the bill"), NOW, asks('Click "Pay now"'), ("wait", 1.0), ("say", words), NOW, voice=True)
    talk("talk and nods decide nothing", ("say", "Send it"), NOW, asks("Send this to Asha"), ("wait", 1.0), ("say", "Mm-hmm."), ("say", "The kettle is on."), ("say", "Hello?"), NOW, voice=True)
    for summary, words in (
        ("Replace the file “photo list” with this one", "Yes, replace it."),
        ("Another event is at that time. Keep both", "Yes, keep both."),
        ("Save your changes to this letter", "Yes, save it."),
        ("Close this window", "Yes, close it."),
        ("Move “notes” to the folder Archive", "Yes, move it."),
        ("Send this to Asha", "Yes, close it."),
        ("Close this window without saving", "Yes, keep it."),
        ("Replace the file “photo list”", "Keep both."),
        ("Send this to Asha", "Save it."),
        ("Close this window", "Close it."),
        ("Replace the file “photo list”", "Yes, save it as ideas."),
        ("Empty the Recycle Bin", "Yes, empty it"),
        ("Restart the computer", "Restart it"),
    ):
        talk(f"{summary}: {words}", ("say", "Do it for me"), NOW, asks(summary), ("wait", 1.0), ("say", words), NOW, voice=True)
    talk("the buttons, and somebody types", ("type", "Send it"), NOW, asks("Send this to Asha"), ("wait", 1.0), ("field", "Yes"), ("button", "yes"), NOW, *over("done", "It is sent."), ("wait", 1.0))

    # ---- questions of the app itself
    forget = "Forget everything about you. Shall I?"
    for answer, act in (("Yes.", ""), ("No.", ""), ("Yes.", "delete"), ("Yes, delete them.", "delete"), ("Stop.", ""), ("Hm", ""), ("What?", ""), ("Send it", "delete"), ("Open Paint and draw a house", "delete")):
        talk(f"its own question: {answer} {act}", ("asks", forget, act), ("wait", 1.0), ("say", answer), NOW, voice=True)
    talk("a plain yes is enough for restarting", ("asks", "Restarting closes everything. Shall I restart the computer?", "deaf"), ("say", "Yes."), voice=True)
    talk("another request ends a strong question", ("asks", "Shut down the computer. Shall I?", "deaf"), ("say", "Turn up the volume."), ("wait", 1.0), voice=True)
    talk("its own question is asked again and ends by itself", ("asks", "I could restart. Shall I?"), ("wait", 61.0), ("wait", 10.0), ("wait", 100.0), ("wait", 135.0), ("say", "Yes, restart."), voice=True, set=VOICE)
    talk("a yes that comes too late", ("asks", "I could restart. Shall I?", "deaf"), ("wait", 299.0), ("talks", True), ("wait", 3.0), ("say", "Yes, restart."), voice=True)
    talk("its own question by the buttons", ("asks", "I could restart. Shall I?"), ("button", "no"), ("asks", "I could restart. Shall I?"), ("button", "yes"), ("wait", 1.0))
    talk("with company a question is only shown", ("asks", "Forget the login of Asha? Shall I?"), ("wait", 1.0), ("say", "Stop"), voice=True, set=dict(VOICE, quiet=True))
    talk("with company only harmless words are spoken", ("tells", "Your doctor is Dr. Rao."), ("say", "Open my mail"), NOW, *over("done", "The first one is from your doctor, about the results of the test."), voice=True, set=dict(VOICE, quiet=True))
    talk("a question of a task is asked again once", ("say", "Close this"), NOW, *over("asked", "Which Asha do you mean?", routed="clarify"), ("wait", 61.0), ("wait", 61.0), ("wait", 61.0), voice=True, set=VOICE)
    talk("a warning is spoken when nothing better comes", ("note", "The disk is full.", "warn"), ("wait", 1.0), ("note", "The disk is full.", "err", False), ("wait", 1.0), ("note", "Only for the log.", "info"), ("wait", 1.0), voice=True, set=VOICE)
    talk("a warning, and a better sentence right after it", ("note", "The disk is full.", "warn"), ("wait", 0.3), ("tells", "I could not save that, the disk is full."), ("wait", 1.0), voice=True, set=VOICE)

    # ---- the computer itself
    talk("shutting down needs a yes", ("say", "Shut down the computer."), NOW, ("say", "Yes."), NOW, voice=True)
    for text in ("Restart the computer.", "Turn off the Wi-Fi.", "Log me out of Windows."):
        talk(f"a no leaves it as it is: {text}", ("say", text), NOW, ("say", "No."), NOW, voice=True)

    # ---- windows that nobody may touch
    closed = dict(front=dict(title="Setup", exe="setup.exe", elevated=True), voice=True)
    for text in ("Scroll down.", "Press Enter."):
        talk(f"a window of the administrator: {text}", ("say", text), NOW, ("wait", 1.0), **closed)
    for text in ("Switch to Notepad.", "Show the desktop.", "Minimize this window.", "Open Paint.", "What is written there?"):
        talk(f"away from a window of the administrator: {text}", ("say", text), NOW, *over("done", "Done."), **closed)
    talk("no step in a window of the administrator", ("local", "point", "click 7", dict(x=5, y=6)), NOW, ("wait", 1.0), **closed)
    talk("no step there while a task waits for an answer", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("local", "point", "click 7", dict(x=5, y=6), "alone"), NOW, ("wait", 1.0), **closed)
    page = dict(front=dict(title="Sign in - Example", exe="msedge.exe", cls="Chrome_WidgetWin_1"), voice=True)
    for text in ("Scroll down.", "Go back.", "Close this tab.", "Tell me what is written on this page here."):
        talk(f"on a page for signing in: {text}", ("say", text), NOW, *over("done", "Done."), **page)
    talk("a step on a page for signing in", ("local", "point", "click 7", dict(x=5, y=6)), NOW, *over("done", "Clicked."), **page)
    question = "Notepad asks: Do you want to save changes to a.txt? Say “Save”, “Don't save” or “leave it open”."
    for answer in ("Save it.", "Don't save.", "Leave it open.", "What does it say?", "Open Paint"):
        talk(f"the question of an app: {answer}", ("say", "Close this window."), NOW, *over("asked", question), ("say", answer), NOW, *over("done", "It is closed."), voice=True)

    # ---- in every state everything can be stopped
    for name, *steps in (
        ("asleep", ("say", "Go to sleep.")),
        ("in the mode that only answers", ("say", "View mode.")),
        ("while it asks for a yes", ("say", "Send that letter to Asha now."), NOW, asks("Send this to Asha")),
        ("while a task waits for an answer", ("say", "Send that letter to Asha now."), NOW, *over("asked", "Which letter?")),
        ("while the app itself asks", ("asks", forget)),
        ("while nothing runs",),
    ):
        talk(f"emergency stop {name}", *steps, ("say", "Emergency stop!"), ("wait", 1.0), voice=True)
        talk(f"the shortcut for everything {name}", *steps, ("shortcut", 3), ("wait", 1.0), voice=True)

    # ---- the black field
    talk("typed into the field", ("shortcut", 2), ("wait", 1.0), ("field", "Open my mail"), NOW, *over("asked", "Which one?"), ("wait", 1.0), ("field", "The first"), NOW, *over("done", "It is open."), ("wait", 1.0))
    talk("no answer is an answer too", ("field", "Open my mail"), NOW, *over("asked", "Which one?"), ("wait", 1.0), ("escape",), ("wait", 1.0))
    talk("no answer to a question that no task waits for", ("field", "Close this"), NOW, *over("asked", "Close what?", routed="clarify"), ("wait", 1.0), ("escape",), ("wait", 1.0), ("field", "Close this"), NOW)
    talk("they click somewhere else", ("shortcut", 2), ("wait", 1.0), ("elsewhere",), ("wait", 0.1), ("wait", 0.1), ("shortcut", 2), ("shortcut", 2), ("wait", 1.0))
    talk("the key that clears the screen", ("say", "Draw a circle"), NOW, tell("ink", name="a", kind="circle", x=400, y=300, radius=60), *over("done", "", drawn=True), ("esc",), ("say", "Clear the screen"), NOW, voice=True)
    talk("the key while it asks for a yes", ("say", "Send it"), NOW, asks("Send this to Asha"), ("wait", 1.0), ("esc",), NOW, voice=True)

    # ---- what the user takes back meanwhile
    talk("it may not be done any more", ("say", "Open Paint"), ("say", "Open my mail"), ("set", "local_direct_tasks", False), *over("done", "Paint is open."), ("wait", 1.0), ("say", "Yes"), ("wait", 1.0), voice=True)
    talk("private from now on", ("type", "Open Paint"), ("type", "Open my mail"), ("set", "private", True), *over("done", "Paint is open."), ("wait", 1.0), ("button", "no"), ("wait", 1.0))
    talk("a yes to a change of the settings, and one to a task", ("say", "Speak slower"), ("say", "Colour the sky for me"), NOW, *over("asked", "Shall I use the blue one?"), ("say", "Yes."), NOW, ("say", "Keep it"), voice=True)
