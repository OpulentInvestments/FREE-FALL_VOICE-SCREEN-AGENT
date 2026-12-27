"""Writing by voice: “type …”, dictation, words that are written while they are still said, corrections, spelling, and what goes wrong with all of that.

The writing half of the Python app works for real here, in the small editor of its tests. `XENODE_MANY=90 XENODE_SEED=5` makes only talks that are
thrown together by chance, others than the few that are kept. `XENODE_ALONE=1` leaves out who takes letters and passwords before the plan does.
"""

import os
import random

from . import NOW, over, talk, tell

WORK = ("work",)
KEPT = ("Meier", "Mayr", "Asha")
MARKS = "abcdef0123456789"


def write(title, *steps, text="", kind="field", words=KEPT, voice=True, **more):
    shape = more.pop("editor", {})
    talk(title, *steps, writer=True, editor=dict(text=text, kind=kind, **shape), words=list(words), voice=voice, **more)


def tells(*phrases):
    """Each phrase is said, and the task process does what comes of it."""
    return [step for phrase in phrases for step in (("say", phrase), NOW, WORK, NOW, WORK, NOW)]


def live(*parts, final=None, work=True):
    """A phrase that is heard bit by bit. "|" at the end: they pause. The last one is the whole phrase."""
    parts, final = (parts, final) if final is not None else (parts[:-1], parts[-1])
    steps = [step for part in parts for step in (("partial", part.rstrip("|"), part.endswith("|")), NOW)]
    return [*steps, ("say", final), ("settle",), *((NOW, WORK, NOW, WORK, NOW) if work else ())]


def editor(**what):
    return "editor", what


def fails(reason, summary, **more):
    return "work", dict(status="failed", reason=reason, summary=summary, **more)


NO_FIELD = fails("no_field", "The cursor is not in a text field. Say “click” and its name.")
SECRET = fails("secret", "That is a password field. Say “my password is” and the password, and I write it there.")
ONE_LINE = fails("one_line", "This field has only one line.")
UNSURE = "work", dict(status="unverified", summary="I wrote it, but I could not check it. Please have a look.")


def talks():
    many = int(os.environ.get("XENODE_MANY", "0"))
    if not many:
        typing()
        writing()
        live_words()
        correcting()
    dice = random.Random(int(os.environ.get("XENODE_SEED", "27")))
    for n in range(many or 45):
        by_chance(dice, n)


def typing():
    write("type writes and starts nothing", *tells("Type open settings."))
    write("typed: type writes", ("type", "type hello Asha"), NOW, WORK, NOW, ("type", "scratch that"), NOW, WORK, NOW, voice=False)
    for text in ("Write this into my note.", "Please write this down.", "Take this down in the message box", "Write this into my note: buy milk.", "Write a letter to Asha.", "Write this week's plan into my note", "Put this in"):
        write(f"write this into a field: {text}", *tells(text, "Buy milk."), ("say", "Stop."), NOW, finds=True)
    write("write this into a field that is not there", *tells("Write this into my note.", "Buy milk."), kind="none")
    for text in ("Type a letter to my landlord about the heating.", "Type hello and press enter.", "Type my password.", "Type it", "Type in the search box", "Can you type out good morning"):
        write(f"type, or a task: {text}", *tells(text))
    write("type, and there is no field", *tells("Type hello."), kind="none")
    write("type, and the field is found", *tells("Type hello."), kind="none", finds=True)
    write("type into a field for passwords", *tells("Type hello."), kind="secret")
    write("type a line more into one line", *tells("Type new line", "Type hello"), editor=dict(lines=False))
    for text in ("Undo that.", "Delete that.", "Correct that.", "Scroll down.", "Write a poem.", "Seven.", "Yes.", "Dictate", "Select all.", "Redo.", "Spell that."):
        write(f"left to the others: {text}", *tells(text))
    write("something that is no text is selected", *tells("Select Germany.", "Select France."), text="I live in France")
    write("something else is corrected", *tells("Correct the time of the meeting", "Delete the word sugar", "Replace the lamp with a chair"), text="Nothing of that")
    write("a paused task does not go on by itself", ("say", "Open my mail"), NOW, ("say", "Wait"), *over("stopped", "Stopped."), *tells("Type hello.", "Start dictation.", "Write this down", "Continue."))
    write("quotation marks of the ear", *tells("Type “hello there”.", "Type, \"good morning\".", "Type “one” and “two”."))
    write("after it was typed", *tells("Type hello there.", "Correct that.", "Type good morning."), text="Dear Asha,")
    write("and long after it", *tells("Type hello there."), ("wait", 130.0), *tells("Correct that."), text="Dear Asha,")
    write("while a task is at work", ("say", "Open my mail"), NOW, ("say", "Type hello there"), NOW, *over("done", "Your mail is open."), WORK, NOW)
    write("in another language", *tells("dictation start பண்ணு", "எனக்கு நேரம் இல்லை", "dictation stop பண்ணு", "undo பண்ணு"), text="Hi. ")
    write("nobody may work", ("set", "mode", "view"), *tells("Start dictation.", "Start dictation. Hello there"), ("type", "Type hello"), NOW, ("type", "Write this down"), NOW)
    write("nobody may work any more", *tells("Start dictation."), ("set", "mode", "view"), ("type", "Hello there"), NOW)


