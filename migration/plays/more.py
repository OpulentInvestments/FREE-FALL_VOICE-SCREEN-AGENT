"""Whole tasks once more: what the first set of pieces (eyes.py) does not reach. Found by looking which lines of the Python app never ran."""

from plays import BUTTON, CHECK, COMBO, CUSTOM, DOC, EDIT, LINK, MENU, OPTION, ROW, TEXT, browser, piece, row, rule, win
from plays import eyes as first
from plays.desk import do_work  # noqa: F401
from plays.eyes import (
    APPS,
    BAR,
    BARS,
    BOX,
    CHAT,
    CONSOLE,
    FILES,
    FILM,
    FORM,
    HOME,
    ITEMS,
    LINKS,
    LIST,
    MAILS,
    MANY,
    PLANNER,
    PLANS,
    RISKS,
    RISKY,
    SENT,
    SHELL,
    SILENT,
    SITES,
    STARTS,
    TRAY,
    WRITING,
    buttons,
    edge,
    notepad,
    whatsapp,
)

OUT = []


def play(title, windows, pages, task, answers, rules=(), apps=APPS, **args):
    stage = {key: args.pop(key) for key in ("front", "sites", "later", "playing", "own", "taskbar", "screen", "cursor", "volume") if key in args}
    OUT.append((title, piece(windows, pages=pages, rules=list(rules), apps=apps, **stage), "work", dict(task=task, answers=answers, **args)))


def plan(title, task, answers, rules=PLANS, pages=PLANNER, **more):
    play(title, [edge()], pages, task, answers, rules, **more)


def goes(title, task, answers, rules=STARTS, windows=None, pages=(), **more):
    play(title, windows or [edge()], dict(MANY, pane=dict(rows=CONSOLE), **dict(pages)), task, answers, rules, sites=more.pop("sites", SITES), **more)


# ---- a window whose list tells enough, so that no picture goes along
FULL = [row(f"Chapter {n}: what the town was like", ROW, 20, 90 + 46 * n, 940, 40) for n in range(12)]
BOOK = dict(home=dict(rows=FULL), next=dict(rows=[row("The end", TEXT, 20, 120, 940, 300), *FULL[:6]]))
TURNS = [rule("click Chapter 3: what the town was like", dict(page=[11, "next"]))]
plan("the list is enough", "Open chapter 3", ["click Chapter 3: what the town was like\ndone: It is open.", "done: It is open."], TURNS, BOOK)
plan("the list is not enough", "Open chapter 3", ["look", "click at 200,240", "done: It is open."], TURNS, BOOK)
plan("a place although no picture went along", "Open chapter 3", ["click at 200,240", "click at 200,240", "done: It is open."], TURNS, BOOK)
plan("draw where nobody sees", "Mark it", ["draw m box: 100,100 to 300,200", "draw m box: 100,100 to 300,200\ndone: It is marked."], TURNS, BOOK)
plan("a colour needs the picture", "Click the blue line", ["click at 200,240", "done: It is open."], TURNS, BOOK)
plan("the same twice needs the picture", "Open chapter 5", ["click Chapter 5: what the town was like"] * 4, TURNS, BOOK)
plan("a picture was needed here a moment ago", "Open chapter 3", ["click at 200,240", "done: It is open."], TURNS, BOOK, memo=dict(sighted=["msedge.exe|planner"]))
plan("a task that takes too long", "Open chapter 3", ["wait"] * 9, TURNS, BOOK, seconds=9)
play("the whole screen in a smaller picture", [edge(rect=(0, 0, 1920, 1080))], dict(home=dict(rows=[*buttons("One", "Two"), row("", CUSTOM, 100, 300, 1600, 700)])), "Click the green thing", ["click at 640,400", "write a at 100,100: Here\ndone: There."], [rule("click ", dict(value=[11, "One", "x"]))], screen=[0, 0, 1920, 1080], cursor=[900, 500])
play("a window beside the edge of the screen", [edge(rect=(200, 100, 1200, 780))], dict(home=dict(rows=buttons("One", "Two", x=240, y=300))), "Show me the red one", ["write a at -100,20 color red: Here\ndone: There."], ())
plan("a hidden taskbar is told", "Open the form", ["click New event", "done: ok"], taskbar=[3, True])

# ---- circles
SAME = [row(name, BUTTON, 40 + 160 * n, 140) for n, name in enumerate(("Billing", "Speed", "Home", "Help"))]
ALIKE = dict(home=dict(title="Home", rows=SAME), a=dict(title="Billing", rows=SAME), b=dict(title="Speed", rows=SAME))
ROUNDS = [rule("click Billing", dict(title=[11, "Billing"])), rule("click Speed", dict(title=[11, "Speed"])), rule("click Help", dict(title=[11, "Help"]))]
plan("in circles between two places that look alike", "Look around", ["click Billing", "click Speed"] * 9, ROUNDS, ALIKE)
plan("three in turn", "Look around", ["click Billing", "click Speed", "click Help"] * 6, ROUNDS, ALIKE)
plan("the way goes on through a part of the circle", "Look around", [*["click Billing", "click Speed"] * 3, "click Home", "click Billing", "done: ok"], ROUNDS, ALIKE)

# ---- while the answer is still being written
SLOW = dict(pace=25, thinks=6.0)
plan("the first line is done early", "Create an event", ["click New event #2\nsay: I open the form for you now, one moment please, it will be there\n", "done: The form is open."], **SLOW)
plan("the pointer sets out early", "Save it", ["click Save #5\nsay: That is saved now, and I will tell you more about it in a moment\n", "done: ok"], pages=dict(PLANNER, home=dict(rows=FORM)), **SLOW)
plan("the pointer sets out to a place", "Click the red save", ["click at 100,267: Save\nsay: That is saved now, and I will tell you more about it in a moment\n", "done: ok"], pages=dict(PLANNER, home=dict(rows=FORM)), **SLOW)
plan("the pointer sets out to nothing", "Save it", ["click Nothing #40\nsay: That is saved now, and I will tell you more about it in a moment\n", "done: ok"], pages=dict(PLANNER, home=dict(rows=FORM)), **SLOW)
plan("a place is clicked early", "Click the green field", ["click at 700,500: the field\nsay: I have clicked the green field for you, one moment please\n", "done: ok"], [rule("click ", dict(value=[11, "Search", "x"]))], **SLOW)
plan("many lines early", "Look at it", ["hover Today #3\npress down\nscroll down\nscroll down\nsay: I look at all of it for you, one moment please, it takes a while\n", "done: ok"], pages=dict(home=dict(rows=[*HOME, *LIST[3:]], far=0.0)), **SLOW)
plan("the pointer alone early", "Show the hint", ["hover Today #3\nsay: I look at all of it for you, one moment please, it takes a while\n", "done: ok"], **SLOW)
goes("an app is opened early", "Open Notepad and write buy milk", ["open Notepad\ntype: buy milk, and bread, and all of that\n", "done: ok"], **SLOW)
goes("a known site is opened early", "Open YouTube please", ["open youtube.com\nsay: I open YouTube for you now, one moment please\ndone: YouTube is open.", "done: ok"], **SLOW)
goes("an unknown app is not opened early", "Open something", ["open Photoshop\nsay: I open it for you now, one moment please, it takes a while\n", "done: ok"], **SLOW)
goes("the taskbar is not opened early", "Open the taskbar", ["open taskbar\nsay: I open it for you now, one moment please, it takes a while\n", "done: ok"], **SLOW)
plan("a drawing begins early", "Mark it", ["draw a line: 100,100 200,200 300,100\ndraw b circle: 300,300 radius 40\nwrite c at 200,200: Hello\nand more of it\nsay: That is all of it for now, I think\ndone: There."], **SLOW)
plan("a button that saves is not pressed early", "Save it", ["type Title: Dentist\nclick Save\nsay: It is saved now, one moment please, there it is\n", "done: ok"], pages=dict(PLANNER, home=dict(rows=FORM)), **SLOW)
plan("a language is set early", "Always answer in Tamil", ["always answers: Tamil\nalways messages: Hinglish\nsay: From now on I do that, and I remember it for good\ndone: ok"], memo=dict(context="They have named Tamil a moment ago as well."), **SLOW)
goes("one text in another language is no setting", "Write hi in Tamil", ["always answers: Tamil\ntype Search #6: hi", "done: ok"], memo=dict(context="They have named Tamil a moment ago as well."))
plan("words while a line was done early", "Create an event", ["click New event #2\nsay: I open the form for you now, one moment please, it will be there\n", "click Cancel", "done: ok"], later=[[4.2, [dict(voice="hold")]], [4.7, [dict(voice="said no, go back")]]], **SLOW)
paper, PAPER = notepad()
PAPERS = dict(MANY, paper=PAPER)
LONG = "note: The clinic\\n" + "".join(f"- see [link {n}] for point number {n}\\n" for n in range(1, 9)) + "\ndone: The note is there."
play("a long note with links is typed while it is written", [edge()], PAPERS, "Write it down", [LONG, "done: ok"], STARTS, memo=dict(links=[[n, f"Point {n}", f"https://clinic.example/{n}"] for n in range(1, 8)]), pace=60, thinks=6.0)
play("a long note and no notepad comes", [edge()], PAPERS, "Write it down", [LONG, "done: ok"], (), pace=60, thinks=6.0)
play("a long text in a page", [edge("post", "Post 7")], PAPERS, "Write a comment about the sea", ["type: " + "The sea is large and blue and full of fish today. " * 5 + "\ndone: It is written.", "done: ok"], (), pace=60, thinks=5.0)
OUT[-1][1]["pages"]["post"] = dict(rows=[row("Comment", EDIT, 40, 200, 500, 200, value="", focused=True), *buttons("Post", "Cancel", y=440)])
play("words while a long text appears", [edge("post", "Post 7")], PAPERS, "Write a comment about the sea", ["type: " + "The sea is large and blue and full of fish today. " * 5 + "\ndone: It is written.", "done: ok"], (), pace=60, thinks=5.0, later=[[3.6, [dict(voice="hold")]], [4.0, [dict(voice="said that is enough")]]])
OUT[-1][1]["pages"]["post"] = dict(rows=[row("Comment", EDIT, 40, 200, 500, 200, value="", focused=True), *buttons("Post", "Cancel", y=440)])

