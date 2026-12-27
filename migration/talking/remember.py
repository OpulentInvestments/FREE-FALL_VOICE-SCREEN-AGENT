"""What the user wants kept: facts, own commands, own words, being discreet with company. And their own things: the name of the app, languages, the tone."""

import os
import random

from . import NOW, OUT, over, talk, tell

TEA = dict(facts=["I like tea"])
RAO = dict(facts=["my doctor is Dr. Rao"])
MANY = dict(
    facts=["I like tea", "I like milk", "my doctor is Dr. Rao", "my doctor's office opens at nine", "Kaveen is my brother"],
    learned=["Listens to music on Example Music", "Orders from Example Shop"],
    commands={"good morning": "open Paint", "good night": "Go to sleep", "lunch time": "write to Asha that I am at lunch"},
    words=["Kaveen", "Asha Rao"],
)
CHOSEN = ["quiet", "called", "tone", "answers_in", "types_in"]


def says(*all_, **more):
    """Everything is said, one after the other."""
    more = dict(dict(memory={}, voice=True), **more)
    talk(all_[0] if isinstance(all_[0], str) else "?", *[step for one in all_ for step in ([("say", one)] if isinstance(one, str) else [one])], **more)


def named(title, *all_, **more):
    says(*all_, **more)
    OUT[-1]["title"] = title