def writing():
    start = tells("Start dictation.")
    write("everything is written", *start, *tells("Dear Asha comma new line", "Open the settings and send it.", "What are you doing?", "Help.", "Yes.", "Stop dictation."), ("wait", 4.0))
    write("dictated words reach nobody", *start, *tells("My marker is four seven one one.", "Replace marker with beacon.", "Correct nowhere marker.", "Stop dictation.", "How are you today my friend?"), ("wait", 1.0))
    write("begin, words and end in one breath", *tells("Start dictation. I am late today.", "See you tomorrow. Stop dictation."))
    write("phrases that come fast are one step", *start, ("say", "I will come"), ("say", "Tomorrow."), ("say", "Is that okay?"), *(NOW, WORK) * 4)
    write("fast, and then the end", *start, ("say", "I will come"), ("say", "Tomorrow."), ("say", "Scratch that"), ("say", "Stop dictation"), *(NOW, WORK) * 5, ("wait", 4.0))
    for word in ("Stop.", "Cancel.", "Emergency stop", "Be quiet"):
        write(f"ended with a word: {word}", *start, ("say", "Something"), NOW, ("say", "And more"), ("say", word), NOW, ("wait", 2.0), *tells("Hello there my friend"))
    write("asleep it does not write", *start, *tells("Go to sleep.", "Freefall, wake up."), ("say", "Hello"), NOW)
    write("with the name it is a command", *start, *tells("Freefall, open my mail", "Freefall, what can I say?", "Freefall", "Hey Freefall, stop dictation", "Hello"))
    write("the name in the middle is only a word", *start, *tells("I like Freefall a lot", "Free fall is a sport"))
    write("it does not begin without a field", *tells("Start dictation."), NOW, ("wait", 1.0), kind="none")
    write("it does not begin in a field for passwords", *tells("Start dictation."), kind="secret")
    write("the field goes away", *start, *tells("These words stay."), editor(kind="none"), *tells("These words are lost.", "And these are a task"))
    write("scratch that, again and again", *start, *tells("I am late today.", "Really late today.", "Scratch that.", "Scratch that.", "Scratch that.", "Scratch it"), text="Dear Asha,")
    write("scratch that in the same breath", *start, *tells("I am late today. Scratch that.", "I am here, scratch that"), text="Dear Asha,")
    write("scratch that, and somebody has changed it", *start, *tells("I am late today."), editor(text="Other words", start=5, end=5), *tells("Scratch that.", "Hello"))
    write("undo and redo", *start, *tells("I am late.", "Undo that.", "Redo that.", "Undo", "Redo", "Select all", "Hello"), text="Dear Asha,")
    write("a step that was skipped", *start, ("say", "One two three."), NOW, ("say", "Freefall, skip"), *over("stopped", "Stopped."), *tells("Hello my dear friend."))
    write("somebody touched the keyboard, and it goes on", *start, ("say", "These words are lost."), NOW, ("work", "taken"), NOW, *tells("Continue.", "I am late today."), text="Dear Asha,")
    write("somebody touched the keyboard, and says something else", *start, ("say", "These words are lost."), NOW, ("say", "These wait"), ("work", "taken"), NOW, *tells("I am late today.", "Go on", "Hello"), text="Dear Asha,")
    write("a single order is asked for again", ("say", "Type hello."), NOW, ("work", "taken"), NOW, *tells("Continue.", "Type hello."))
    write("esc twice", *start, ("say", "Type hello."), NOW, ("work", "escape"), NOW, ("wait", 1.0), *tells("Hello there"))
    write("wait, and go on", *start, *tells("Freefall, wait.", "Continue.", "Freefall, continue", "Hello"))
    write("the task asks, and the answer is not dictated", ("say", "Write to Asha"), NOW, *over("asked", "Which file?"), *tells("Start dictation.", "The second one."))
    write("a question from before does not eat the first words", ("say", "Which one"), NOW, WORK, NOW, *start, *tells("Hello my dear friend."))
    write("a field that cannot be checked is told once", *start, editor(deaf=True), *tells("I am late today.", "Please start without me.", "Stop dictation.", "Start dictation", "And again"), text="Dear Asha,")
    write("a field that cannot be read", *start, *tells("I am late today.", "Replace late with early.", "Scratch that", "Stop dictation", "Replace late with early."), text="Dear Asha,", kind="unread")
    write("only one line", *start, *tells("Hello", "New line.", "Hello, new line, there."), editor=dict(lines=False))
    write("it begins while a task is at work", ("say", "Open my mail"), NOW, ("say", "Start dictation."), NOW, ("say", "Hello there"), NOW, *over("done", "Your mail is open."), *(WORK, NOW) * 4)
    write("it begins again while it is on", *start, *tells("Start dictation. Hello", "Type hello there", "Begin the dictation"))
    write("they talk while it gets ready", ("say", "Start dictation."), NOW, ("talks", True), WORK, NOW, ("talks", False), *tells("Hello there"))
    write("nobody listens", ("type", "start dictation"), NOW, WORK, NOW, ("type", "Hello there"), NOW, WORK, NOW, ("type", "stop dictation"), NOW, ("wait", 4.0), voice=False)
    write("the button for stop", *start, ("say", "Hello there"), NOW, ("button", "stop"), NOW, ("wait", 2.0), *tells("Hello"))
    write("the emergency stop", *start, ("say", "Hello there"), NOW, ("button", "emergency"), NOW, ("wait", 2.0))
    write("it dies", *start, ("say", "Hello there"), NOW, ("end", 1), NOW, ("wait", 1.0), *tells("Hello"))
    write("too long", *start, *tells("word " * 900))
    write("other ends", *start, *tells("Please finish the dictation"), *tells("Take a dictation", "Quit dictating"), *tells("Dictation on", "Dictation off"))
    write("the last word is no order", *start, *tells("I want to stop", "Please end", "He said stop dictation and left", "The end"))