# ---- the user speaks
TALE = "I will be a little late because the train has stopped somewhere between two towns and nobody knows when it goes on again"
play("words while it types slowly", [whatsapp()], dict(chat=dict(rows=CHAT), sent=dict(rows=SENT)), "Tell Asha Rao why I am late", [f"type {BOX}: {TALE}", f"type {BOX}: I am late\nclick Send", "done: Sent."], [rule("click Send", dict(page=[31, "sent"]))], later=[[1.9, [dict(voice="hold")]], [2.4, [dict(voice="said shorter please")]]])
play("a noise while it types slowly", [whatsapp()], dict(chat=dict(rows=CHAT), sent=dict(rows=SENT)), "Tell Asha Rao why I am late", [f"type {BOX}: {TALE}", f"type {BOX}: I am late\nclick Send", "done: Sent."], [rule("click Send", dict(page=[31, "sent"]))], later=[[1.9, [dict(voice="hold")]], [2.4, [dict(voice="go")]]])
play("stop while it types slowly", [whatsapp()], dict(chat=dict(rows=CHAT), sent=dict(rows=SENT)), "Tell Asha Rao why I am late", [f"type {BOX}: {TALE}"], later=[[1.9, [dict(voice="stop")]]])
plan("the ring is broken off", "Delete this mail", ["click Delete", "done: I left it."], RISKY, RISKS, later=[[1.4, [dict(voice="hold")]], [1.8, [dict(voice="said No, leave it")]]])
plan("the ring is broken off by a noise", "Delete this mail", ["click Delete", "click Delete", "done: It is deleted."], RISKY, RISKS, later=[[1.4, [dict(voice="hold")]], [1.6, [dict(voice="go")]]])
plan("stop while the ring runs", "Delete this mail", ["click Delete"], RISKY, RISKS, later=[[1.4, [dict(voice="stop")]]])
for at in (1.02, 1.05, 1.08):
    plan(f"a noise at {at} while the pointer is on its way", "Create an event", ["click New event", "done: ok"], later=[[at, [dict(voice="hold")]], [at + 0.3, [dict(voice="go")]]])
    plan(f"words at {at} while the pointer is on its way", "Create an event", ["click New event", "click New event", "done: ok"], later=[[at, [dict(voice="hold")]], [at + 0.3, [dict(voice="said and make it quick")]]])
    plan(f"stop at {at}", "Create an event", ["click New event"], later=[[at, [dict(voice="stop")]]])
plan("a code comes while the ai thinks", "Sign me in", ["click New event", "click Title", "done: ok"], later=[[3.4, [dict(voice="secret code 482913")]]])
plan("a password comes while the ai thinks", "Sign me in", ["click Password", "done: ok"], (), dict(home=dict(rows=WRITING)), later=[[2.4, [dict(voice="secret password marigold")]]])
plan("words that were not meant, after something was done", "Create an event", ["click New event", "none", "none", "done: ok"], later=[[2.2, [dict(voice="said yes mum I am coming")]]])
plan("words that were not meant, and the answer from before counts", "Create an event", ["click New event", "none", "done: ok"], later=[[0.9, [dict(voice="said yes mum I am coming")]]])
plan("half a sentence in between", "Create an event", ["click New event", "more", "done: ok"], later=[[2.2, [dict(voice="said and then the")]]])
plan("half a sentence and the rest of it", "Create an event", ["click New event", "more", "click Cancel", "done: ok"], later=[[2.2, [dict(voice="said and then the")]], [5.0, [dict(voice="said back again")]]])
plan("words at the very beginning", "Create an event", ["click New event", "done: ok"], later=[[0.0, [dict(voice="said quickly")]]])
plan("the answer is late although nothing was said", "Create an event", ["click New event", "done: ok"], thinks=4.0, later=[[1.0, [dict(voice="hold")]], [1.4, [dict(voice="go")]]])
plan("somebody speaks for very long", "Create an event", ["click New event", "done: ok"], thinks=2.0, later=[[2.0, [dict(voice="speaks")]]])

