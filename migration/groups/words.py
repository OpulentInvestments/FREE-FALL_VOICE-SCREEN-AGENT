"""What a sentence means: fixed commands, steps, yes and no, names on the screen, what is to be played, styles, and what is
read out."""

import random

from common import made, phrases, spoiled, tested

LIKE = ["mind", "intent", "names", "router", "window_actions", "onpage", "styles", "spoken", "likeness", "browser_actions"]
WANTED = {
    "mind.keys": 1500, "mind.parse": 900, "mind.unasked": 300, "mind.sending": 300, "mind.rest": 300, "mind.look": 200, "mind.own": 500, "mind.guard": 500,
    "mind.command": 700, "mind.describe": 700, "mind.agreed": 700, "mind.refused": 700, "mind.answers": 1200, "mind.nod": 500, "mind.bare": 2500, "mind.tidy": 1500,
    "mind.quick": 3000, "mind.obvious": 3000, "mind.opening": 2500, "mind.after_opening": 1500, "mind.only_opens": 900, "mind.context": 300,
    "intent.destination": 700, "intent.sensitive": 900, "intent.strong": 900, "intent.act": 1500, "intent.named": 500, "intent.only_names": 500, "intent.differs": 500,
    "intent.word": 200, "intent.read_only": 700, "intent.fill_answer": 300, "intent.correct": 700,
    "names.request": 1500, "names._norm": 500, "names._sound": 900, "names.sounds_like": 900, "names.joined": 900, "names.alike": 900, "names._fit": 900,
    "names._answers": 900, "names.equals": 900, "names.question": 400, "names.writing_place": 300,
    "router.parse": 3000, "router.polite_tail": 700, "router.shows": 200, "router.reason_code": 300, "browser_actions.intent": 1200, "browser_actions.host_in": 300,
    "window_actions.clean": 900, "window_actions.deaf": 900, "window_actions.parse_clause": 3000, "window_actions.others": 900, "window_actions.plan": 2000,
    "window_actions.local": 500, "window_actions.leaves": 700, "window_actions._plain": 300, "window_actions._question": 300, "window_actions.answered": 700,
    "window_actions.starts_request": 700, "window_actions.unclear": 700, "window_actions.similarity": 1200, "window_actions._title_parts": 300, "window_actions._named": 500,
    "onpage.wish": 2500, "onpage.sort": 700, "onpage._told": 500, "onpage.items": 500, "onpage.find": 900, "onpage._several": 200, "onpage._shows": 300, "onpage.answered": 300,
    "onpage.clear": 700, "onpage.looking": 700, "onpage._plain": 700,
    "styles.name": 100, "styles.label": 100, "styles.choices": 60, "styles.known": 100, "styles.called": 500, "styles.chosen": 300, "styles.again": 300, "styles.tone": 60, "styles.told": 300, "styles.wish": 1500,
    "spoken.characters": 1500, "spoken.read_out": 900, "spoken.told": 1500, "spoken.parts": 900, "spoken.begins": 700, "spoken.secret": 900, "spoken._spelled": 700, "spoken.answer": 1500, "spoken.wants": 700,
    "likeness.aloud": 700, "likeness.bones": 900, "likeness.alike": 700, "likeness._same": 700, "likeness._nearly": 700, "likeness._sounds": 700,
}  # fmt: skip

START = {"paint": "paint-id", "snipping tool": "snip-id", "obs studio": "obs-id", "youtube music": "ytm-id", "photos": "photos-id", "zoom": "zoom-id", "blender 5.1": "bl-id", "midnight rain player": "mr-id"}
CLOSED = {"windows powershell": "ps-id", "command prompt": "cmd-id", "registry editor": "reg-id"}


def menu(launcher):
    launcher._start_apps = dict(START)
    launcher._closed_apps.clear()
    launcher._closed_apps.update(CLOSED)
    launcher._asked.append(1)


AFTER = {"launcher": menu}


def there():
    from ffdrive import launcher

    return [list(launcher.start_apps().items()), list(launcher._closed_apps.items()), sorted(launcher._allowed)]