def live_words():
    start = tells("Start dictation.")
    write("typed while it is said", *live("Type hello", "Type hello there", "Type hello there my", "Type hello there my dear", "Type hello there my dear friend."))
    write("typed while it is said, with a pause", *live("Type hello there my|", "Type hello there my friend|", "Type hello there my friend."), text="Hi. ")
    write("written while it is said", *start, *live("I will.", "I will come to.", "I will come to Morrow at.", "I will come tomorrow at nine.|", "I will come tomorrow at nine because I can."), *live("And then", "And then I go", "And then I go home."), text="Dear Asha,\n")
    write("it was a command after all", *start, *live("Stop", "Stop dict", "Stop dictation."))
    write("it was “scratch that”", *start, *live("I am late", "I am late today", "I am late today."), *live("Scratch", "Scratch that", "Scratch that."))
    write("text, and “stop dictation” behind it", *start, *live("I am late", "I am late today stop", "I am late today stop dictation", "I am late today. Stop dictation."))
    write("text, and “scratch that” behind it", *start, *live("I am late", "I am late today scratch", "I am late today scratch that", "I am late today. Scratch that."))
    write("it was no text after all", *start, ("partial", "Send it to", False), NOW, ("settle",), NOW, WORK, NOW, *tells("Hello"))
    write("nothing was heard in the end", *start, ("partial", "Send it to", False), NOW, WORK, NOW, ("settle",), NOW, *tells("Hello"))
    write("it was for the app after all", *start, *live("Freefall", "Freefall open", "Freefall, open my mail"))
    write("it falls silent, and ends before the words are over", *start, ("partial", "Good morning to", False), NOW, WORK, NOW, ("partial", "Good morning to all of", False), ("say", "Good morning to all of you."), ("settle",), NOW, WORK, NOW, *tells("Hello"))
    for name, how in (("no field", NO_FIELD), ("a password", SECRET), ("one line", ONE_LINE), ("unsure", UNSURE), ("taken", ("work", "taken")), ("escape", ("work", "escape")), ("it stopped", ("work", dict(status="stopped", summary="Stopped."))), ("an error", ("work", dict(status="error", summary="Something went wrong.")))):
        write(f"lost while it is said: {name}", *start, ("partial", "Good morning to", False), NOW, how, NOW, ("partial", "Good morning to all of", False), ("say", "Good morning to all of you."), ("settle",), NOW, WORK, NOW, *tells("Hello there"))
        write(f"lost after it was said: {name}", *start, ("partial", "Good morning to", False), NOW, ("say", "Good morning to all of you."), ("settle",), how, NOW, WORK, NOW, *tells("Hello there"))
        write(f"lost while it is typed: {name}", ("partial", "Type good morning to", False), NOW, how, NOW, ("say", "Type good morning to all of you."), ("settle",), NOW, WORK, NOW, *tells("Continue", "Hello there"))
    write("a password field while it is said", *live("Type hello there you", "Type hello there you know."), kind="secret")
    write("no field while it is said", *live("Type hello there you", "Type hello there you know."), kind="none")
    write("without a head start", *live("Type hello there you", "Type hello there you know."), *start, *live("Hello there you", "Hello there you know"), set=dict(head_start=False))
    write("not while something runs", ("say", "Open my mail"), NOW, *live("Type hello there you", "Type hello there you know.", work=False), NOW, *over("done", "It is open."), WORK, NOW)
    write("not in the middle of a spelled word", *tells("Spell mike alpha india"), *live("Type hello there you", "Type hello there you know."))
    write("not while a question stands", *start, *tells("Correct that."), *live("Hello there you", "Hello there you know."), text="Hi.")
    write("not yet clear", *live("Type", "Type a", "Type a letter", "Type a letter to my landlord"), *live("Type what", "Type what I", "Type what I am saying"), *tells("Hello"))
    write("another language may be a command", *start, *live("dictation", "dictation stop பண்ணு", "dictation stop பண்ணு"))
    write("the next phrase comes before the last is written", *start, *live("I am late", "I am late today", "I am late today.", work=False), *live("See you", "See you soon", "See you soon.", work=False), *(WORK, NOW) * 3)
    write("commands in between, while it is said", *start, *live("Correct", "Correct Meyer", "Correct Meyer."), *live("One", "One."), *live("Undo", "Undo that", "Undo that"), text="I met Mr Meyer")
    # ---- what is opened first
    for app in ("Notepad", "the diary of Ravi", "Asha's chat"):
        for spare in (True, False):
            name = f"{app}{', a process waits' if spare else ''}"
            write(f"open and type: {name}", *live(f"Open {app}", f"Open {app} and", f"Open {app} and type hello", f"Open {app} and type hello there my", f"Open {app} and type hello there my friend."), *tells("Scratch that"), spare=spare)
            write(f"open and type, all at once: {name}", *tells(f"Open {app} and type hello there my friend."), ("wait", 1.0), spare=spare)
            write(f"open, and no page to write on: {name}", ("say", f"Open {app} and type hello there."), NOW, NO_FIELD, NOW, WORK, NOW, spare=spare)
            write(f"open, and no page while it is said: {name}", ("partial", f"Open {app} and type hello there my", False), NOW, NO_FIELD, NOW, ("say", f"Open {app} and type hello there my friend."), ("settle",), NOW, WORK, NOW, spare=spare)
            write(f"open, and no page after it was said: {name}", ("partial", f"Open {app} and type hello there my", False), NOW, ("say", f"Open {app} and type hello there my friend."), ("settle",), NO_FIELD, NOW, WORK, NOW, spare=spare)
            write(f"open and type what I am saying: {name}", *live(f"Open {app}", f"Open {app} and type what", f"Open {app} and type what I am saying."), NOW, WORK, NOW, WORK, NOW, *tells("Hello there my friend.", "Stop dictation"), spare=spare)
            write(f"open, write and more: {name}", *tells(f"Open {app}, then type a letter to Asha", "Type what I say. Hello there"), spare=spare)