# ---- buttons and what they did
plan("an app that falls silent a moment later", "Save it", ["click Save it", "done: It is saved."], [rule("click Save it", dict(later=[0.4, [dict(silent=[41, 3.0])]]), dict(later=[3.6, [dict(title=[41, "Saved"]), dict(drop=[41, "Save it"])]]))], dict(tool=dict(rows=buttons("Save it", "Undo", "Help", "Pages"))))
OUT[-1][1]["windows"], OUT[-1][1]["front"] = [win(41, "Drawing", "draw.exe", page="tool")], 41
CLOCK = [[0.35 * n, [dict(drop=[11, f"0:{9 + n:02d} / 2:15"]), dict(row=[11, row(f"0:{10 + n:02d} / 2:15", TEXT, 40, 300)])]] for n in range(1, 40)]
plan("only the clock goes on, again and again", "Start it", ["click Play", "click Play", "done: It plays."], (), dict(home=dict(rows=[*buttons("Play", "Next", "Queue"), row("0:10 / 2:15", TEXT, 40, 300)])), later=CLOCK)
plan("a button that never stands still", "Open the form", ["click New event", "done: ok"], later=[[0.95 + 0.1 * n, [dict(shift=[11, "New event", 0, 12 if n % 2 else -12])]] for n in range(60)])
plan("the last window goes", "Close it", ["click Leave", "done: It is closed."], [rule("click Leave", dict(gone=11))], dict(home=dict(rows=buttons("Leave", "Stay", "Help"))))
plan("the window goes and the model gives up", "Close it", ["click Leave", "stuck: It is gone.", "stuck: It is gone."], [rule("click Leave", dict(gone=11))], dict(home=dict(rows=buttons("Leave", "Stay", "Help"))))
goes("another window comes by itself", "Create an event", ["click New event", "open Edge", "done: ok"], windows=[edge(), whatsapp()], later=[[1.0, [dict(front=31)]]])
goes("another window comes before a key", "Go down", ["press down\npress up", "type: hello", "select: hello", "done: ok"], windows=[edge(), whatsapp()], later=[[0.6, [dict(front=31)]], [2.2, [dict(front=11)]], [3.4, [dict(front=31)]]])
play("a window over it that may not be moved", [win(94, "Keys", "keepass.exe", rect=(20, 120, 260, 200), float=True), edge()], PLANNER, "Open the form", ["click New event", "done: ok"], PLANS, front=11)
play("the X of the window", [edge(others=[("Mail", "https://mail.example/", "kept")])], PLANNER, "Close this", ["click at 980,20: Close", "done: The tab is closed."], ())
play("the X of an app", [whatsapp(), edge()], dict(MANY), "Close it", ["click at 980,20: X", "done: It is closed."], ())
plan("the mouse of the user is somewhere else", "Do both", ["click Today", "click Next week", "done: ok"], (), later=[[2.0, [dict(pointer=[900, 600])]]])
plan("a claim that the screen does not prove", "Go to the 1st post", ["click Share\ndone: The post is there now.", "done: Only a picture is open."], [rule("click Share", dict(row=[11, row("Close lightbox", BUTTON, 800, 160)]))], dict(home=dict(rows=LINKS)))
plan("an error after a click", "Save it", ["click Today\ndone: Today is chosen.", "done: It did not work."], [rule("click Today", dict(row=[11, row("Error: the date is invalid", TEXT, 40, 400, 300)]))])
plan("a claim that it is paused", "Pause it", ["click Today\ndone: The song is paused."], [rule("click Today", dict(select=[11, "Today"]))], playing=[dict(source="Edge", state="Paused", title="Silver Lines", artist="")])
plan("a claim that it plays and nothing does", "Play Silver Lines", ["click Today\ndone: Silver Lines is playing.", "done: Nothing plays."], [rule("click Today", dict(select=[11, "Today"]))])
plan("numbers that stand nowhere", "How many are there?", ["click Today\ndone: There are 17 of them.", "done: There are some."], [rule("click Today", dict(select=[11, "Today"]))])
plan("a link while the page is still coming", "Open the first post", ["press f5", "wait", "done: ok"], (), dict(home=dict(rows=LINKS)), sites=[dict(url="https://planner.example/", title="Planner", page="home", takes=6.0)])
STRIP = win(12, "", "msedge.exe", cls="Chrome_WidgetWin_1", rect=(0, 676, 330, 700), page="strip", owner=11, pid=110, popup=True)
WEB = dict(home=dict(rows=LINKS), strip=dict(rows=[row("https://planner.example/post/7", TEXT, 0, 678, 300, 20)]), menu=dict(rows=[row("Copy", MENU, 320, 640, 200, 40), row("Paste it here", MENU, 320, 690, 200, 40), row("example text", TEXT, 320, 740, 200, 30)]), post=dict(title="Post 7", rows=[row("All of the post", TEXT, 40, 140, 400)]))
plan("the address of a link at the lower edge", "Click it", ["hover The first post #2", "click Unfollow #3", "done: ok"], [rule("click Unfollow", dict(later=[0.3, [dict(gone=12)]]))], WEB)
OUT[-1][1]["windows"].append(STRIP)
MENU_ = win(13, "", "msedge.exe", cls="Chrome_WidgetWin_1", rect=(300, 620, 560, 790), page="menu", owner=11, pid=110, popup=True)
plan("a menu that hangs over the edge of the window", "Paste it", ["right Reply", "click Paste it here", "done: ok"], [rule("right Reply", dict(add=MENU_)), rule("click Paste it here", dict(gone=13), dict(row=[11, row("hello", TEXT, 40, 400)]))], WEB)
plan("a menu that does not answer", "Paste it", ["right Reply", "done: ok"], [rule("right Reply", dict(add=dict(MENU_, silent=9000)))], WEB)
plan("a control beside the window", "Click it", ["click Far #4", "done: ok"], (), dict(home=dict(rows=[*buttons("One", "Two"), row("Far", BUTTON, 999, 690, 170, 36)])))
plan("a button of the browser that is hidden", "Go back", ["click Back", "done: ok"], [rule("click Back", dict(page=[11, "kept"]))])
plan("a link in a window that is not in front any more", "Open the first post", ["click The first post #2", "done: ok"], [rule("click The first post", dict(page=[11, "post"]))], WEB)
plan("the second click of one picture hits the X", "Click both dots", ["click at 300,400\nclick at 990,10", "done: ok"], ())
plan("the second click of one picture is outside", "Click both dots", ["click at 300,400\nclick at 300,500\nclick at 300,600", "done: ok"], [rule("click ", dict(value=[11, "Search", "x"]))])

