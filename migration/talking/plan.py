"""What the plan does: one task, several, questions, a yes, stop, wait, music, and what a task process tells."""

from . import ASK, END, NOW, over, result, talk, tell


def talks():
    # ---- one task
    talk("typed, and done", ("type", "Write a note about the lunch"), tell("start"), tell("progress", now="I open Notepad", story=["open Notepad: it is in front"], facts=[]), ("wait", 2.0), *over("done", "The note is there."), ("wait", 8.0))
    talk("said, and done", ("say", "Write a note about the lunch"), NOW, *over("done", "The note is there.", heard=0), ("wait", 8.0), voice=True)
    talk("nothing is said", ("say", "  "), ("say", "Hm."), ("say", "Please"), voice=True)
    talk("a task that was only seen", ("type", "Draw a circle around it"), NOW, *over("done", "", drawn=True), ("wait", 2.0))
    talk("a task that is not sure", ("type", "Send it"), NOW, *over("unverified", "I pressed Send, but I could not see the result."), ("wait", 2.0))
    talk("a task without a word about the end", ("type", "Send it"), NOW, *over("unverified", ""), ("wait", 2.0))
    talk("a task that fails", ("type", "Open the vault"), NOW, *over("failed", "I could not open that."), ("wait", 2.0), ("say", "Try again"), NOW)
    talk("a task that is blocked", ("say", "Open the vault"), NOW, *over("blocked", "This window guards passwords."), ("wait", 2.0), voice=True)
    talk("a task with an error", ("type", "Open it"), NOW, *over("error", "I could not verify the target."), ("wait", 2.0))
    talk("a task that dies", ("type", "Open it"), NOW, ("end", 1), NOW, ("wait", 2.0))
    talk("a task that dies with somebody listening", ("say", "Open it"), NOW, ("end", 1), NOW, ("wait", 2.0), voice=True)
    talk("a task that asks, and gets its answer", ("type", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("wait", 3.0), ("type", "That I am late"), NOW, *over("done", "It is written."), ("wait", 1.0))
    talk("a task that asks by voice", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("wait", 65.0), ("wait", 65.0), ("say", "That I am late"), NOW, *over("done", "It is written."), ("wait", 1.0), voice=True, set=dict(voice_replies=True))
    talk("a question that gets too old", ("type", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("wait", 601.0), ("type", "That I am late"), NOW, ("type", "That I am late"), NOW)
    talk("a yes that may come later", ("say", "Write to Asha"), NOW, *over("asked", "Shall I write to Asha Rao or to Asha Iyer?"), ("say", "yes"), NOW, voice=True)
    talk("a question that is not answered", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("say", "stop"), NOW, ("say", "Open my mail"), NOW, voice=True)
    talk("numbers in the answer", ("say", "How long is the film?"), NOW, *over("done", "It takes 142 minutes."), voice=True)
    talk("a number that they said themselves", ("say", "Set the timer to 25 minutes please"), NOW, *over("done", "The timer is set to 25 minutes."), voice=True)
    talk("an answer that is to be said", ("say", "Open the first one"), NOW, *over("done", "It says that it is closed today.", say=True), voice=True)
    talk("not for the app", ("say", "Mum, dinner is ready"), NOW, *over("done", "", none=True), ("wait", 3.0), voice=True)
    talk("not for the app, again and again", *[step for n in range(7) for step in (("say", f"Blah blah number {n} of it"), NOW, *((over("done", "", none=True)) if n < 4 else ()))], ("say", "Open the door"), NOW, voice=True)
    talk("half a sentence", ("say", "Write to Asha that"), NOW, *over("done", "", more=True), ("wait", 3.0), ("say", "I am late"), NOW, *over("done", "It is written."), voice=True)
    talk("half a sentence, and nothing comes", ("say", "Write to Asha that"), NOW, *over("done", "", more=True), ("wait", 30.0), ("say", "Open my mail"), NOW, voice=True)
    talk("half a sentence, and nobody listens", ("type", "Write to Asha that"), NOW, *over("done", "", more=True), ("wait", 30.0))

    # ---- several things
    talk("one after the other", ("type", "Open Paint"), ("type", "Open my mail"), NOW, *over("done", "Paint is open."), *over("done", "Your mail is open."), ("wait", 3.0))
    talk("said while a task runs", ("say", "Open my mail"), NOW, ("say", "And then the first one"), NOW, *over("done", "The first mail is open.", heard=1), ("wait", 1.0), voice=True)
    talk("said in the moment in which it ends", ("say", "Open my mail"), NOW, ("say", "And then the first one"), *over("done", "Your mail is open.", heard=0), ("wait", 1.0), voice=True)
    talk("louder while a task runs", ("say", "Open my mail"), NOW, ("say", "Louder"), NOW, ("say", "Pause the music"), NOW, *over("done", "Your mail is open."), voice=True, playing=[dict(source="Edge", state="Playing", title="Silver Lines", artist="")])
    talk("plain commands", ("say", "Volume up"), NOW, ("wait", 3.0), ("say", "Mute"), NOW, ("wait", 3.0), ("say", "Press control c"), NOW, *over("done", "Pressed Ctrl+C."), ("wait", 3.0), ("say", "Scroll down"), NOW, *over("done", "Scrolled down."), ("wait", 3.0), voice=True)
    talk("a plain command that does not work", ("say", "Scroll down"), NOW, *over("failed", "Nothing here can be scrolled."), NOW, *over("done", "I have pressed page down."), ("wait", 1.0), voice=True)
    talk("a key that does not work", ("type", "press enter"), NOW, *over("failed", "No window is in front."), NOW, *over("failed", "I cannot do that."), ("wait", 1.0))
    talk("a plain command that is blocked", ("say", "Scroll down"), NOW, *over("blocked", "This window guards passwords."), ("wait", 1.0), voice=True)
    talk("a stray word", ("say", "Close this"), NOW, *over("asked", "What would you like me to do?", routed="clarify"), ("wait", 1.0), ("say", "open my mail"), NOW, voice=True)
    talk("several with this name", ("say", "Click Reply"), NOW, *over("many", "I see “Reply” 2 times. Which one do you mean?", rows=[dict(title="Reply", kind=50005, rect=[1, 2, 3, 4])]), ("wait", 1.0), voice=True, rows=[dict(title="Reply", kind=50005, rect=[40, 140, 100, 30], enabled=True, selected=False)])

    # ---- a name on the screen
    save = dict(title="Save", kind=50000, rect=[40, 140, 100, 30], enabled=True, selected=False)
    talk("a name that is there once", ("say", "Click Save"), NOW, *over("done", "Clicked Save."), ("wait", 1.0), voice=True, rows=[save])
    talk("a name that is there twice", ("say", "Click Save"), NOW, *over("done", "I have clicked the lower one."), voice=True, rows=[save, dict(save, rect=[40, 240, 100, 30])])
    talk("a name that is not there", ("type", "click Archive"), NOW, *over("done", "ok"), rows=[save])
    talk("more words while it looks for a name", ("say", "Click Save"), ("say", "the lower one"), NOW, NOW, voice=True, rows=[save])
    talk("a name that did not work", ("say", "Click Save"), NOW, *over("unverified", "I clicked Save, but nothing changed."), ("wait", 1.0), voice=True, rows=[save])

    # ---- stop, wait, go on
    talk("stop while it runs", ("say", "Open my mail"), NOW, ("say", "Stop"), NOW, ("wait", 0.2), *over("stopped", "Stopped."), ("wait", 3.0), voice=True)
    talk("stop, and it does not end by itself", ("say", "Open my mail"), NOW, ("say", "Stop"), ("wait", 1.4), ("wait", 0.2), ("end", 1), ("wait", 1.0), voice=True)
    talk("the button for stop", ("type", "Open my mail"), NOW, ("button", "stop"), ("wait", 0.2), *over("stopped", "Stopped."), ("wait", 10.0))
    talk("the emergency stop", ("type", "Open my mail"), NOW, ("button", "emergency"), ("wait", 0.2), ("wait", 0.3), ("end", 1), ("wait", 3.0), ("type", "Open my mail"), NOW)
    talk("the emergency stop by voice", ("say", "Open my mail"), NOW, ("say", "Emergency stop"), ("wait", 0.5), ("end", 1), ("wait", 3.0), voice=True)
    talk("what comes after a stop does not count", ("type", "Open my mail"), NOW, ("button", "stop"), tell("progress", now="late", story=["late"]), tell("confirm", id="c1", summary="Send it"), ("type", "Open the notes"), NOW, *over("done", "too late"), NOW)
    talk("top is stop", ("say", "Open my mail"), NOW, ("say", "Top"), NOW, voice=True)
    talk("wait, and go on", ("say", "Open my mail"), NOW, ("say", "Wait"), ("wait", 0.1), *over("stopped", "Stopped."), ("wait", 3.0), ("say", "Continue"), NOW, *over("done", "Your mail is open."), voice=True)
    talk("wait, and something else", ("say", "Open my mail"), NOW, tell("progress", now="", story=["open the browser"], facts=["x"]), ("say", "Hold on"), ("wait", 0.1), *over("stopped", "Stopped."), ("say", "No, the other one"), NOW, voice=True)
    talk("wait while nothing runs", ("say", "Wait"), NOW, ("say", "Go on"), NOW, voice=True)
    talk("wait with two things to do", ("say", "Open Paint"), ("say", "Open the calculator"), ("say", "Wait"), *over("done", "Paint is open."), ("wait", 2.0), ("say", "Continue"), NOW, *over("done", "The calculator is open."), voice=True)
    talk("a new plain command instead of what waits", ("say", "Open Paint"), ("say", "Open the calculator"), ("say", "Wait"), *over("done", "Paint is open."), ("say", "Scroll down"), NOW, voice=True)
    talk("skip", ("say", "Open Paint"), ("say", "Open the calculator"), ("say", "Skip this"), ("wait", 0.1), *over("stopped", "Stopped."), *over("done", "The calculator is open."), voice=True)
    talk("skip an advertisement", ("say", "Play the film"), NOW, ("say", "Skip this"), NOW, voice=True)
    talk("quiet", ("say", "Quiet"), ("say", "Open my mail"), NOW, ("say", "Be quiet"), NOW, voice=True)
    talk("again after it was done", ("say", "Scroll down"), NOW, *over("done", "Scrolled down."), ("say", "Again"), NOW, *over("done", "Scrolled down."), voice=True)
    talk("again after a task", ("say", "Open my mail"), NOW, *over("done", "Your mail is open."), ("say", "Do it again"), NOW, voice=True)
    talk("again with nothing before", ("say", "Again"), NOW, voice=True)
    talk("a nod", ("say", "Okay"), ("say", "Thank you"), NOW, voice=True)

    # ---- the hand of the user
    took = tell("log", msg="you took over (mouse down): stopping")
    talk("they take over", ("say", "Open my mail"), NOW, took, *over("stopped", "Stopped."), ("wait", 2.0), ("say", "Continue"), NOW, voice=True)
    talk("they take over, and nobody listens", ("type", "Open my mail"), NOW, took, *over("stopped", "Stopped."), ("wait", 2.0), ("type", "Open my mail"), NOW)
    talk("escape twice", ("say", "Open my mail"), ("say", "Volume up"), tell("log", msg="Esc twice: stopping"), *over("stopped", "Stopped."), ("wait", 2.0), voice=True)
    talk("it stopped by itself", ("say", "Open my mail"), NOW, *over("stopped", "Stopped."), ("wait", 2.0), voice=True)
    talk("it stopped by itself after it did something", ("say", "Open my mail"), NOW, *over("stopped", "Stopped.", actions=3), ("wait", 2.0), voice=True)

    # ---- yes or no
    confirm = tell("confirm", id="c1", summary="Send this to Asha Rao? It goes to Asha Rao.", reason="it cannot be taken back", app="whatsapp")
    for title, *steps in (
        ("yes", ("wait", 1.0), ("say", "Yes")),
        ("yes, too early", ("say", "Yes"), ("wait", 1.0), ("say", "Yes")),
        ("no", ("wait", 1.0), ("say", "No")),
        ("send it", ("wait", 1.0), ("say", "Yes, send it")),
        ("delete it", ("wait", 1.0), ("say", "Delete it")),
        ("wait", ("wait", 1.0), ("say", "Hold on"), ("say", "Okay")),
        ("no, to somebody else", ("wait", 1.0), ("say", "No, to Priya")),
        ("yes, but later", ("wait", 1.0), ("say", "Yes but later")),
        ("no problem", ("wait", 1.0), ("say", "No problem")),
        ("what", ("wait", 1.0), ("say", "What did you say")),
        ("another one", ("wait", 1.0), ("say", "the one from work")),
        ("the same one", ("wait", 1.0), ("say", "to Asha Rao")),
        ("something unclear", ("wait", 1.0), ("say", "purple elephants")),
        ("something else", ("wait", 1.0), ("say", "Open the calculator and add these numbers for me please")),
        ("stop", ("wait", 1.0), ("say", "Stop")),
        ("silence", ("wait", 70.0), ("wait", 240.0)),
        ("the button for yes", ("wait", 1.0), ("button", "yes")),
        ("the button for no", ("wait", 1.0), ("button", "no")),
        ("escape", ("wait", 1.0), ("button", "escape")),
        ("another question", ("wait", 1.0), tell("confirm", id="c2", summary="Delete the file?")),
    ):
        talk(f"it asks for a yes: {title}", ("say", "Send it"), NOW, confirm, *steps, NOW, voice=True)
    talk("it asks for a yes, and nobody listens", ("type", "Send it"), NOW, confirm, ("wait", 1.0), ("button", "yes"), NOW, *over("done", "It is sent."))
    talk("it asks for a yes asleep", ("say", "Send it"), NOW, ("sleeps", True), confirm, ("wait", 70.0), voice=True, set=dict(voice_replies=True))
    talk("it asks without words", ("type", "Send it"), NOW, tell("confirm", id="c1", summary=""), ("wait", 301.0))

    # ---- questions to the AI
    talk("an answer of the ai", ("type", "Open my mail"), NOW, ASK, ("wait", 0.5), ("model", "click Mail #1"), NOW)
    talk("no answer of the ai", ("type", "Open my mail"), NOW, ASK, ("model", dict(error="There is no internet at the moment.", code="network")), NOW)
    talk("an answer after a stop", ("type", "Open my mail"), NOW, ASK, ("button", "stop"), ("model", "click Mail #1"), NOW)
    talk("something first, before it did anything", ("say", "Open my mail"), NOW, ("listens", True), ("say", "stop"), ("say", "Open my mail"), NOW, voice=True)
    talk("a page that wants an account", ("say", "Open my mail"), NOW, tell("progress", now="", story=["open mail"], facts=[], found="a", silent=[], links=[]), *over("asked", "This page wants you to sign in. Say “continue” when you have."), ("say", "Continue"), NOW, voice=True)
    talk("an advertisement comes first", ("say", "Play the film"), NOW, tell("free", summary="An advertisement comes first, then “The film”."), ("say", "Open my mail"), ("wait", 0.1), *over("stopped", "Stopped."), NOW, voice=True)
    talk("an advertisement, and the end", ("say", "Play the film"), NOW, tell("free", summary="An advertisement comes first."), *over("stopped", "Stopped."), NOW, voice=True)
    talk("pause during an advertisement", ("say", "Play the film"), NOW, tell("free", summary="An advertisement comes first."), ("say", "Pause"), NOW, voice=True, playing=[dict(source="Edge", state="Playing", title="Buy shoes", artist="")])

    # ---- the player
    song = [dict(source="Edge", state="Playing", title="Silver Lines", artist="")]
    paused = [dict(song[0], state="Paused")]
    talk("pause the music", ("say", "Pause"), NOW, ("wait", 1.0), voice=True, playing=song)
    talk("pause, and nothing plays", ("say", "Pause"), NOW, ("wait", 1.0), voice=True)
    talk("stop the music", ("say", "Stop"), NOW, ("wait", 1.0), voice=True, playing=song)
    talk("stop, and nothing plays", ("say", "Stop"), NOW, ("wait", 1.0), voice=True)
    talk("go on with the music", ("say", "Continue"), NOW, ("wait", 1.0), voice=True, playing=paused)
    talk("go on, and nothing is paused", ("say", "Continue"), NOW, ("wait", 1.0), voice=True)
    talk("what is playing", ("say", "What is playing?"), NOW, ("wait", 1.0), voice=True, playing=song)
    talk("next song", ("say", "Next song"), NOW, ("wait", 1.0), voice=True, playing=song)
    talk("next song, and nothing plays", ("say", "Next song"), NOW, ("wait", 1.0), voice=True)
    talk("play the video, and none is there", ("say", "Play the video"), NOW, ("wait", 1.0), voice=True)
    talk("resume the video, and none is there", ("say", "Resume the video"), NOW, ("wait", 1.0), voice=True)
    talk("a sound that is a number", ("type", "set the volume to 30"), NOW, ("wait", 1.0))

    # ---- what the task tells beside
    talk("what a task tells", ("say", "Read it to me"), NOW, tell("told", text="It is about a town."), tell("noted", text="likes tea"), ("wait", 1.0), tell("noted", text="x" * 80), ("wait", 4.0), tell("heeded", ok=False), tell("heeded", ok=True), voice=True)
    talk("a language from now on", ("say", "Write to him in Tamil from now on"), NOW, tell("style", key="answers_in", value="ta"), ("wait", 6.0), tell("style", key="types_in", value=""), tell("style", key="types_in", value="klingon"), voice=True)
    talk("how far it is", ("say", "Find the shoes"), NOW, *[step for n in range(3) for step in (tell("progress", now=f"part {n}", story=[f"line {k}" for k in range(n + 1)], facts=["a fact"] * n, found="b" * n), ("wait", 13.0))], ("wait", 30.0), *over("done", "They are in the cart."), ("say", "And the socks"), NOW, voice=True, set=dict(voice_replies=True))
    talk("nothing is told for a long time", ("say", "Find the shoes"), ("wait", 26.0), ("wait", 26.0), ("wait", 70.0), ("wait", 10.0), voice=True, set=dict(voice_replies=True))
    talk("it is silent for too long", ("type", "Find the shoes"), ("wait", 119.0), ("wait", 7.0), ("end", 1), NOW)
    talk("a plain command that takes too long", ("type", "Scroll down"), ("wait", 248.0), ("wait", 8.0), ("end", 1), NOW, NOW)
    talk("a question to the user may stand", ("type", "Send it"), NOW, confirm, ("wait", 200.0), tell("progress", now="", story=[]), ("wait", 100.0))

    # ---- the head start
    talk("opened while they speak", ("begin", "open YouTube and", False, False), ("begin", "open YouTube and play", False, False), ("say", "Open YouTube and play something"), NOW, voice=True, spare=True)
    talk("nothing to open", ("begin", "write a note", False, False), ("begin", "open the thing", False, False), voice=True, spare=True)
    talk("no process waits", ("begin", "open YouTube and", False, False), voice=True)
    talk("opened from the field", ("type", "Open YouTube and play something"), NOW, spare=True)
    talk("no head start", ("begin", "open YouTube and", False, False), voice=True, spare=True, set=dict(head_start=False))
    talk("held still while they speak", ("heed", True), ("say", "Open my mail"), NOW, ("heed", True), ("heed", True, True), ("heed", False), voice=True)
    talk("a key waits until they have finished", ("talks", True), ("say", "Press enter"), ("wait", 1.0), ("talks", False), ("wait", 0.2), voice=True)
    talk("a key does not wait for ever", ("talks", True), ("say", "Press enter"), ("wait", 5.0), voice=True)
    talk("a task does not wait", ("talks", True), ("say", "Open my mail"), NOW, voice=True)

    # ---- steps of other parts of the app
    talk("a step that somebody asked for", ("local", "point", "a click", dict(x=5, y=6, hwnd=42)), NOW, *over("done", "Clicked."), NOW, voice=True)
    talk("a step that did not work", ("local", "point", "a click", dict(x=5, y=6)), NOW, *over("failed", "Something else is there now."), NOW, voice=True)
    talk("a step with something to say", ("local", "drag", "a drag", dict(start=dict(x=1, y=2), end=dict(x=3, y=4))), NOW, *over("done", "I dragged it, but it is still there.", say=True), NOW, voice=True)
    talk("they take over a step", ("local", "roll", "scrolling", dict(way="down", x=1, y=2)), NOW, took, *over("stopped", "Stopped."), NOW, voice=True)
    talk("a step while a task waits for an answer", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), ("local", "point", "a click", dict(x=5, y=6)), NOW, *over("done", "Clicked."), ("say", "That I am late"), NOW, voice=True)

    # ---- the mode that only answers questions, and what is missing
    view = dict(mode="view")
    talk("only questions", ("type", "What is a comet?"), NOW, ("answered", dict(answer="A ball of ice and dust.", usage=dict(input=5, output=9))), ("wait", 2.0), set=view)
    talk("only questions, and no answer", ("type", "What is a comet?"), NOW, ("answered", dict(error="There is no internet at the moment.")), ("wait", 2.0), set=view)
    talk("only questions, and stop", ("type", "What is a comet?"), NOW, ("button", "stop"), NOW, ("wait", 2.0), set=view)
    talk("another mode in between", ("type", "Open my mail"), NOW, ("set", "mode", "view"), ("wait", 0.1), *over("stopped", "Stopped."), ("type", "What is a comet?"), NOW)
    talk("no model is chosen", ("type", "Open my mail"), NOW, set=dict(cloud_models={}))
    talk("a secret by mistake", ("type", "my password is marigold"), NOW)
    talk("too much text", ("type", "x " * 2100), NOW)
    talk("clear the screen", ("say", "Draw a circle"), NOW, tell("ink", name="a", kind="circle", x=400, y=300, radius=60), *over("done", "", drawn=True), ("say", "Clear the screen"), NOW, ("say", "Clear the screen"), NOW, voice=True)
    talk("ask first, and pictures", ("type", "Open my mail"), NOW, set=dict(ask_first=True, picture_always=True, pointer_speed="slow", learn=False, tone="short", answers_in="ta", types_in="en"))
    talk("what did you do", ("say", "Open my mail"), NOW, ("say", "What are you doing?"), tell("progress", now="I look at the list", story=[]), ("say", "What are you doing?"), *over("done", "Your mail is open."), ("say", "What did you do?"), voice=True)
    talk("sleep now, and other words for the app", ("say", "What did you hear?"), ("say", "Help"), ("say", "What did you hear?"), ("say", "Hello there my friend"), NOW, *over("done", "Hi."), ("say", "What did you hear?"), ("say", "Say that again"), voice=True)