def correcting():
    start = tells("Start dictation.")
    for first in ([], start):
        name = " in dictation" if first else ""
        write(f"replace{name}", *first, *tells("Replace hello with good morning."), text="Say hello to all")
        write(f"replace, and there are several{name}", *first, *tells("Replace tea with milk.", "Open the calculator."), text="tea and tea")
        write(f"not there{name}", *first, *tells("Replace water with juice.", "Select from tea to milk", "Select from tea to water"), text="tea and milk")
        write(f"other spellings{name}", *first, *tells("Correct Meyer.", "One."), text="I met Mr Meyer today")
        write(f"a similar word{name}", *first, *tells("Replace Meyer with Asha.", "Delete the word Asah"), text="I met Mr Meier and Asha today")
        write(f"by spelling{name}", *first, *tells("Correct Meyer.", "Spell it.", "Capital mike, alpha, something, romeo.", "Mike, alpha, india, echo, romeo."), ("wait", 9.0), *tells("Yes."), text="I met Mr Meyer today")
        write(f"without own words{name}", *first, *tells("Correct Meyer.", "Mike, alpha, india, echo, romeo."), ("wait", 9.0), *tells("No."), text="I met Mr Meyer today", words=())
        write(f"the word is known already{name}", *first, *tells("Correct Meyer.", "Spell it.", "Mike, echo, india, echo, romeo."), ("wait", 9.0), text="I met Mr Meyer today")
        write(f"leave it{name}", *first, *tells("Correct Meyer.", "Leave it.", "Hello"), text="I met Mr Meyer today")
        write(f"an answer that is none{name}", *first, *tells("Correct Meyer.", "He is well."), text="I met Mr Meyer today")
        write(f"spell the last word{name}", *first, *tells("I met Mr Meyer", "Spell that.", "Mike, alpha, india.", "Echo, romeo.", "Yesterday at noon."), text="Hi.")
        write(f"spell at once{name}", *first, *tells("Spell capital kilo seven papa.", "Alpha", "x-ray", "Stop dictation"), ("wait", 9.0), *tells("Yes"), text="The code is")
        write(f"pick, and write over it{name}", *first, *tells("Select milk.", "Type water.", "Select from tea to water", "Coffee", "Select all", "Delete that"), text="tea and milk")
    for answer in ("The last one.", "First.", "All.", "Two.", "Neither.", "The third one", "Five", "Both", "2", "No thanks", "Every one", "Take the second", "Use number one please", "won", "99999999999999999999"):
        write(f"which one: {answer}", *tells("Replace tea with milk.", answer), text="tea and tea")
        write(f"which one is corrected: {answer}", *tells("Start dictation.", "Correct tea", answer), text="tea and tea")
    write("a sentence that only begins like a command", *start, *tells("Select the best of them and tell me which one you would take for the summer.", "Correct me if I am wrong about all of this.", "Delete that file when you are at home please."))
    write("correct, heard with a comma", *start, *tells("Correct, Meyer.", "Leave it", "Correct, go on.", "Correct, that is right.", "Correct, send it."), text="I met Mr Meyer")
    write("correct, as an answer", ("say", "Whom do you mean"), NOW, *over("asked", "Do you mean Tom or Thomas?"), *tells("Correct, Thomas."), text="I met Thomas today")
    write("correct, while a task works", ("say", "Open my mail"), NOW, ("say", "Correct, Thomas."), NOW, *over("done", "It is open."), text="I met Thomas today")
    write("correct what was dictated", *start, *tells("I am light today.", "Correct that.", "I am late today."), text="Dear Asha,")
    write("correct what was typed", *tells("Type I am light today.", "Correct that.", "Type I am late today."), text="Dear Asha,")
    write("correct what is selected", *tells("Select light.", "Correct that.", "Spell it", "Lima alpha tango echo"), text="I am light today")
    write("a word said again keeps its place", *start, *tells("Correct India.", "Indiana.", "Correct Indiana.", "India.", "Correct Meyer.", "One.", "He is well."), text="I met Mr Meyer in India")
    write("an old question is forgotten", *tells("Replace tea with milk."), ("wait", 61.0), *tells("Two."), text="tea and tea")
    write("an old spelling is over", *tells("Spell mike alpha"), ("wait", 16.0), *tells("India"), text="tea")
    write("with company no word is spoken", *tells("Correct Meyer.", "One"), text="I met Mr Meyer today", set=dict(quiet=True, voice_replies=True))
    write("questions of the app come first", *start, *tells("Spell mike alpha india echo romeo", "Stop dictation"), ("wait", 17.0), *tells("Start dictation", "Yes."))
    write("no, that word is not kept", *tells("Spell mike alpha india echo romeo"), ("wait", 9.0), *tells("No."), ("wait", 9.0))
    write("it is not offered while something runs", *tells("Spell mike alpha india echo romeo"), ("say", "Open my mail"), ("wait", 9.0), *over("done", "It is open."))
    write("the change did not arrive", editor(deaf=True), *tells("Replace tea with milk", "Delete the word tea", "Undo that", "Redo that"), text="tea and more")
    write("the change breaks the text", editor(broken="milk milk"), *tells("Replace tea with milk", "Undo that"), text="tea and more")