STATE = dict.fromkeys(["mind.obvious", "mind.opening", "mind.only_opens", "router.parse", "window_actions.local", "window_actions.leaves", "window_actions.unclear", "onpage.clear", "onpage.looking"], there)

PEOPLE = "Asha Rao|Asha Rao Work|Asha|Tom Hill|Tom Reed|Tom|Priya Nair|Prea Nair|Kaveen Anna|Kavin|Noor|Nora|Meera Shah|Mia Falk|Mary Ann|Marina|Family group|Team Lunch|José García|Zoë|அம்மா|Dr. Rao|Rain|Train|Save|Don't save|Cancel|Reply|Send|Add to cart|Open settings|Search|Type a message".split("|")
AFTER_NAME = ["", "", " 9:58 PM See you tomorrow", ", 2 unread", " yesterday hi", " Work", " typing…", " online", ": hello Asha"]


def screen(dice):
    """An invented window with a list, buttons and fields."""
    from ffdrive import names as N

    rows, y = [], 40
    for _ in range(dice.randint(2, 12)):
        kind = dice.choice([N.ROW, N.ROW, N.TREE, N.LINK, N.BUTTON, N.TEXT, N.TAB, N.EDIT, N.GROUP, N.DATA, N.MENU])
        x, wide, high = dice.choice([20, 20, 320]), dice.choice([260, 260, 90]), dice.choice([20, 60, 30])
        title = dice.choice(PEOPLE) + dice.choice(AFTER_NAME)
        rows.append(dict(title=title, kind=kind, rect=(x, y, wide, high), enabled=dice.random() > 0.06, selected=dice.random() < 0.1))
        if kind in (N.ROW, N.TREE, N.DATA) and dice.random() < 0.6:  # the name in the line, and its message below
            rows.append(dict(title=dice.choice([title.split(" 9")[0], dice.choice(PEOPLE)]), kind=dice.choice([N.TEXT, N.LINK, N.BUTTON]), rect=(x + 10, y + dice.choice([2, high // 2 + 6]), 120, 14), enabled=True, selected=False))
        y += high + dice.choice([2, 10])
    return rows


def more(notes):
    from ffdrive import browser_actions, intent, likeness, mind, names, onpage, router, spelling, spoken, styles, window_actions

    dice = random.Random(21)
    modules = dict(mind=mind, intent=intent, names=names, router=router, window_actions=window_actions, onpage=onpage, styles=styles, spoken=spoken, likeness=likeness, browser_actions=browser_actions)
    said = phrases()
    own = {name: made(module, 12, seed=n) for n, (name, module) in enumerate(modules.items())}
    everything = list(dict.fromkeys([*said, *spoiled(said, 500), *(t for texts in own.values() for t in texts)]))
    dice.shuffle(everything)
    commands = "open {a}|close {a}|switch to {a}|go to {a}|open {a} and maximize it|open {a} and type hello there|minimize {a}|play {a}|play {a} on youtube|search for {a}|search {s} for {a}|{a} on {s}|open {a} and|open {a} in chrome|show me {a}|restore {a}|move {a} to the other monitor|snap {a} to the left|close all tabs except {a}|scroll down in {a}|click {a}|open {a}'s chat|the {a} button|maximize {a} and scroll down|start {a} please|okay can you open the {a} app|full screen {a}|download https://example.com/{s}.pdf|find {a} on yt music|open the first {a}|play some {a}|play the song called {a}|play the latest video by {a}".split("|")
    things = [*PEOPLE[:14], "notepad", "paint", "gmail", "youtube", "youtube music", "edge", "the browser", "it", "this", "this tab", "the calculator", "whatsapp", "reddit.com", "powershell", "settings", "zoom", "midnight rain", "files", "word", "budget.xlsx", "the second one", "Newton", "wi-fi", "the video", "chat gpt", "my mail", "google maps", "example dot com"]
    sites = ["google", "youtube", "youtube music", "wikipedia", "spotify", "bing"]
    built = [dice.choice(commands).replace("{a}", dice.choice(things)).replace("{s}", dice.choice(sites)) for _ in range(2200)]
    texts = list(dict.fromkeys([*built, *everything]))
    single = ["mind.agreed", "mind.refused", "mind.nod", "mind.bare", "mind.tidy", "mind.quick", "mind.obvious", "mind.after_opening", "mind.only_opens", "intent.destination", "intent.sensitive", "intent.strong", "intent.act", "intent.read_only", "names.request", "names._norm", "router.parse", "router.polite_tail", "browser_actions.intent", "window_actions.clean", "window_actions.deaf", "window_actions.parse_clause", "window_actions.others", "window_actions.plan", "window_actions.local", "window_actions.leaves", "window_actions._plain", "window_actions.starts_request", "window_actions.unclear", "window_actions._named", "onpage.wish", "onpage.clear", "onpage._told", "onpage._plain", "styles.called", "styles.chosen", "styles.wish", "spoken.read_out", "spoken.told", "spoken.parts", "spoken.begins", "spoken.secret", "spoken._spelled", "spoken.wants", "likeness.aloud", "likeness.bones", "likeness._sounds"]
    for full in single:
        module, _, name = full.partition(".")
        function, first = getattr(modules[module], name), own[module]
        for text in [*first, *said, *texts]:
            if len(notes.cases[full]) >= WANTED[full]:
                break
            function(mind.bare(text) if name in ("agreed", "refused", "nod") else text)
    for text in texts[:2600]:
        notes.add("window_actions.plan with router", [text, there()], window_actions.plan(text, router.parse))
        for over, paused in ((False, False), (False, True), (True, False)):
            mind.opening(text, over, paused)
    # shortcuts
    parts = [*mind.KEYS, *mind.MARKS, *mind._KEY_NAMES, *mind.NUMBERS, *"abcx17", "ctrl", "control", "shift", "alt", "windows", "win", "num pad", "f", "arrow", "plus", "the", "key", "foo"]
    for _ in range(1500):
        text = dice.choice(["+", " ", " + ", " plus "]).join(dice.choice(parts) for _ in range(dice.randint(1, 4))) + dice.choice(["", "", "", " twice", " three times", " x5", " 60 times", ", once", "."])
        mind.keys(text), mind.keys(text, True)
    # what the model answers
    kinds, args = [*sorted(mind.KINDS)], ["Notepad", "up", "down", "Buy milk\\nCall the plumber", "{notes}", "ctrl+s", "enter", "40%", "volume 40", "reload", "next", "google: train times", "Asha Rao", "Send", "Delete the file", "TASK: Send hi to Asha", '"hello"', "", "what", "Add milk", "to the Gmail", "https://example.com", "the note. Do not send it.", "Write that I am late, but don't send it yet"]
    for _ in range(900):
        reply = dice.choice(["\n", "\n", " / "]).join(dice.choice(["", "1. ", "- ", "`"]) + dice.choice([*kinds, "Note", "and then"]) + dice.choice([" ", " ", ": ", " = "]) + dice.choice(args) for _ in range(dice.randint(1, 5)))
        words = dice.choice(said)
        told = mind.parse(reply, words)
        for step in told.steps:
            mind.command(step), mind.describe(step)
        mind.unasked(told.steps, dice.choice(["open the chat with Mina", "write to Asha on whatsap", "join the call", "telegram", ""]) + " " + words)
        mind.sending([mind.Step("do", dice.choice(["Write hi to Asha. Do not send it.", "Reply that I am late, without sending it", "Tell Tom hello and don't send", "Draft a mail"]))], words)
        mind.rest(mind.Reply([mind.Step(dice.choice(["app", "site"]), dice.choice(["Notepad", "Calculator", "gmail"]))]), dice.choice([words, "Open the calculator and add up 120 and 45", "Open notepad. Write three lines about rain", "open gmail and send a mail to Tom"]))
        mind.look(mind.Reply([mind.Step(dice.choice(["say", "ask"]), dice.choice(["I can't tell from the window. Which mug?", "Sorry, I cannot see your screen.", "It is three o'clock"]))]), words)
        mind.own(" ".join(dice.sample(said, 3)), dice.choice(["Write a list with milk", "Send it to Asha", "clear the list", words]))
    for step in [mind.Step(k, a) for k in kinds for a in args] + [mind.Step("point", "x", said="click there"), mind.Step("run", "scroll down")]:
        mind.command(step), mind.describe(step)
    states = ["todo", "active", "waiting", "done", "unsure", "failed", "skipped"]
    for _ in range(300):
        plan = [mind.Step(dice.choice(kinds), dice.choice(args), dice.choice(states), dice.choice(said)) for _ in range(dice.randint(0, 4))]
        mind.context(dice.choice([*said, ""]), plan=plan, before=[(dice.choice(said), "done")][: dice.randint(0, 1)], front=dice.choice(["", "Notepad"]), others=dice.choice([(), ("Edge", "Mail")]), notes=dice.choice(["", "about rain"]), asked=dice.choice(["", "Which one?"]), problem=dice.choice(["", "It is closed."]), unseen=dice.choice(["", "Asha"]), now=dice.choice(["", "Friday 14:05"]), facts=dice.choice([(), ["Their name is Asha"]]))
    # yes and no
    answers = ["yes", "yes please", "no", "no don't", "okay search for it", "yes delete it", "delete the other one", "I am allowing this", "sure, go ahead", "not now", "shut it down", "yes pay it", "pay", "turn down the music", "never", "search for it", "send it", "yes replace it", "looks good", "stop", "சரி", "हाँ", "வேண்டாம்", "maybe", "the second one", "it is", "buy it now", "restart it please"]
    questions = ["Shall I search for it?", "Shall I delete the file “a.txt”?", "Shall I send “hi” to Asha?", "Which one?", "Shall I pay 40 euros?", "This restarts the PC. Shall I?", "Shall I close Notepad without saving?", "I can't find “Midnight Rain” on this page. Shall I search for it?", "Shall I shut down the PC?", ""]
    wants = ["", "ask", "pay", "buy", "delete", "shut down", "sign out", "deaf", "allow", "restart"]
    for answer in answers:
        for question in questions:
            mind.answers(answer, question)
            for want in wants[:: 3]:
                key = mind.bare(answer)
                intent.named(key, want), intent.only_names(key, want, question), intent.differs(key, want, question), intent.word(want, question)
            intent.fill_answer(dice.choice(["click the Save button", "go to Downloads", "open the latest file"]), dice.choice([question, "I could not verify a unique enabled button. Which section is it in?", "Which window or control do you mean?"]), answer)
            onpage.answered(f"play Midnight Rain\nYou asked: {question}\nThe user answered: {answer}")
    for now in ["no, the second one", "actually, Documents", "I meant the pdf", "make that jazz", "the third instead", "no, open Notepad", "instead play Yellow", "scratch that, tomorrow", *said[::9]]:
        for before in ["go to Downloads", "open the latest file", "play Midnight Rain", "search youtube for cats", "please open the folder Music", "write a note"]:
            intent.correct(now, before)
    # names
    for a in PEOPLE:
        for b in dice.sample(PEOPLE, 14):
            names.sounds_like(a, b), names.joined(a.replace(" ", ""), b), names.joined(a, b, True), names.alike(a, b), names.alike(a, b, True)
            likeness._same(a, b), likeness._nearly(a, b), window_actions.similarity(a, b)
            names._fit(a, b + dice.choice(AFTER_NAME), dice.choice([names.ROW, names.TEXT, names.LINK]))
        for word in a.split():
            names._sound(names._norm(word)), names._sound(word)
    area = (0, 0, 640, 800)
    spoken_names = [*PEOPLE, "Asher Rao", "Asharau", "Kaveen Enna", "Meerasha", "Pria", "save", "the", "Nore"]
    for _ in range(700):
        rows, name, what = screen(dice), dice.choice(spoken_names), dice.choice(["", "", "chat", "button", "link", "field", "tab", "exact", "item"])
        names._answers(rows, name, area, what), names.equals(rows, name, area, what)
        if dice.random() < 0.3:
            names.writing_place(rows, area)
        after = [*rows, dict(title=dice.choice(["Discard your draft?", "Do you want to save changes to a.txt?", "Sent.", "Really?"]), kind=names.TEXT, rect=(200, 200, 200, 20), enabled=True, selected=False)]
        after += [dict(title=t, kind=names.BUTTON, rect=(200 + 60 * n, 240, 50, 20), enabled=True, selected=False) for n, t in enumerate(dice.sample(["Discard", "Keep", "Cancel", "Yes", "No", "Close", "Save"], dice.randint(0, 4)))]
        names.question(rows, after)
    # an ear that is not sure
    for _ in range(600):
        words = [(w, dice.choice([0.99, 0.97, 0.8, 0.5])) for w in dice.choice([f"open {dice.choice(spoken_names)}'s chat", f"play {dice.choice(spoken_names)}", f"call {dice.choice(spoken_names)} now", dice.choice(said)]).split()]
        some = dice.sample([*PEOPLE, "Tu Mil Jaaye", "Midnight Rain", "Add to cart Buy now", "The Silver Lines Official Video"], 12)
        likeness.alike(some, words)
        for fits in ("_same", "_nearly"):
            found = [likeness._with(words, name, lambda heard, name, sure: getattr(likeness, fits)(heard, name)) for name in some]
            notes.add("likeness._with", [words, some, fits], found)
    # the window that somebody means, and what it asks
    for title in ["Inbox (3) - Mail - Personal - Microsoft Edge", "Untitled - Notepad", "YouTube Music and 4 more pages - Microsoft​ Edge", "ChatGPT", "a — b | c", ""]:
        window_actions._title_parts(title)
    asks = [window_actions._question(name, text, buttons) for name in ("Notepad",) for text in ("Do you want to save changes?", "Leave site", "", "my password is tiger77!X") for buttons in (["Save", "Don't Save", "Cancel"], ["&Yes", "&No"], ["Yes", "No", "Cancel"], ["Leave", "Stay"], ["OK"], ["Discard", "Keep open", "Cancel"])]
    for question in [*asks, "Do you mean Notepad?"]:
        for answer in ["save it", "don't save", "do not save it", "leave it open", "yes", "no", "discard it", "cancel", "keep it", "close without saving", "never mind", "stay", "ok"]:
            window_actions.answered(answer, question)
            text = f"close notepad and open edge\nYou asked: {question}\nThe user answered: {answer}"
            notes.add("window_actions.continuation", [text, there()], window_actions.continuation(text, router.parse))
    for question in ['Do you mean "Notepad"?', "Which window do you mean?"]:
        for answer in ["yes", "no", "the second", "Paint", "cancel", "yes that one"]:
            text = f"minimize the pad\nYou asked: {question}\nThe user answered: {answer}"
            notes.add("window_actions.continuation", [text, there()], window_actions.continuation(text, router.parse))
    for text, title in [("348*27", "Display is 9,396"), ("10/4", "Display is 2.5"), ("1-5", "Display is −4"), ("2*3", "Display is 7"), ("1/3", "Display is 0.3333333333333333"), ("9+9", "Total 18")]:
        router.shows(title, text)
    for why in ["Esc was pressed", "you took over", "nothing", "The scan was incomplete", "the window in front changed", *said[::20]]:
        router.reason_code(why)
    # what is played
    links = ["https://music.youtube.com/watch?v=abc&list=RD1", "https://www.youtube.com/watch?v=xyz", "https://open.spotify.com/track/12", "https://open.spotify.com/album/9", "https://example.com/@tara", "https://ads.example.com/x", "https://music.youtube.com/playlist?list=PL1", "https://vimeo.com/123456789", "https://soundcloud.com/tara/silver-lines", "https://soundcloud.com/tara", "https://example.com/search?q=1", "https://music.apple.com/us/album/x/12?i=5", "music.youtube.com/browse/MPREb_1", "https://example.com", "https://example.com/watch/episode/3"]
    for link in links:
        onpage.sort(link), browser_actions.host_in(link), browser_actions.host_in(link + " and more")
        for other in links:
            onpage._shows(link, other), onpage._shows(link.replace(".com/", ".com/de/"), other)
    titles = ["Midnight Rain", "Tara Quill - Silver Lines (Official Video)", "Silver Lines", "Housewife", "Play Midnight Rain 3 minutes, 22 seconds Tara Quill", "Parsley · Song · Ada Finch", "Best of 2024", "Hymn for the Rain ft. Omar", "Play", "Play button", "Tara Quill", "Two Suns 4 days ago"]
    for _ in range(400):
        rows, y = [], 60
        for _ in range(dice.randint(1, 9)):
            kind = dice.choice([onpage.LINK, onpage.LINK, onpage.LINK, onpage.BUTTON])
            rows.append(dict(title=dice.choice(titles), kind=kind, rect=(dice.choice([60, 60, 110]), y, dice.choice([40, 200]), 30), enabled=True, selected=False, value=dice.choice(links) if kind == onpage.LINK else ""))
            y += dice.choice([0, 0, 34, 60])
        found = onpage.items(rows, (0, 0, 900, 700))
        for ask in ("play Midnight Rain", "play silver lines by Tara Quill", "play the second one", "play the last video", "play this playlist", "play some music", "play him for the rain here", "play Tara Quill", "play the album"):
            if (wish := onpage.wish(ask)) and dice.random() < 0.5:
                chosen = onpage.find(found, wish, dice.choice(["", "Best of 2024 - Example"]))
                if len(chosen) > 1:
                    onpage._several(wish, chosen, found, "")
    for ask in own["onpage"][:200] + ["play Midnight Rain", "play some jazz", "play the video cats on youtube", "play the movie Rain", "play the movie Rain on youtube", "play zoom", "play this"]:
        if wish := onpage.wish(ask):
            onpage.looking(wish), onpage.looking(wish, "https://open.spotify.com/x")
    # styles
    from ffdrive import tongues

    codes = [*tongues.LANGUAGES, *(code + "-latn" for code in tongues.LANGUAGES), "", "xx"]
    for code in codes[:-1]:
        styles.name(code), styles.label(code), styles.known(code), styles.told(code, dice.choice(codes), dice.choice(["", "friendly", "short", "own:like a pirate"]))
    for code in tongues.LANGUAGES:
        styles.choices(code)
    for way in [*styles.TONES, "own:", "own:be “kind”  and brief", "own:" + "long " * 60, "nothing"]:
        styles.tone(way)
    for text in ["reply in Tanglish please", "say it in Hindi", "write it in tamil", "in english", *own["styles"][:80]]:
        for before in ([], ["reply in tanglish"], ["Hindi please", "ok"], ["say it in English"]):
            styles.again(text, before, dice.choice(["", "ta-latn", "en", "hi"]))
    # what is read out
    letters = [*spelling.WORDS, *spelling.DIGITS, "capital", "at", "dot", "underscore", "Tiger", "blue", "bird", "77", "482917", "T", "i", "double", "dash", "Harbour", "H", "omar", "example", "com", "4 8 2"]
    leads = ["my password is ", "the code is ", "", "user name ", "it's ", "type ", "my pin is ", "Netflix password: ", "card number ", "email ", "no, "]
    tails = ["", "", ", log me in", " and press enter", " in the password field", " please", " that's it"]
    for _ in range(1600):
        text = dice.choice(leads) + " ".join(dice.choice(letters) for _ in range(dice.randint(1, 7))) + dice.choice(tails)
        spoken.told(text), spoken.characters(text, dice.choice(["", "password", "code", "user", "pin"])), spoken.parts(text + dice.choice(["", " and my password is tiger 77", ", the code is 4 8 2 9"])), spoken.secret(text), spoken._spelled(text), spoken.begins(dice.choice(leads))
        spoken.answer(text, dice.choice(["password", "code", "user", "pin", "card"]), dice.choice(["What is your password?", "Please say your e-mail and password.", ""]), dice.choice(["", "", "tiger 77", "t i g e r"]))
    for text in [*said, "எனக்கு தெரியல", "tiger எழுபத்தி ஏழு", "मुझे नहीं पता", "forget it", "what is my password", "I don't want that"]:
        spoken.answer(text, dice.choice(["password", "code"]), "What is your password?", dice.choice(["", "tiger 77", "I do not know"]))
    for text in ["Please say your password.", "What is the code from your phone?", "Shall I enter the code?", "Which card shall I use?", "Your e-mail address and password?", "Say the PIN. I type it.", "Tell me your user name", "Do you know your password?", "What's the CVV?", "Give me the password manager's name"]:
        spoken.wants(text), spoken.wants("One moment. " + text)