# ---- forms without a sign, a second time
FORMS = dict(PLANNER, home=dict(rows=FORM))
plan("enter after a silent form", "Save Dentist", ["type Title: Dentist\nclick Save", "press enter", "done: ok"], SILENT, FORMS)
plan("only looking changes nothing", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", "done: Dentist is saved.", "type Title: x", "pick Day: Friday", "press ctrl+s", "click Save", "type: x", "drag at 100,100 to 300,300", "drag Title to Day", "drag at 100,100 to 200,200 to 300,100", "stuck: I cannot see it.", "stuck: no"], check=["unseen"] * 3), SILENT, FORMS)
plan("only looking and enter", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", "done: Dentist is saved.", "press ctrl+enter", "done: Dentist is saved."], check=["unseen"] * 3), SILENT, FORMS)
ADDED = [rule("click Add", dict(value=[11, "Add an item", ""]), dict(row=[11, row("1 more", TEXT, 500, 300)]))]
plan("the check does not find what was added", "Add milk", dict(see=["type Add an item: milk\nclick Add\ndone: Milk is added.", "done: Milk is added."], check=["no: There is no milk"] * 3), ADDED, ITEMS)
EMPTY = dict(home=dict(rows=[row("Add an item", EDIT, 40, 140, 300, 34, value=""), *buttons("Add to cart", "Save", y=200), row("Lamp 1,200", TEXT, 40, 170)]))
CART = [rule("click Add to cart", dict(row=[11, row("In the cart", TEXT, 500, 300)]))]
plan("added twice after a check that failed", "Put the lamp into the cart", dict(see=["type Add an item: x\nclick Save", "click Add to cart", "done: The lamp is there.", "click Add to cart", "click Save", "click Save", "click Save", "done: ok"], check=["no: The cart is empty", "no: The cart is empty", "yes"]), CART, EMPTY)
plan("a click in a list that shows it already", "Open the first", dict(see=["type Add an item: x\nclick Save", "done: ok", "click Bread", "done: ok"], check=["no: nothing"]), (), dict(home=dict(rows=[row("Add an item", EDIT, 40, 140, 300, 34, value=""), *buttons("Save", y=200), row("Bread", ROW, 40, 300, 300, 40)])))
plan("the check says how it is now", "Turn it on", dict(see=["type Add an item: x\nclick Save", "click Bread\ndone: Bread is on.", "done: Bread is on.", "done: Bread is off."], check=["Bread -> check box Bread\nyes", "Bread -> check box Bread\nyes", "Bread -> check box Bread\nyes"]), SILENT, ITEMS)
OUT[-1][1]["pages"] = dict(home=dict(rows=[*ITEMS["home"]["rows"][:1], *buttons("Save", y=140, x=360), *ITEMS["home"]["rows"][2:]]))
plan("the check wants a picture", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", "done: Dentist is saved."], check=["look", "yes: it is there"]), SILENT, FORMS)
plan("the ai does not explain why", "Open it", dict(see=["stuck: It requires an account."], explain=["error: the model did not answer"]))

# ---- to whom it goes, and yes or no
def chat(title, task, answers, rows=CHAT, rules=None, **more):
    rules = [rule("click Send", dict(page=[31, "sent"])), rule("press enter", dict(page=[31, "sent"]))] if rules is None else rules
    play(title, [whatsapp()], dict(chat=dict(rows=rows), sent=dict(rows=SENT)), task, answers, rules, **more)


ASKS = dict(ways=dict(asks_first=True))
chat("a name with one word more", "Tell Asha I am late", [f"type {BOX}: I am late\nclick Send", "click Send", "done: ok"], yes=[True], **ASKS)
chat("two who are called alike", "Tell Asha Iyer I am late", [f"type {BOX}: I am late\nclick Send", "click Send", "done: ok"], yes=[True], **ASKS)
chat("a name that is not on this chat", "Tell Vikram I am late", [f"type {BOX}: I am late\nclick Send", "click Send", "done: ok"], yes=[True], **ASKS)
chat("nobody is named", "Send it", ["click Send", "click Send", "done: ok"], yes=[True], **ASKS)
chat("the box has no name on it", "Send hello", ["type Type a message: hello\npress enter", "done: ok"], rows=[row("Omar", BUTTON, 300, 90, 300, 40), row("hi", TEXT, 300, 200), row("Type a message", EDIT, 300, 640, 500, 40, value=""), row("Send", BUTTON, 820, 640, 90, 40)], yes=[True], **ASKS)
chat("the cursor goes somewhere else meanwhile", "Tell Asha Rao hi", [f"type {BOX}: hi\npress enter", "done: ok"], rows=[*CHAT, row("Search", EDIT, 10, 60, 200, 30, value="")], rules=[], yes=[True], later=[[2.4, [dict(page=[31, "sent"])]]], **ASKS)
chat("sending twice", "Tell Asha Rao hi", [f"type {BOX}: hi\nclick Send", f"type {BOX}: hi", f"type {BOX}: hi\nclick Send", "done: ok"], yes=[True, True], memo=dict(story=['click "Send": it was about to be done']), **ASKS)
play("a mail says it in its own field", [win(43, "Mail", "olk.exe", page="mail")], dict(mail=dict(rows=[row("To", EDIT, 40, 100, 500, 30, value="ravi@town.example"), row("Subject", EDIT, 40, 140, 500, 30, value="Lunch"), row("Message body", DOC, 40, 180, 700, 300, value=""), *buttons("Send", "Discard", y=500)]), out=dict(rows=[row("Your mail is out", TEXT, 40, 100, 300)])), "Mail Ravi that lunch is at one", ["type Message body: Lunch is at one.\nclick Send", "done: The mail is out."], [rule("click Send", dict(page=[43, "out"]))])
plan("ask first and it looks another way", "Delete this mail", ["click Delete", "done: ok"], RISKY, RISKS, yes=[True], later=[[1.5, [dict(drop=[11, "Inbox"]), dict(row=[11, row("Archive", TEXT, 40, 100)])]]], **ASKS)
plan("ask first with a form", "Submit it", ["type Name: Mira\nclick Submit", "done: ok"], (), dict(home=dict(rows=[row("Name", EDIT, 40, 140, 300, 34, value=""), row("Search", EDIT, 40, 180, 300, 34, value="x"), *buttons("Submit", y=240)])), yes=[True, True], **ASKS)
plan("a line that reads out a mail", "Open the mail", ["click Yes please delete my account as soon as you can", "click Ok thanks", "done: ok"], (), dict(home=dict(rows=[row("Yes please delete my account as soon as you can", ROW, 40, 140, 500, 40), row("Buy more of it now and save", ROW, 40, 200, 500, 40), row("Ok thanks", ROW, 40, 260, 500, 40)])))
plan("a choice that costs something", "Look at the plans", ["pick Plan: Delete everything", "done: ok"], (), dict(home=dict(rows=[row("Plan", COMBO, 40, 140, 300, 34, value="Free"), *buttons("Next", y=240)])))
plan("what is to be deleted may not be pressed", "Delete this mail", ["click Delete", "done: ok"], RISKY, dict(RISKS, home=dict(rows=[row("Inbox", TEXT, 40, 100), row("Delete", BUTTON, 999, 698, 170, 36), *buttons("Archive", "Reply")])))
play("delete with shift", [win(43, "Mail", "olk.exe", page="home")], MAILS, "Delete the mail from Ravi for good", ["press shift+delete", "done: It is deleted."], [rule("press shift+delete", dict(page=[43, "less"]))])
play("ctrl d in a mail app", [win(43, "Mail", "olk.exe", page="home")], MAILS, "Delete it", ["press ctrl+d", "done: It is deleted."], [rule("press ctrl+d", dict(page=[43, "less"]))])
play("delete in a field", [win(43, "Form", "form.exe", page="home")], dict(home=dict(rows=[row("Name", EDIT, 40, 140, 300, 34, value="x", focused=True)])), "Empty it", ["press ctrl+a\npress delete", "done: ok"])
play("space on a button that weighs", [win(44, "Question", "tool.exe", page="ask", rect=(300, 200, 700, 420))], dict(ask=dict(rows=[row("Delete the file?", TEXT, 320, 260, 300), dict(row("Delete", BUTTON, 320, 340), focused=True), row("Cancel", BUTTON, 460, 340)])), "What does it ask?", ["press space", "done: ok"], ())
play("enter in a small question", [win(44, "Question", "tool.exe", page="ask", rect=(300, 200, 700, 420))], dict(ask=dict(rows=[row("Delete the file?", TEXT, 320, 260, 300), row("Delete", BUTTON, 320, 340), row("Cancel", BUTTON, 460, 340)]), gone=dict(rows=[row("Empty", TEXT, 320, 260)])), "Delete the file", ["press enter", "done: ok"], [rule("press enter", dict(page=[44, "gone"]))])
play("save in another app", [win(41, "Drawing", "draw.exe", page="tool")], dict(tool=dict(rows=buttons("Brush", "Undo", "Help"))), "Save it", ["press ctrl+s\ndone: Saved.", "done: Saved."], ())
_, OPEN = notepad("tea")
play("a note that stays unsaved", [win(21, "*ideas.txt - Notepad", "notepad.exe", page="paper")], dict(paper=OPEN), "Save it", ["press ctrl+s\ndone: Saved.", "done: It is not saved."], [rule("press ctrl+s", dict(value=[21, "x", "y"]))])
plan("a form is saved by keys", "Add Dentist on Friday", dict(see=["click New event", "type Title: Dentist\npress ctrl+enter", "pick Day: Friday\npress ctrl+enter", "done: ok"], proof=["wrong: Day has Monday", "ok"]), [*PLANS, rule("press ctrl+enter", dict(page=[11, "kept"]))])
plan("enter behind the title saves", "Add Dentist", dict(see=["click New event", "type Title: Dentist\npress enter", "done: ok"], proof=["wrong: no day", "ok"]), [*PLANS, rule("press enter", dict(page=[11, "kept"]))])
SEALED = [row("Name", EDIT, 40, 140, 300, 34, value=""), row("Password", EDIT, 40, 190, 300, 34, sealed=True, value=""), *buttons("Submit", y=250)]
plan("a form with a password is not looked over by others", "Sign up as Mira", ["type Name: Mira\nclick Submit", "done: It wants more."], (), dict(home=dict(rows=SEALED)))

# ---- texts
def text(title, task, answers, rules=(), rows=WRITING, **more):
    play(title, [edge()], dict(home=dict(rows=rows), kept=dict(rows=[row("Thank you", TEXT, 40, 140)])), task, answers, rules, **more)


text("a text is kept, and a line is added", "Say in it that Tom has checked it", ["type About: Checked by Tom", "done: It is written."])
text("a text is replaced when they ask for it", "Replace the text with hello", ["type About: Hello", "done: It says hello."])
text("a new version of a text", "Make it better", ["type About: This is a draft.\\nIt has two good lines.", "done: It is better."])
text("one more line for a text", "Add a line", ["add About: The third line", "done: ok"])
text("words are marked and written over", "Change two to three", ["click About", "select: two\ntype: three\ndone: It says three.", "done: It says three."])
text("words that are not there cannot be marked", "Change four to three", ["click About", "select: four\ntype: three", "done: There is no four."])
text("a field that takes nothing", "Write Mira", ["type Name: Mira", "done: It does not take it."], rows=[row("Name", EDIT, 40, 140, 300, 34, value="", enabled=False), *buttons("Next", y=200)])
text("a field that keeps what it has", "Write Mira", ["type Name: Mira", "done: It does not take it."], rows=[row("Name", EDIT, 40, 140, 300, 34, value="fixed", readonly=True), *buttons("Next", y=200)])
text("a field beside the window", "Write Mira", ["type Name: Mira", "done: ok"], rows=[row("Name", EDIT, 999, 698, 300, 34, value=""), *buttons("Next", y=200)])
text("where the cursor is, in a password field", "Write it", ["click Password", "type: marigold", "done: It is filled."])
text("a password field that cannot be reached", "Write it", ["type Password: marigold", "done: ok"], rows=[row("Password", EDIT, 999, 698, 300, 34, sealed=True, value=""), *buttons("Next", y=200)])
text("a password field that loses the cursor", "Write it", ["type Password: marigold", "done: ok"], [rule("click Password", dict(page=[11, "home"]))])
text("a number for a code", "My number is that", ["type Enter number here: 987650012", "done: ok"], rows=[row("Enter number here", EDIT, 40, 140, 300, 34, value=""), *buttons("Send OTP", y=200)], memo=dict(context="Now it is noon in the country IN."))
text("a list that opens nothing", "Choose Peru", ["pick Far: Peru", "done: ok"], rows=[row("Far", COMBO, 999, 698, 300, 34, value="India"), *buttons("Next", y=200)])
LISTED = win(14, "", "msedge.exe", cls="x", rect=(40, 510, 340, 640), page="list", owner=11, pid=110, popup=True)
text("a list in a window of its own", "Choose Chile", ["pick Country: Chile", "done: ok"], [rule("click Country", dict(add=LISTED), dict(front=11)), rule("press enter", dict(value=[11, "Country", "Chile"]), dict(gone=14))])
OUT[-1][1]["pages"]["list"] = dict(rows=[row(name, OPTION, 40, 510 + 30 * n, 300, 28) for n, name in enumerate(("Chile", "China", "India"))])
text("another choice than was wanted is there", "Choose 1:30am", ["pick Start: 1:30am", "done: ok"], [rule("click Start", dict(row=[11, row("1:30am", OPTION, 40, 300)])), rule("click 1:30am", dict(value=[11, "Start", "11:30am"]), dict(drop=[11, "1:30am"]))], rows=[row("Start", COMBO, 40, 140, 300, 34, value="9:00am"), *buttons("Next", y=200)])
text("a choice that says more", "Choose 2:30am", ["pick Start: 2:30am (1 hr)", "done: ok"], [rule("click Start", dict(row=[11, row("2:30am (1 hr)", OPTION, 40, 300)])), rule("click 2:30am (1 hr)", dict(value=[11, "Start", "2:30am"]), dict(drop=[11, "2:30am (1 hr)"]))], rows=[row("Start", COMBO, 40, 140, 300, 34, value="9:00am"), *buttons("Next", y=200)])

# ---- a window for commands
def shell(title, task, answers, rules=(), rows=CONSOLE, **more):
    memo = dict(more.pop("memo", {}), permitted=["powershell.exe", "windowsterminal.exe", "app:powershell"])
    play(title, [win(51, "Windows PowerShell", "windowsterminal.exe", cls="CASCADIA_HOSTING_WINDOW_CLASS", page="pane")], dict(pane=dict(rows=rows)), task, answers, rules, memo=memo, **more)


shell("a command that never ends", "Install it", ["type: tool install\npress enter", *["wait"] * 25], [rule("press enter", dict(value=[51, "Pane", "Downloading 4"]))])
shell("many lines came out", "List it", ["type: dir\npress enter", "done: ok"], [rule("press enter", dict(value=[51, "Pane", "\n".join(f"file number {n} in this folder" for n in range(80)) + "\nPS C:\\>"]))])
shell("its place cannot be reached", "Install it", ["type command line: tool", "type: tool", "done: ok"], rows=[dict(CONSOLE[0], focused=True), dict(CONSOLE[1], rect=[999, 699, 100, 60], focused=False)])
play("a window for commands without a place for them", [win(51, "Windows PowerShell", "powershell.exe", page="pane")], dict(pane=dict(rows=buttons("One", "Two"))), "Go on", ["press enter", "done: ok"], memo=dict(permitted=["powershell.exe"]))

# ---- waiting and watching
plan("it is waited for something", "Wait for it", ["wait", "wait", "wait", "done: It is there."], later=[[6.0, [dict(page=[11, "kept"])]]])
plan("it is waited for ever", "Wait for it", ["wait"] * 75)
plan("nothing is there to wait for", "Wait for it", ["wait", "done: ok"])
OUT[-1][1]["windows"], OUT[-1][1]["front"] = [win(60, "Program Manager", "explorer.exe", cls="Progman", rect=(0, 0, 1280, 800))], 60
plan("something is watched for a while", "Follow the ball", ["watch: the ball"] * 4 + ["done: ok"], pages=dict(home=dict(rows=[], films=[[100, 100, 600, 400]])))
OUT[-1][1]["windows"][0]["exe"] = "ball.exe"

# ---- small windows on top
def small(title, task, answers, rules=(), rect=None, more=(), **args):
    play(title, [*more, dict(FILM, rect=rect or FILM["rect"]), edge()], dict(PLANNER, film=dict(rows=[row("Pause", BUTTON, 820, 480, 40, 40), row("Close", BUTTON, 960, 404, 30, 30)])), task, answers, rules, front=11, **args)


small("a small window is moved and sized", "Move it", ["small window: away", "small window: bigger", "small window: smaller", "small window: top left", "small window: left", "small window: close", "done: ok"], [rule("close 81", dict(later=[0.4, [dict(gone=81)]]))])
small("a small window that stays where it is", "Move it", ["small window: top left", "small window: close", "done: ok"], [rule("close 81", dict(value=[81, "x", "y"]))])
OUT[-1][1]["windows"][0]["stubborn"] = True
small("two small windows", "Open the form", ["click New event", "done: ok"], PLANS, rect=(20, 120, 320, 320), more=[dict(FILM, hwnd=82, title="Timer", rect=(700, 500, 900, 600), pid=820)])
small("a small window that is gone already", "Pause it", ["click Pause", "done: ok"], (), later=[[1.0, [dict(gone=81)]]])
small("a small window under another one", "Pause it", ["click Pause", "done: ok"], (), more=[dict(FILM, hwnd=82, title="Timer", rect=(800, 460, 900, 560), pid=820, page="timer")])
small("words before the button of a small window", "Pause it", ["click Pause", "click Pause", "done: ok"], [rule("click Pause", dict(page=[81, "none"]))], later=[[1.04, [dict(voice="hold")]], [1.5, [dict(voice="said the film, I mean")]]])

# ---- the pen
plan("frames, rings and arrows at controls", "Show me all of it", ["draw a box: #2\ndraw b circle: #3\ndraw c line: #4\ndraw d arrow: #5\nwrite d at #5: Here\nwrite e at #2 capsule: The first\\none\ndraw f circle: #1\ndone: There."])
EDGES = dict(home=dict(rows=[row("Left up", BUTTON, 2, 90, 60, 60), row("Right down", BUTTON, 900, 660, 98, 38), row("Wide", BUTTON, 5, 300, 990, 60), row("Dot", CHECK, 600, 200, 24, 24, toggle=0)]))
plan("words and arrows at the edges", "Show me all of it", ["write a at #2: Up here\nwrite b at #3: Down here with some more words\nwrite c at #4: Over all of it\ndraw d arrow: #2\ndraw e arrow: #3\ndraw f arrow: #4\ndraw g circle: #5\nwrite g at #5: A dot\ndone: There."], (), EDGES)
plan("a control that is gone, and one that nobody has", "Show me", ["click Today\ndraw a box: #4\nwrite b at #44: Here", "draw c box: #44", "done: ok"], [rule("click Today", dict(drop=[11, "Next week"]), dict(value=[11, "Search", "x"]))])
plan("a control that moved is still found", "Show me", ["click Today\ndraw a box: #4\nwrite b at #4: Here\ndone: There.", "done: ok"], [rule("click Today", dict(shift=[11, "Next week", 60, 80]), dict(value=[11, "Search", "x"]))])
plan("the pen in a picture that counts to a thousand", "Show me the red one", ["draw a circle: 300,400 radius 50\ndraw b box: 100,100 to 300,200\ndraw c line: 0,0 500,500 999,999\nclick at 100,223", "drag at 100,100 to 900,900", "done: ok"], (), ways=dict(sight="norm1000"))
plan("words that change", "Change it", ["write spot: Now it says this\nwrite spot at 300,300: And here\nwrite spot color blue: Blue\nwrite way at 100,100: Words with the name of a line\ndraw spot box: 100,100 to 200,200\nchange that: size 50\nchange way: normal\ndone: ok"], memo=dict(ink=[dict(kind="text", name="spot", text="Hello", x=300, y=200, size=24, color="white", capsule=False, chosen=True, bold=True, italic=True, font="Georgia"), dict(kind="line", name="way", points=[[10, 10], [200, 100]], width=3, filled=False, color="red"), dict(kind="circle", name="sun", x=100, y=100, radius=30, width=3, filled=True, color="gold"), dict(kind="box", name="house", x=400, y=400, w=100, h=80, width=3, filled=False, color="navy")]))
plan("nothing is drawn", "Change it", ["change it: blue", "erase it\ndone: ok"])

# ---- going somewhere
goes("a song on a site that is open already", "Open YouTube and play Silver Lines", ["done: ok"], before=[["begin", "youtube", "Open YouTube"]])
goes("words while the site is searched", "Open YouTube and search for sea songs", ["done: ok"], before=[["begin", "youtube", "Open YouTube"]], later=[[1.2, [dict(voice="said only the new ones")]]])
goes("an app is open and that was long ago", "Open Notepad and write hi", ["done: ok"], before=[["begin", "notepad", "Open Notepad"], ["wait", 25.0]])
goes("an app is still on its way when the task is there", "Open Spotify", ["done: ok"], before=[["begin", "spotify", "Open Spotify", True]])
goes("an app comes too late", "Open Settings", ["done: ok"], [rule("open explorer.exe shell:AppsFolder\\Settings!App", dict(later=[0.3, [dict(add=win(95, "Loading", "host.exe", page="home"))]]))], before=[["begin", "settings", "Open Settings"]])
goes("a window that was asked for, and more to do", "Go to WhatsApp and tell Asha hi", ["done: ok"], before=[["begin", "window:31", "Go to WhatsApp"]], windows=[edge(), whatsapp()])
goes("a window that is gone", "Go to WhatsApp", ["done: ok"], before=[["begin", "window:77", "Go to WhatsApp"], ["begin", "minimize:77", "Minimize it"]])
goes("the second of two windows before the sentence ends", "Go to the second Edge window", ["done: ok"], before=[["begin", "window:12", "Go to the second Edge window"]], windows=[edge(), edge("kept", "Mail", "https://mail.example/", hwnd=12)])
goes("a page that leads somewhere else", "Open Gmail", ["done: ok"], before=[["begin", "gmail", "Open Gmail"]], sites=[dict(url="https://mail.google.com/", title="Welcome", page="kept", takes=12.0)])
goes("the first look at a window that may not be used", "Go on", ["done: ok"], windows=[win(96, "Vault", "keepass.exe", page="home")], before=[["prepare"], ["wait", 0.5], ["prepare", True]])
goes("the first look, and then another window", "Go on", ["done: ok"], windows=[edge(), whatsapp()], before=[["prepare"], ["wait", 1.0]], later=[[0.7, [dict(front=31)]]])
goes("the first look, and nothing has changed", "Go on", ["done: ok"], before=[["prepare"], ["wait", 0.5], ["prepare", True], ["wait", 0.5]])
goes("the first look at a page that is coming", "Go on", ["done: ok"], windows=[edge("post", "Untitled")], before=[["prepare"], ["wait", 0.5]])
goes("the first look at a film", "Go on", ["click Search", "done: ok"], before=[["prepare"], ["wait", 0.5]], pages=dict(home=dict(rows=HOME, films=[[500, 300, 300, 200]])))
goes("the first look at a film that ends", "Go on", ["click Search", "done: ok"], before=[["prepare"], ["wait", 1.0]], pages=dict(home=dict(rows=HOME, films=[[500, 300, 300, 200]])), later=[[0.6, [dict(row=[11, row("Replay", BUTTON, 500, 520)])]]])
goes("an app and a page before it", "Open Notepad after that", ["click Today\nopen Notepad", "done: ok"])
goes("a link that was kept", "Open what you found", ["open [link 3]", "done: ok"], memo=dict(links=[[3, "The help", "https://planner.example/help"]]))
goes("a link of the list by its number", "Open the first post", ["open link 2", "done: ok"], pages=dict(home=dict(rows=LINKS)))
goes("one more window of an app that has only one", "Open the other session", ["open other Whats App 2", "open different WhatsApp", "done: ok"], windows=[edge(), whatsapp()])
goes("an app that guards passwords", "Open KeePass Password Safe", ["open keepass password safe", "done: ok"], [rule("open explorer.exe shell:AppsFolder\\KeePass!App", dict(later=[0.4, [dict(add=win(97, "Keys", "keepass.exe", page="home"))]]))], apps=[*APPS, ["keepass password safe", "KeePass!App"]], yes=[True])
goes("an app that is called otherwise", "Open Settings", ["open Settings", "done: ok"], [rule("open explorer.exe shell:AppsFolder\\Settings!App", dict(later=[0.3, [dict(add=win(95, "Loading", "host.exe", page="home"))]]))])
goes("an app that stays behind", "Go to WhatsApp", ["open WhatsApp", "done: ok"], windows=[edge(), whatsapp(stubborn=True)])
goes("a site behind a path that nobody said", "Go to Cloudstar", ["open cloudflare.com/sign-up/now", "open cloudflare.com", "done: ok"])
goes("google and not google maps", "Open Google", ["open google.com", "open google maps", "done: ok"], windows=[edge(others=[("Google Maps", "https://www.google.com/maps", "kept"), ("cats - Google Search", "https://www.google.com/search?q=cats", "form")])])
goes("a tab without an address", "Open YouTube", ["open youtube", "done: ok"], windows=[edge(others=[("YouTube", "", "videos")])])
goes("a site in a window that is put away", "Open YouTube", ["open youtube", "done: ok"], windows=[edge(), edge("videos", "YouTube", "https://www.youtube.com/", hwnd=12, minimised=True)])
goes("a site in a window that stays away", "Open YouTube", ["open youtube", "done: ok"], windows=[edge(), edge("videos", "YouTube", "https://www.youtube.com/", hwnd=12, minimised=True, stubborn=True)])
goes("a site in a window that does not answer", "Open YouTube", ["open youtube", "done: ok"], windows=[edge(), edge("videos", "YouTube", "https://www.youtube.com/", hwnd=12, silent=9000)])
goes("the address bar does not come", "Open the help", ["open https://planner.example/help", "done: ok"], [rule("press ctrl+l", dict(value=[11, "x", "y"]))])
goes("no browser is there", "Open YouTube", ["open youtube", "done: ok"], windows=[whatsapp()])
goes("a browser that stays behind", "Open YouTube", ["open youtube", "done: ok"], [rule("open msedge.exe https://www.youtube.com/", dict(later=[0.5, [dict(title=[11, "YouTube"])]]))], windows=[whatsapp(), edge()])
goes("a site that never comes", "Open YouTube", ["open youtube", "done: ok"], sites=[dict(url="https://www.youtube.com/", title="YouTube", page="videos", takes=30.0)])
goes("a site that leads to another one", "Open YouTube", ["open youtube", "done: ok"], [rule("open msedge.exe https://www.youtube.com/", dict(visit="https://consent.example/"))])
goes("a search that is only opened", "Search for cats", ["search: cats", "done: The search page is open."])
goes("a tab that does not close", "Close this tab", ["close tab", "done: ok"], [rule("press ctrl+w", dict(value=[11, "x", "y"])), rule("close tab Planner", dict(value=[11, "x", "y"]))], windows=[edge(others=[("Mail", "https://mail.example/", "kept")])])
goes("a window that asks before it closes", "Close this window", ["close", "done: It asks something."], [rule("close 31", dict(add=win(32, "Close?", "whatsapp.root.exe", pid=310, rect=(200, 200, 600, 400), page="ask")))], windows=[whatsapp(), edge()], pages=dict(ask=dict(rows=buttons("Leave", "Stay", x=220, y=300))))
goes("a window that takes its time to close", "Close this window", ["close", "done: ok"], [rule("close 31", dict(later=[0.6, [dict(gone=31)]]))], windows=[whatsapp(), edge()])
goes("the right tabs are closed", "Close all tabs other than News", ["click Close others", "done: Only News is open.", "done: Only News is open."], [rule("click Close others", dict(untab=[11, "YouTube Music"]), dict(untab=[11, "Mail"]))], windows=[browser(11, ("YouTube Music", "https://music.youtube.com/", "menu"), ("Mail", "https://mail.example/", "kept"), ("News", "https://news.example/", "menu"), active=2)], pages=dict(menu=dict(rows=buttons("Close others", "Refresh", "Pin"))))
goes("all but the one in front", "Close all tabs except this one", ["click Close others\ndone: Only this one is open.", "done: ok"], [rule("click Close others", dict(untab=[11, "News"]), dict(untab=[11, "Mail"]))], windows=[browser(11, ("YouTube Music", "https://music.youtube.com/", "menu"), ("Mail", "https://mail.example/", "kept"), ("News", "https://news.example/", "menu"), active=2)], pages=dict(menu=dict(rows=buttons("Close others", "Refresh", "Pin"))))

# ---- the taskbar
def bar(title, task, answers, windows=None, rules=SHELL, pages=(), bars=BAR, **more):
    play(title, [*(windows or [edge(), whatsapp()]), bars], dict(BARS, **dict(pages)), task, answers, rules, **dict(dict(taskbar=[3, False]), **more))


AWAY = dict(BAR, rect=[0, 798, 1280, 846])
bar("a hidden taskbar comes by its key", "Open the taskbar", ["open taskbar\ndone: ok"], rules=[rule("press win+t", dict(gone=70), dict(add=BAR))], bars=AWAY, taskbar=[3, True])
bar("a hidden taskbar comes by the pointer", "Open the taskbar", ["open taskbar\ndone: ok"], rules=(), bars=AWAY, taskbar=[3, True], later=[[2.6, [dict(gone=70), dict(add=dict(BAR, page="bar"))]]])
bar("a hidden taskbar that stays away", "Open the taskbar", ["open taskbar", "done: ok"], rules=(), bars=dict(AWAY, stubborn=True), taskbar=[3, True])
bar("the taskbar on the left", "Open the taskbar", ["open taskbar\ndone: ok"], taskbar=[0, False])
bar("the taskbar at the top and its icons", "Show the hidden icons", ["open tray", "done: ok"], taskbar=[1, False])
bar("the icons in another language", "Show the hidden icons", ["open tray", "done: ok"], rules=[rule("press enter", dict(add=TRAY))], pages=dict(bar=dict(rows=[row("Start", BUTTON, 400, 756, 40, 40)])))
bar("icons that do not come", "Show the hidden icons", ["open tray", "done: ok"], rules=(), pages=dict(bar=dict(rows=[row("Start", BUTTON, 400, 756, 40, 40)])))
bar("the taskbar over start", "Open the taskbar", ["open taskbar\ndone: ok"], windows=[win(72, "Start", "startmenuexperiencehost.exe", rect=(300, 100, 900, 740), page="start"), edge()], rules=[rule("press escape", dict(gone=72))])
bar("the taskbar is in front already", "Open the taskbar", ["open taskbar\ndone: ok"], front=70)
bar("an app with two windows in the taskbar", "Click Edge in the taskbar", ["open taskbar", "click Microsoft Edge - 2 running windows", "open taskbar", "right WhatsApp - 1 running window", "hover Task View", "done: ok"], windows=[whatsapp(), edge(), edge("kept", "Mail", "https://mail.example/", hwnd=12)], pages=dict(bar=dict(rows=[row("Start", BUTTON, 400, 756, 40, 40), row("Task View", BUTTON, 450, 756, 40, 40), row("WhatsApp - 1 running window", BUTTON, 500, 756, 40, 40), row("Microsoft Edge - 2 running windows", BUTTON, 550, 756, 40, 40)])))
bar("the pointer over an app in the taskbar", "Show WhatsApp in the taskbar", ["open taskbar", "hover WhatsApp - 1 running window", "hover Nothing #30", "done: ok"])
bar("an app in the taskbar that stays behind", "Click WhatsApp in the taskbar", ["open taskbar", "click WhatsApp - 1 running window", "done: ok"], windows=[edge(), whatsapp(stubborn=True)])
play("a list of the taskbar that is gone", [win(73, "Jump list", "explorer.exe", cls="x", cloaked=True, page="home"), edge()], PLANNER, "Open the form", ["click New event", "done: ok"], PLANS)

# ---- reading
MARKED = [row("Name", EDIT, 40, 140, 300, 34, value="Mira Rao"), row("Password", EDIT, 40, 190, 300, 34, sealed=True, value="marigold"), row("Mira Rao is signed in", TEXT, 40, 240, 300), row("Your code is 482913", TEXT, 40, 280, 300)]
plan("what stands in fields is not read out", "What is it about?", dict(see=["read: what it is about", "done: ok"], page=["A page to sign in"]), (), dict(home=dict(rows=MARKED)))
plan("a page with very much on it", "Tell me all", dict(see=["read: all", "read: all of it\ndone: That is all.", "done: That is all."], page=["\n".join(f"- point number {n} of this very long page, with some words behind it" for n in range(200))] * 3), (), dict(home=dict(rows=LINKS)))
plan("keep the page in front", "Keep this page", ["keep page: the town\ndone: Kept."])
plan("scroll at a place", "Scroll in the red list", ["scroll at 200,300 down 8\nscroll at 5000,300 up\ndone: ok", "done: ok"], (), dict(home=dict(rows=LIST, far=10.0)))
plan("scroll to the end of a list, and a noise", "Scroll to the end", ["scroll Person 3 to the bottom", "scroll to the end\ndone: ok"], (), dict(home=dict(rows=LIST, far=10.0)), later=[[1.03, [dict(voice="hold")]], [1.3, [dict(voice="go")]]])
MORE = [row(f"Person {n}", ROW, 40, 120 + 40 * n, 400, 36) for n in range(13)]
plan("a list that gets more while it is scrolled", "Open the chat with Zoe Hart", ["find: Zoe Hart", "done: ok"], [rule("scroll down", dict(drop=[11, "Person 0"]), dict(row=[11, row("Person 13", ROW, 40, 640, 400, 36)]), times=1), rule("scroll down", dict(drop=[11, "Person 1"]), dict(row=[11, row("Zoe Hart", ROW, 40, 640, 400, 36)]))], dict(home=dict(rows=MORE)))
MONTH = [cell for week in range(6) for cell in [row(f"Week {week}", ROW, 40, 120 + 60 * week, 840, 58), *[row(f"{week * 7 + day}", first.ROW, 42 + 119 * day, 122 + 60 * week, 116, 54) for day in range(7)]]]
plan("a month is not scrolled for years", "Find Dentist", ["find: Dentist", "done: ok"], (), dict(home=dict(rows=MONTH)))
TWO = [cell for n in range(9) for cell in (row(f"Name {n}", ROW, 40, 120 + 40 * n, 200, 36), row(f"Date {n}", ROW, 300, 120 + 40 * n, 200, 36))]
plan("a list with two columns", "Find Dentist", ["find: Dentist", "done: ok"], (), dict(home=dict(rows=TWO)))

# ---- pictures
def game(title, task, answers, rules=(), films=(), rows=(), **more):
    play(title, [win(61, "Tiles", "tiles.exe", page="game")], dict(game=dict(rows=list(rows), films=list(films))), task, answers, rules, **more)


BLOCK = dict(row=[61, row("", CUSTOM, 380, 280, 60, 60)])
game("lines that hang together", "Draw a corner", ["drag at 100,100 to 300,100\ndrag at 300,100 to 300,300\ndrag at 300,300 to 100,300 to 100,100", "drag at 500,500 to 600,600\npress ctrl+z\ndrag at 600,600 to 500,500", "done: ok"], [rule("drag  > ", BLOCK)])
game("the same drawing until it gives up", "Draw a house", ["drag at 200,300 to 400,300", "drag at 200,310 to 400,300", "drag at 400,300 to 205,300", "drag at 200,300 to 400,300", "drag at 201,300 to 400,300", "drag at 202,300 to 400,300", "drag at 203,300 to 400,300"], [rule("drag  > ", dict(shift=[61, "", 3, 7]))], rows=[row("", CUSTOM, 380, 280, 60, 60)])
game("the same swipe in a game", "Play the game", ["drag at 200,300 to 400,300"] * 7 + ["done: ok"], [rule("drag  > ", dict(shift=[61, "", 3, 7]))], rows=[row("", CUSTOM, 380, 280, 60, 60)])
game("a drag outside of the picture", "Move it", ["drag at 200,300 to 4000,300", "drag at 200,300 to 995,5", "done: ok"])
game("it looks different where the drag begins", "Move it", ["drag at 200,300 to 400,300", "done: ok"], later=[[0.7, [dict(row=[61, row("", CUSTOM, 100, 200, 300, 300)])]]])
game("keys while everything moves", "Go left", ["press left", "press a", "click at 850,600", "done: ok"], films=[[100, 100, 500, 400]])
game("a click where everything moves", "Hit it", ["click at 300,300: the ball", "click at 300,300: the ball", "done: ok"], films=[[100, 100, 500, 400]])
game("many clicks of one picture", "Turn all of them", ["click at 100,100\nclick at 200,100\nclick at 300,100\ndrag at 400,100 to 500,100\nclick at 600,100", "done: ok"], [rule("click ", BLOCK), rule("drag  > ", BLOCK)])
play("drag with a noise in between", [win(46, "Papers", "explorer.exe", cls="CabinetWClass", page="home")], FILES, "Move the report", ["drag Report #1 to Archive #2", "drag Report to Nothing #9", "done: ok"], [rule("drag Report > Archive", dict(page=[46, "less"]))], later=[[1.2, [dict(voice="hold")]], [1.5, [dict(voice="go")]]])
play("a drag from under another window", [win(46, "Papers", "explorer.exe", cls="CabinetWClass", page="home")], dict(FILES, home=dict(rows=[row("Report", ROW, 40, 140, 300, 40), row("Archive", ROW, 1100, 300, 100, 40)])), "Move the report", ["drag Report #1 to Archive #2", "done: ok"])

# ---- windows
play("nobody has the keyboard for a moment", [edge(), whatsapp()], PLANNER, "Create an event", ["click New event", "done: ok"], PLANS, front=0, later=[[0.4, [dict(front=11)]]])
play("nobody has the keyboard at all", [edge(minimised=True)], PLANNER, "Create an event", ["click New event", "done: ok"], PLANS, front=0)
play("our own window and nothing to go back to", [win(93, "Settings", "xenode.exe", page="home", pid=990), whatsapp(), edge()], dict(MANY), "Go on", ["done: ok"], own=990)
play("windows that change places", [edge(), whatsapp()], dict(MANY), "Go on", ["press down", "done: ok"], later=[[0.05 * n, [dict(front=11 if n % 2 else 31)]] for n in range(1, 30)])
play("a window that is moved meanwhile", [edge()], PLANNER, "Create an event", ["click New event", "click at 100,157", "done: ok"], PLANS, later=[[0.4, [dict(gone=11), dict(add=edge(rect=(100, 50, 1100, 750)))]]])


# ---- what missed its line at first
def speaks(title, make, words=("hold", "go"), times=(0.86, 0.9, 0.94, 0.98, 1.02, 1.06, 1.1, 1.14, 1.18), gap=0.3):
    """The same at several moments, so that one of them is while the pointer is on its way."""
    for at in times:
        make(f"{title}, {at}", [[at, [dict(voice=words[0])]], *([[round(at + gap, 3), [dict(voice=words[1])]]] if len(words) > 1 else [])])


speaks("a noise while the pointer goes to a button", lambda title, later: plan(title, "Create an event", ["click New event", "done: ok"], later=later))
speaks("words while the pointer goes to a button", lambda title, later: plan(title, "Create an event", ["click New event", "click New event", "done: ok"], later=later), words=("hold", "said the other one"))
speaks("stop while the pointer goes somewhere", lambda title, later: plan(title, "Show it", ["hover Today #3", "done: ok"], later=later), words=("stop",))
speaks("stop while it scrolls to the end", lambda title, later: plan(title, "Scroll to the end", ["scroll to the end", "done: ok"], (), dict(home=dict(rows=LIST, far=10.0)), later=later), words=("stop",), times=(0.9, 0.98, 1.06, 1.14, 1.3))
speaks("another window comes while the pointer is on its way", lambda title, later: goes(title, "Create an event", ["click New event", "done: ok"], PLANS, windows=[edge(), whatsapp()], later=[[at_, [dict(front=31)]] for at_, _ in later[:1]]))
speaks("the button goes away while the pointer is on its way", lambda title, later: plan(title, "Create an event", ["click New event", "done: ok"], later=[[at_, [dict(drop=[11, "New event"])]] for at_, _ in later[:1]]))
speaks("words while a long message is typed", lambda title, later: play(title, [whatsapp()], dict(chat=dict(rows=CHAT), sent=dict(rows=SENT)), "Tell Asha Rao why I am late", [f"type {BOX}: {TALE}", "x", f"type {BOX}: I am late\nclick Send", "done: Sent."], [rule("click Send", dict(page=[31, "sent"]))], later=later), words=("hold", "said shorter please"), times=(1.1, 1.2, 1.3, 1.4, 1.5, 1.6))
speaks("stop while a long message is typed", lambda title, later: play(title, [whatsapp()], dict(chat=dict(rows=CHAT), sent=dict(rows=SENT)), "Tell Asha Rao why I am late", [f"type {BOX}: {TALE}"], later=later), words=("stop",), times=(1.1, 1.3, 1.5))
speaks("words while a site is searched", lambda title, later: goes(title, "Open YouTube and search for sea songs", ["x", "done: ok"], before=[["begin", "youtube", "Open YouTube"]], later=later), words=("said only the new ones",), times=(0.2, 0.5, 0.8, 1.1, 1.4))
plan("a button that runs away", "Create an event", ["click New event", "done: It runs away."], later=[[0.9 + 0.05 * n, [dict(shift=[11, "New event", 0, 5])]] for n in range(90)])
plan("stop while somebody speaks", "Create an event", ["click New event"], later=[[0.95, [dict(voice="speaks")]], [1.6, [dict(voice="stop")]]])
plan("three checks say no", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", *["done: Dentist is saved."] * 4], check=["no: It is nowhere", "no: It is not in the list", "no: Still not"]), SILENT, FORMS)
plan("draw although nobody has seen it", "Help me with chapter 3", ["draw m box: 100,100 to 300,200", "draw m box: 100,100 to 300,200\ndone: There."], TURNS, BOOK)
plan("the pointer cannot set out without a picture", "Help me with chapter 3", ["click at 200,240: Save it\nsay: I have clicked it for you, one moment please, it takes a while\n", "done: ok"], TURNS, BOOK, **SLOW)
plan("it scrolls early", "Scroll down and find Person 12", ["scroll down\nsay: I look for that person now, one moment please, it takes a while\n", "done: ok"], (), dict(home=dict(rows=LIST, far=10.0)), **SLOW)
plan("it scrolls early, and that was all", "Scroll down", ["scroll down\ndone: I have scrolled down for you, and there are many more people there now\n"], (), dict(home=dict(rows=LIST, far=10.0)), **SLOW)
plan("a long text and no field for it", "Write a story", ["type: " + "Once upon a time there was a small house by the sea. " * 5 + "\ndone: ok", "done: ok"], (), pace=60, thinks=5.0)
plan("they stop in the middle of a sentence", "Create an event", ["click New event", "x", "more", "done: ok"], later=[[2.2, [dict(voice="said and then the")]]])
plan("the rest of the sentence comes", "Create an event", ["click New event", "x", "more", "click Cancel", "done: ok"], later=[[2.2, [dict(voice="said and then the")]], [6.0, [dict(voice="said back again")]]])
plan("forget what is known", "Forget that", ["forget 1", "forget 1", "forget 9", "done: ok"], memo=dict(known=["I like coffee", "I live in Pune"]))
plan("only a word on the way", "Create an event", ["now: I look at it", "click New event", "done: ok"])
plan("draw to a number that nobody has", "Show me", ["write b at #44: Here", "done: ok"])
plan("an arrow from a place to a control", "Show me", ["draw a arrow: 600,500 to #3\ndraw b arrow: 20,20 #5\ndone: There."])
goes("the address bar does not come at all", "Open the help of planner", ["open https://planner.example/help", "done: ok"], [rule("press ctrl+l", dict(value=[11, "x", "y"]))])
goes("another session of an app that nobody lists", "Open the other session", ["open Studio 2", "open another Studio", "open the next Studio session 2", "done: ok"], windows=[edge(), win(62, "Town map", "studio.exe", product="Studio", page="home")])
bar("the pointer over an app of the taskbar", "Show WhatsApp in the taskbar", ["open taskbar", "hover WhatsApp - 1 running window #3", "hover Task View #2", "done: ok"])
game("a place that looks different now", "Click it", ["click at 300,300", "click at 300,300", "done: ok"], later=[[0.7, [dict(row=[61, row("", CUSTOM, 100, 200, 300, 300)])]]])
SIDES = [rule("drag  > ", dict(row=[61, row("", CUSTOM, *place)]), times=1) for place in ((60, 60, 300, 80), (262, 200, 76, 200), (60, 270, 300, 60), (400, 400, 300, 300))]
game("lines that begin where the last one ended", "Draw a corner", ["drag at 100,100 to 300,100: a\ndrag at 300,100 to 300,300: b\ndrag at 300,300 to 100,300: c\ndone: ok", "done: ok"], SIDES)
game("a path that begins where the last one ended", "Draw a corner", ["drag at 100,100 to 300,100: a", "done: ok"], SIDES)
game("two paths that hang together", "Draw a corner", ["drag at 100,100 to 200,80 to 300,100\ndrag at 300,100 to 320,200 to 300,300\ndone: ok", "done: ok"], SIDES)
for title, answer in (("drag", "drag at 100,100 to 300,300"), ("path", "drag at 100,100 to 200,200 to 300,100"), ("key", "press delete"), ("text", "type: x"), ("drag a control", "drag Title #2 to Save #5"), ("write", "press ctrl+v")):
    plan(f"only looking: {title}", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", "done: Dentist is saved.", "click Title", answer, "done: Dentist is saved."], check=["unseen"] * 3), SILENT, FORMS)
goes("another window comes before it types", "Write it", ["type: hello", "select: hello", "done: ok"], windows=[edge(), whatsapp()], later=[[0.6, [dict(front=31)]], [2.0, [dict(front=11)]]])
text("a password field at the edge", "Write it", ["type Password: marigold", "done: ok"], rows=[row("Name", EDIT, 40, 100, 300, 34, value=""), row("Password", EDIT, 999, 698, 300, 34, sealed=True, value=""), *buttons("Next", y=200)])
plan("a button of the browser beside a film", "Reload it", ["click Refresh #40", "done: ok"], [rule("click Refresh", dict(page=[11, "kept"]))], pages=dict(PLANNER, home=dict(rows=HOME, films=[[500, 300, 300, 200]])))
small("the second click of one picture lies under a small window", "Click both dots", ["click at 300,400\nclick at 800,500", "done: ok"], ())
goes("an app that takes long, and the task is there", "Open WhatsApp and tell Asha hi", ["done: ok"], [rule("open explorer.exe shell:AppsFolder\\WhatsApp!App", dict(later=[5.0, [dict(add=whatsapp())]]))], before=[["begin", "whatsapp", "Open WhatsApp", True]])
goes("an app that takes long, and nobody hurries", "Open WhatsApp", ["done: ok"], [rule("open explorer.exe shell:AppsFolder\\WhatsApp!App", dict(later=[5.0, [dict(add=whatsapp())]]))], before=[["begin", "whatsapp", "Open WhatsApp"]])
NUMBERS = {f"{name}{n}": dict(title=title, rows=[*first.TABS, *[row(f"{what} {n * 7 + k}", TEXT, 40, 200 + 40 * k) for k, what in enumerate(("tokens", "cents", "questions", "hours", "models"))]]) for name, title in (("a", "Billing"), ("b", "Speed")) for n in range(1, 9)}
COUNTED = [rule(f"click {title}", dict(page=[11, f"{name}{n}"]), times=1) for n in range(1, 9) for name, title in (("a", "Billing"), ("b", "Speed"))]
plan("in circles between pages with other numbers each time", "Check if caching works", ["click Billing", "click Speed"] * 9, COUNTED, dict(home=dict(rows=first.TABS), **NUMBERS))
plan("a part of the circle is the way out", "Check if caching works", [*["click Billing", "click Speed"] * 3, "click Billing", "click Home", "done: ok"], [*COUNTED, rule("click Home", dict(page=[11, "home"]))], dict(home=dict(rows=first.TABS), **NUMBERS))


def all():
    return OUT