SAID = """
Start dictation.|Start dictation.|Start dictation. I am late|Stop dictation.|Stop dictation.|See you. Stop dictation.|Dictation off|Begin the dictation|Take a dictation
I am late today.|Hello there my friend|Tomorrow at nine.|New line.|Dear Asha comma new line|See you soon.|tea and milk|It is well hyphen known|I met Mr Meyer|Yes, I will come.|What are you doing?|Really?
Scratch that.|Scratch that.|I am here. Scratch that.|Undo that.|Redo|Undo|Delete that|Select all|Correct that.|Correct Meyer|Correct, Meyer.|Correct, go on.|Select tea|Select from tea to milk|Delete the word tea|Delete the words and milk
Replace tea with coffee|Replace all tea with milk|Replace the last tea with water|Replace Meyer by Meier|Replace nowhere with here|Correct tomorrow
Spell that|Spell it.|Spell mike alpha india|Spell capital kilo seven papa|Mike, alpha, india, echo, romeo.|Echo, romeo.|Alpha something bravo|x y z|a|Let me spell it
One.|Two|The last one.|First|All|Both of them|Neither|Leave it|No|Yes|Yes please|The second one|Number three
Type hello there|Type a letter to Asha|Type good morning new line|Type hello and press enter|Type “open settings”.|Type it|Type what I am saying. Good day|Write this down|Write this into my note|Can you type out thank you
Open Notepad and type hello there|Open Notepad and type what I say|Open the diary and write what I say. Hello|Open my mail|Freefall, open my mail|Freefall, stop dictation|Freefall|Freefall, scratch that|Hey Freefall, what can I say?
Wait|Continue|Go on|Stop|Cancel|Skip|Try again|Never mind|Go to sleep|Wake up|Emergency stop|Be quiet|Thank you|Okay|Hm
dictation start பண்ணு|dictation stop பண்ணு|நான் இப்போ வர்றேன்|undo பண்ணு|scratch that
"""
SAID = [one.strip() for one in SAID.replace("\n", "|").split("|") if one.strip()]
ENDS = [
    NO_FIELD, SECRET, ONE_LINE, UNSURE, UNSURE, ("work", "taken"), ("work", "taken"), ("work", "escape"), ("work", dict(status="stopped", summary="Stopped.")),
    ("work", dict(status="done", summary="Ready.", empty=True)), ("work", dict(status="done", summary="Written.", big=True, n=5, sum=MARKS)), ("work", dict(status="done", summary="Written.", big=False)),
    fails("none", "I can't find these words."), fails("moved", "Your last words have changed, or the cursor is somewhere else. So I left them."), fails("unreadable", "I can write here, but I can't change words in this field."),
    fails("many", "These words stand there several times.", count=3), fails("select", "I could not select these words, so I changed nothing."), fails("", ""), ("work", dict(status="done", summary="Selected.", end=True, alike=True)),
    ("work", dict(status="error", summary="Something went wrong inside of me.")), ("end", 1),
]  # fmt: skip
TEXTS = ["", "", "Dear Asha,\n", "tea and tea and milk", "I met Mr Meyer today.", "tea", "Hello Meyer, tea and milk for Meier."]