def talks():
    # ---- facts
    named("facts are kept and said back", "Remember that my doctor is Dr. Rao.", "Please remember that I'm allergic to nuts.", "Freefall, remember my sister is Asha.", "What do you know about me?", "Keep in mind that I am 40 and I was born in Goa", "Don't forget that Asha drives me to my office!", "do not forget the fact that the red car is mine")
    named("the first fact goes over the internet", "Remember that my doctor is Dr. Rao.", "Remember that I like tea", set=dict(cloud_provider="fireworks", cloud_models=dict(fireworks="m"), fireworks_direct_tasks=True))
    named("the same twice", "Remember that my doctor is Dr. Rao.", "Remember that My doctor is Dr Rao", "I like tea", "Remember I like tea.", "What do you remember?")
    named("an older answer to the same", "Remember that my doctor is Dr. Rao.", "Remember that my doctor is Dr. Mehta.", "Remember that my doctor is Dr. Iyer.", "Remember that I live in Goa", "Remember that I live in Pune now", memory=TEA)
    named("a secret is refused", "Remember that my password is tango seven.", "Remember that my PIN is 4471", "Remember that the door code is 4 4 7 1", "Remember that the code for the gate is four seven one", "When I say open sesame, type my password is tango", "Add the word 482913", "What do you know about me?")
    named("a language is a setting", "Remember that I want replies in English", "Remember that I prefer messages in Tanglish", "Remember that I like English films")
    named("too long, and nothing", "Remember that " + "I like tea and " * 20, "Remember that ...", "When I say good morning ,,,")
    named("other sentences with remember", "Remember to buy milk tomorrow.", ("say", "stop"), "I remember that evening.", ("say", "stop"), "Do you remember the film?", ("say", "stop"), "Remember this page.", ("say", "stop"), "Remember that is important.", ("say", "stop"), "Add the word milk to the list.", ("say", "stop"), "Forget the wiki and open Paint instead.", ("say", "stop"), "When I say something at home nobody ever listens to me.", ("say", "stop"), "What do you know about black holes?", ("say", "stop"), "remember my birthday")
    named("five at a time", "What do you know about me?", "Read on.", "Read on.", "Tell me more", memory=MANY)
    named("five at a time, and something else in between", "What do you know?", "Remember that I like rice", "Read on.", memory=MANY)
    named("only commands, only words", "What are my commands?", "Which words do you know?", "What are my commands", "Read on", memory=MANY)
    named("none of them yet", "What are my commands?", "Which words do you know?", "What do you know about me?", memory=TEA)
    named("nothing yet", "What do you know about me?", "What are my commands?", "Forget everything.", "Forget my doctor", "What do you know about my doctor?", "What do you know about my calendar?")
    named("a question about one thing", "What do you know about my doctor?", "What do you remember about tea?", "What do you know about me?", "What do you know about the command good morning?", "What do you know about Kaveen?", "What do you know about my dentist?", memory=MANY)

    # ---- half sentences
    named("a pause in the middle", "Remember that.", "My doctor is Dr. Rao.", "When I say good morning.", "Open mail and calendar.", "Add the word.", "Kaveen.", "What do you know about me?")
    named("a pause at every place", "When I say", "Good night.", "Go to sleep.", "What are my commands?")
    named("another command instead of the other half", "Remember that.", "Open Paint.", ("say", "stop"), "Add the word.", "Open Paint.", ("say", "stop"), "Remember that.", "Help.", "Remember that.", "Forget that I like tea.", memory=TEA)
    named("stop, no, and a question in between", "Remember that.", "Stop.", "The kettle is on.", ("say", "stop"), "Remember that.", "No.", "Remember that.", "Say that again", "My doctor is Dr. Rao", "Keep in mind that", "never mind")
    named("it does not wait for ever", "Remember that.", ("wait", 29.0), "I like tea", "Remember that.", ("wait", 31.0), "I like milk", ("say", "stop"), "When I say good morning", ("wait", 30.0), "Open Paint")
    named("half a command, and a request of its own", "When I say good morning.", "Remember that I like tea", "When I say good morning.", "What do you know about me?", "When I say good morning.", "Mute", "What are my commands?")
    named("the other half is go to sleep", "When I say good night", "Go to sleep.", "Good night")
    named("typed halves", ("type", "Remember that"), ("type", "I like tea"), ("type", "What do you know about me?"), voice=False)

    # ---- forgetting
    named("forget one thing", "Forget my doctor.", "Forget my doctor.", "Forget that I like tea.", memory=dict(facts=["my doctor is Dr. Rao", "I like tea"]))
    named("a loose match is asked about", "Forget my name.", "No.", "Forget my name.", "Yes.", memory=dict(facts=["my doctor's name is Dr. Rao"]))
    named("forget everything about something", "Forget everything about my doctor's name.", memory=dict(facts=["my doctor's name is Dr. Rao"]))
    named("several only after a question", "Forget my doctor.", "Yes.", "What do you know about me?", memory=MANY)
    named("several, and another answer", "Forget my doctor.", "What did you say?", "Not now", "Forget my doctor", "Okay, forget it", memory=MANY)
    named("a long question", "Forget my doctor.", "yes please", memory=dict(facts=[f"my doctor said on day {n} that " + "resting is very important " * 6 for n in range(6)]))
    named("four of them", "Forget what I told you about tea", "Yes.", memory=dict(facts=["I like tea", "tea is green", "Asha brings tea", "tea at four"]))
    named("forget everything", "Forget everything.", "No.", "Forget everything you know about me", "Forget it", "Forget everything.", "Yes, forget everything.", "What do you know about me?", memory=MANY)
    named("forget me", "Forget me", "Yes", memory=TEA)
    named("forget everything, and silence", "Forget everything", ("wait", 70.0), ("wait", 300.0), "yes", memory=TEA)
    named("forget by its kind", "Forget the command good morning.", "Forget the word Kaveen", "Forget the name Asha Rao", "Forget the phrase good night", "Forget the command good morning.", "Forget when I say lunch time", "Forget good morning", memory=MANY)
    named("delete from your memory", "Delete from your memory that I like milk", "Remove from your memory my brother", "yes", memory=MANY)
    named("while a task runs forget belongs to the task", "Open my mail", NOW, "Forget the milk.", "Forget that I like milk", "Forget everything about tea", memory=MANY)
    named("while a question is open", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), "Forget the milk", memory=MANY)

    # ---- own commands
    named("an own command", "When I say good morning, open Paint.", "Good morning!", NOW, *over("done", "Paint is open."), "good morning", NOW)
    named("it can be said in many ways", "When I say “good morning”, please open Paint.", "Whenever I say good evening open Paint.", "when I say 'lunch', then you should tell Asha that I am away", "Please, when I say tea time: play Silver Lines", "When I say movie time that means open Example Films", "When I say quiet please mute", "when i say \"let's go\" open the calendar", "When I say good day I want you to write hello to Asha", "What are my commands?", "Read on")
    named("an own command that somebody has to think about", "When I say good night, send my report to Asha.", "Good night.", NOW, *over("done", "It is sent."), "What did you do?")
    named("an own command for the app itself", "When I say good night, go to sleep.", "Good night.")
    named("an own command while a task runs", "Open my mail", NOW, "Good morning", "Lunch time", ("say", "stop"), memory=MANY)
    named("an own command typed", ("type", "Good morning"), NOW, memory=MANY, voice=False)
    named("an own command in view mode", "View mode", "Good morning", NOW, memory=MANY)
    named("no answer to a question", "When I say banana, open Paint.", "Forget everything", "Banana.", "Yes")
    named("not while the task asks for a yes", ("say", "Send it"), NOW, tell("confirm", id="c1", summary="Send this to Asha Rao"), ("wait", 1.0), "Good morning", "yes", memory=MANY)
    named("phrases with a meaning are refused", *[f"When I say {phrase}, open Paint." for phrase in ("stop", "help", "go to sleep", "open Notepad", "show numbers", "start dictation", "seven", "click save", "forget everything", "wake up", "yes", "keep it", "log me in", "set up hands-free", "start with Windows", "check my sign-in", "speak faster", "read in the code", "make a new password", "what is five plus five", "scroll down", "take a screenshot", "louder", "back", "drive mode", "restart Freefall", "twenty five", "show all commands", "save my card", "type hello", "play some music", "captions at the top", "settings", "enter the code", "export my passwords")], "What are my commands?")
    named("phrases that are free", *[f"When I say {phrase}, open Paint." for phrase in ("good morning", "lights", "my mail", "party", "tea", "one two buckle my shoe", "banana split please", "work", "guten Morgen", "காலை வணக்கம்", "a", "ab", "one two three four five six seven")], "What are my commands?", "Read on")
    named("it can not call itself", "When I say party, open Paint.", "When I say music, party.", "When I say dance, dance.", "When I say yes sir, yes", "When I say done here, stop", "When I say banana, send it", "What are my commands?")
    named("what a name means is a fact", "When I say mum, I mean Asha Rao.", "What do you know about mum?")
    named("a command that is changed", "When I say good morning, open my mail", "What are my commands?", memory=MANY)

    # ---- own words
    named("a word", "Add the word Kaveen.", "Add the name Asha Rao.", "Add the word Kaveen to my vocabulary.", "Learn the new word Coimbatore to your memory", "remember the name Ravi Iyer", "Which words do you know?")
    named("a word that is spelled", "Add the word K-A-V-E-E-N.", "Add the word kilo alpha victor double echo november.", "Add the word Kavin, spelled K, A, V, double E, N.", "Add the word Kaveen, spelled K A kettle V.", "Add the word spelled 4 7 1", "Add the name Rao spelling romeo alpha oscar", "Add the word Zoë", "Add the word one two three four five", "Which words do you know?")
    named("too many words", "Add the word Ravi", "Forget the word Naaa", "Add the word Ravi", memory=dict(words=["Naa" + chr(97 + n // 26) + chr(97 + n % 26) for n in range(60)]))

    # ---- company
    quiet = dict(set=dict(voice_replies=True), speaks=True, watch=CHOSEN)
    named("with company nothing personal is spoken", "Someone is here.", "What do you know about me?", "Read on.", "Forget my doctor.", "Yes.", "What did you say", "Remember that I like rice", "You can talk again.", "What do you know about my brother?", memory=MANY, **quiet)
    named("nobody was there", "I'm alone", ("say", "stop"), "Talk again", ("say", "stop"), "I have company", "I am alone again", watch=CHOSEN)
    named("spoken, and read on", "What do you know about me?", "Read on.", "Read on.", memory=dict(facts=[f"my friend number {n} likes long walks on the beach, good books and cooking for other people in the evening" for n in range(9)]), **quiet)

    # ---- what a task gets to know
    named("a task knows it", "Write a letter for the doctor please.", NOW, ("say", "stop"), "Find a gift for my brother", NOW, memory=MANY)
    named("a task knows what fits when it is a lot", "Call my doctor", NOW, memory=dict(facts=["my doctor is Dr. Rao", *[f"likes colour {n}" for n in range(70)]], learned=[f"sees film {n}" for n in range(50)]))
    named("it shall not note things by itself", "Open my mail", NOW, memory=TEA, set=dict(learn=False, answers_in="ta-latn", types_in="hi-latn", tone="friendly"))
    named("a tone in their own words", "Open my mail", NOW, memory=TEA, set=dict(tone="own: Call me boss, and no jokes", answers_in="en"))
    named("a task notes something", "Open my mail", NOW, tell("noted", text="Asha is my sister"), tell("noted", text="Asha is my sister and she lives in a small town at the sea with her two cats"), ("wait", 4.0), memory=TEA)
    named("a task changes the language", "Open my mail", NOW, tell("style", key="answers_in", value="ta-latn"), ("wait", 6.0), tell("style", key="answers_in", value=""), tell("style", key="types_in", value="hi"), tell("style", key="types_in", value="klingon"), tell("style", key="tone", value="friendly"), memory=TEA, watch=CHOSEN)

    # ---- its name
    named("another name", "I want to call you Nova", "Hey Nova, open my mail", NOW, ("say", "stop"), "Nova, remember that I like tea", "Close Nova", "no", "Hey Ada, open my mail", NOW, ("say", "stop"), "Your name is Freefall again", "Hey Nova", ("say", "stop"), watch=CHOSEN)
    named("names that are none", "I want to call you okay", "I will call you Al", "I will call you R2D2", "call me boss", ("say", "stop"), "I'll call you later", ("say", "stop"), "Can I call you by your old name", "what is your name", ("say", "stop"), "Okay from now on I will call you miss luna", "Change your name to Skyle", watch=CHOSEN)

    # ---- how it writes and talks
    for said in ("reply to me in Tanglish", "answer me in hinglish", "always answer in English", "answer in Tamil from now on", "type my messages in Tanglish", "always type in Tanglish", "write messages in hinglish from now on", "answer me in my language", "reply in Tanglish", "answer in Klingon from now on", "talk to me like a friend", "Please be professional", "keep your answers short", "be funny with me", "talk normally again", "be quiet", "make it shorter"):
        named(f"how it writes: {said}", said, NOW, "say that again", memory=TEA, watch=CHOSEN)

    # ---- how it speaks, listens and looks
    ways = ["voice_rate", "voice_volume", "pause", "voice_replies", "caption_size", "caption_place", "colors"]
    for said in ("speak faster", "voice slower", "speaks lower", "talk to me a bit louder", "softer voice", "wait longer", "let me finish", "wait a little less", "react faster", "speak less", "voice on", "read aloud", "larger captions", "make the subtitles smaller", "captions at the top", "put the captions at the bottom", "move the subtitles near the mouse"):
        named(f"how it speaks: {said}", said, "keep it", said, "change it back", said, ("wait", 19.0), ("wait", 3.0), ("wait", 45.0), said, "yes", said, said, said, said, "no", watch=ways, set=dict(voice_replies=True), speaks=True)
        named(f"how it speaks, and nobody hears it: {said}", said, "that is better", said, ("wait", 65.0), "as it was", watch=ways, speaks=True)
    named("its colours", "change your colour to mint", "what colours do you have", "wear ocean", "your colour is lavender", "be pink", "use the colour klingon", watch=ways)
    for server in ("sarvam", ""):
        for n, some in enumerate((("speak Tamil", "Speak Tamil", "Hindi mode", "listen in English only", "understand all languages", "speak Klingon"), ("automatic language", "my language is Telugu and English", "switch to Kannada", "I speak Malayalam", "detect the language"), ("listen on this PC", "listen on the server", "use the speech model on the internet", "switch back to Sarvam", "hear me on my computer"), ("always listen", "only react to your name", "keep listening to me without my name", "listen only for you"))):
            named(f"how it listens {n} {server}", *[step for one in some for step in (one, ("say", "stop"), ("wait", 2.0))], watch=["speech", "speech_auto", "ear_far", "rest_after"], set=dict(ear_server=server))
    named("with Windows", "start with Windows", "no", "Start automatically", "yes", "don't start with Windows", "no", "do not start by yourself", "Yes")

    # ---- about itself
    named("what did you do, with many steps", *[step for n in range(7) for step in (("say", f"Open the page number {n}"), NOW, *over(("done", "failed", "unverified", "blocked")[n % 4], f"Result {n}."))], "What did you do?", "What have you done", "Did it work")
    named("what did you do, with a long plan", "Open Paint", "Open the calculator", "Open my mail", NOW, *over("done", "Paint is open."), "What did you do?", *over("failed", "It did not open."), "What did you do?", "Mute", "Open Notepad", "Open Example Films", "Show the desktop", ("wait", 1.0), "What did you do?", "stop", "What did you do?")
    named("asked about what it does", "What are you doing?", "What's happening?", ("say", "stop"), "Open my mail", NOW, "What is going on?", tell("progress", now="I look at the list", story=[]), "How far are you?", "Are you there?", "What did you hear?", *over("asked", "Which mail?"), "What are you doing?", "status")
    named("help for what is in front", "Help", "What can I say?", exe="msedge.exe")
    named("help in the files", "Help", exe="explorer.exe")
    named("help in a letter", "Help", exe="WINWORD.EXE")
    named("help in the mail", "how does this work", exe="olk.exe")
    named("sleep, and awake again", "Okay bye bye, stop listening", "Hey", "say that again", "wake up", watch=CHOSEN)
    named("say that again", "say that again", "Remember that I like tea", "What did you say?", "pardon", "read it again")
    named("the mode", "View mode", "What are you doing?", "Remember that I like tea", "Drive mode", "Open my mail", NOW, watch=["mode"])

    # ---- anything after anything. More of it: SEED=5 MANY=200
    dice = random.Random(int(os.environ.get("SEED", 27)))
    pool = [
        "Remember that my doctor is Dr. Rao.", "Remember that", "Remember that I live in Goa", "Keep in mind that", "My brother is Ravi", "I like tea", "When I say", "When I say good morning", "When I say good night, go to sleep.", "When I say tea time, open Paint", "Good morning",
        "good night", "Lunch time", "tea time", "Add the word", "Kaveen", "Add the word Asha", "Add the name Rao, spelled R A O", "Open Paint", "What do you know about me?", "What are my commands?", "Which words do you know?", "Read on", "read more", "Forget my doctor", "Forget that I like tea",
        "Forget everything", "Forget everything about my doctor", "Forget the word Kaveen", "Forget the command good morning", "Forget the milk", "Yes", "No", "Stop", "Okay", "Never mind", "Say that again", "Help", "What did you hear?", "Someone is here", "You can talk again", "I'm alone", "What do you know about my doctor?",
        "What do you know about tea?", "What do you know about black holes?", "Wait", "Continue", "Try again", "What are you doing?", "What did you do?", "wake up", "Freefall", "Ada, remember that I like rice", "Hey Ada", "I want to call you Luna", "Hey Luna, good morning", "reply to me in Tanglish", "talk to me like a friend", "Hm.",
        "When I say mum, I mean Asha", "remember my mother is Asha", "Remember I need glasses", "delete that", "go on", "the rest", "Is there more", "Please forget me", "forget it", "Remember the word Ravi", "I will call you okay", "your name is Freefall",
    ]
    for n in range(int(os.environ.get("MANY", 50))):
        some = [dice.choice(pool) for _ in range(9)]
        steps = [step for one in some for step in ([("say", one)] if dice.random() < 0.85 else [("type", one)]) + ([("wait", dice.choice([0.0, 0.0, 0.9, 5.0, 31.0]))] if dice.random() < 0.6 else [])]
        begins = dict(
            facts=dice.sample(MANY["facts"], dice.randint(0, 5)), learned=dice.sample(MANY["learned"], dice.randint(0, 2)), commands=dict(dice.sample(list(MANY["commands"].items()), dice.randint(0, 3))), words=dice.sample(MANY["words"], dice.randint(0, 2))
        )
        more = dict(set=dict(voice_replies=True), speaks=True) if n % 3 == 0 else {}
        talk(f"anything {n}", *steps, memory=begins, voice=n % 5 != 0, watch=CHOSEN, **more)