def by_chance(dice, n):
    """Anything after anything. What nobody thinks of happens here."""
    steps = [("say", "Start dictation."), NOW, WORK, NOW] if dice.random() < 0.6 else []
    for _ in range(dice.randint(6, 26)):
        kind = dice.random()
        if kind < 0.40:
            steps.append((dice.choice(["say", "say", "say", "type"]), dice.choice(SAID)))
            steps += [NOW] if dice.random() < 0.8 else []
        elif kind < 0.55:
            words = dice.choice(SAID).split()
            for end in sorted(dice.sample(range(1, len(words) + 1), min(len(words), dice.randint(1, 3)))):
                steps += [("partial", " ".join(words[:end]), dice.random() < 0.3), *([NOW] if dice.random() < 0.7 else [])]
                if dice.random() < 0.12:
                    steps += [dice.choice([WORK, *ENDS[:-1]]), NOW]
            steps += [("say", " ".join(words))] if dice.random() < 0.85 else []
            steps += [("settle",)] if dice.random() < 0.95 else []
        elif kind < 0.80:
            steps += [WORK, NOW]
        elif kind < 0.88:
            steps += [dice.choice(ENDS[:-1]), NOW]
        elif kind < 0.94:
            steps.append(("wait", dice.choice([0.5, 3.0, 9.0, 16.0, 27.0, 61.0, 125.0])))
        elif kind < 0.96:
            steps.append(("talks", dice.random() < 0.5))
        elif kind < 0.97:
            steps.append(("button", dice.choice(["stop", "emergency", "yes", "no"])))
        elif kind < 0.98:
            steps.append(("listens", dice.random() < 0.5))
        else:
            steps.append(editor(kind=dice.choice(["field", "none", "secret", "unread"])))
    more = dict(set=dict(voice_replies=True)) if dice.random() < 0.3 else {}
    write(f"by chance {n}", *steps, text=dice.choice(TEXTS), kind=dice.choice(["field"] * 6 + ["none", "secret", "unread"]), voice=dice.random() < 0.85, spare=dice.random() < 0.4, finds=dice.random() < 0.5, words=dice.choice([KEPT, KEPT, ()]), **more)
