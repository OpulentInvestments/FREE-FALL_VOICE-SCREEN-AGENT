"""Whole tasks: what the model says, what is done with it, and what the model is asked next. The town, its people and all answers are invented.

They follow the tests of the Python app by meaning: test_agent, test_checks, test_facts, test_guard, test_painted, test_open_tabs, test_switching.
"""

from plays import (
    BUTTON,
    CHECK,
    COMBO,
    CUSTOM,
    DOC,
    EDIT,
    LINK,
    MENU,
    OPTION,
    ROW,
    TAB,
    TEXT,
    browser,
    piece,
    row,
    rule,
    win,
)
from plays.desk import do_work  # noqa: F401

SITE = "https://planner.example/"


def edge(page="home", title="Planner", url=SITE, *, hwnd=11, others=(), **more):
    return browser(hwnd, (title, url, page), *others, **more)


def buttons(*names, y=140, x=40, step=190):
    return [row(name, BUTTON, x + step * n, y, 170, 36) for n, name in enumerate(names)]


HOME = [*buttons("New event", "Today", "Next week"), row("Friday", TEXT, 40, 200), row("Search", EDIT, 40, 250, 300, 34, value="")]
FORM = [
    row("Title", EDIT, 40, 140, 400, 34, value=""),
    row("Day", COMBO, 40, 190, 200, 34, value="Monday"),
    row("Start time", COMBO, 260, 190, 200, 34, value="8:30am"),
    *buttons("Save", "Cancel", y=250),
]
DAYS = [row(day, OPTION, 40, 230 + 30 * n, 200, 28) for n, day in enumerate(("Monday", "Tuesday", "Wednesday", "Friday"))]
PLANNER = dict(
    home=dict(rows=HOME),
    form=dict(title="New event", rows=FORM),
    days=dict(title="New event", rows=[*FORM[:3], *DAYS]),
    chosen=dict(title="New event", rows=[FORM[0], dict(FORM[1], value="Friday"), *FORM[2:]]),
    kept=dict(rows=[*HOME, row("Dentist on Friday 8:30am", TEXT, 40, 320, 300)]),
)
PLANS = [
    rule("click New event", dict(page=[11, "form"])),
    rule("click Day", dict(row=[11, DAYS[0]]), dict(row=[11, DAYS[1]]), dict(row=[11, DAYS[3]])),
    rule("click Friday", dict(value=[11, "Day", "Friday"]), *[dict(drop=[11, day]) for day in ("Monday", "Tuesday", "Friday")]),
    rule("click Save", dict(page=[11, "kept"])),
    rule("click Cancel", dict(page=[11, "home"])),
]
CHAT = [
    row("Asha Rao 7:01 pm hello", ROW, 10, 120, 260, 60),
    row("Omar 6:40 pm ok", ROW, 10, 190, 260, 60),
    row("Ravi Menon 5:12 pm thanks", ROW, 10, 260, 260, 60),
    row("Asha Rao", BUTTON, 300, 90, 300, 40),
    row("hello", TEXT, 300, 200, 300),
    row("Type a message to Asha Rao", EDIT, 300, 640, 500, 40, value=""),
    row("Send", BUTTON, 820, 640, 90, 40),
]
SENT = [*CHAT[:4], row("You: see you at five", TEXT, 300, 240, 300), CHAT[5], CHAT[6]]


def whatsapp(**more):
    return win(31, "WhatsApp", "whatsapp.root.exe", rect=(0, 0, 1000, 720), page="chat", cls="WinUIDesktopWin32WindowClass", product="WhatsApp", **more)


def notepad(value="", title="Untitled - Notepad", **more):
    more = dict(dict(rect=(80, 60, 900, 660), page="paper"), **more)
    return win(21, title, "notepad.exe", **more), dict(rows=[row("Text editor", DOC, 90, 120, 780, 500, value=value, focused=True)])


APPS = [["notepad", "notepad.exe"], ["paint", "mspaint.exe"], ["whatsapp", "WhatsApp!App"], ["powershell", "powershell.exe"], ["spotify", "Spotify!App"], ["settings", "Settings!App"]]
OUT = []


def play(title, windows, pages, task, answers, rules=(), apps=APPS, **args):
    """One more piece. What belongs to the stage goes there, the rest to the task."""
    stage = {key: args.pop(key) for key in ("front", "sites", "later", "playing", "own", "taskbar", "screen", "cursor", "volume") if key in args}
    OUT.append((title, piece(windows, pages=pages, rules=list(rules), apps=apps, **stage), "work", dict(task=task, answers=answers, **args)))


def plan(title, task, answers, rules=PLANS, pages=PLANNER, **more):
    play(title, [edge()], pages, task, answers, rules, **more)


# ---- the loop
plan("a click that opens something", "Create a new event", ["click New event #1", "done: The form for a new event is open."])
plan("several lines in one answer", "Create an event called Dentist", ["now: Opening the form\nclick New event\n", "type Title #1: Dentist\nclick Save #4\ndone: Dentist is saved.", "done: Dentist is saved."])
plan("a form with a day", "Add an event called Dentist on Friday", ["click New event", "type Title #1: Dentist\npick Day #2: Friday\nclick Save #4", "done: Dentist is on Friday at 8:30."])
plan("the form is wrong once", "Add Dentist on Friday", dict(see=["click New event", "type Title: Dentist\nclick Save", "pick Day: Friday\nclick Save", "done: It is saved."], proof=["wrong: Day has Monday, it should be Friday", "ok"]))
plan("the form is wrong for ever", "Add Dentist on Friday", dict(see=["click New event", "type Title: Dentist", *["click Save\ndone: Saved."] * 5], proof=["wrong: the day"] * 3))
plan("a new view gives a new list", "Add Dentist", ["click New event #1\ntype Search #5: Dentist", "type Title #1: Dentist\nclick Save #4\ndone: Added it.", "done: Added Dentist."])
plan("no line can be used", "Create an event", ["I will do that for you.", "Sure.\nLet me see.", "```\nclick New event\n```", "done: The form is open."])
plan("a line that nobody knows breaks it off", "Create an event", ["click New event\npress the big red button\ntype Title: Dentist", "done: The form is open."])
plan("never a line that can be used", "Create an event", ["hm"] * 12)
plan("an answer without doing anything", "What day is shown?", ["done: Friday is shown."])
plan("a deed that nobody did", "Mark Friday", ["done: Marked Friday.", "done: It is a text, I have not marked it."])
plan("something about the past", "Did you save it?", ["done: Saved at 4:58 pm."])
plan("a question to the user", "Add an event", ["ask: What is it called?"])
plan("stuck without a way", "Open the old calendar", ["stuck: There is no old calendar.", "stuck: There is no old calendar."])
plan("stuck because it wants an account", "Open the archive", ["stuck: The archive requires an account."])
plan("stuck because it exists already", "Create a folder", ["stuck: A folder with that name already exists."])
plan("done although something is left", "Add Dentist and Lunch", ["click New event\ndone: The form is open, but I still need to add Lunch.", "done: The form is open."])
plan("a number that nobody has seen", "How many events are there?", ["click New event\ndone: There are 7 events.", "done: There is one form."])
plan("it goes on where an earlier try stopped", "Add Dentist", ["click New event", "done: The form is open."], memo=dict(story=['type into "Title"', 'click "Save": new: text "x"'], facts=["Dentist is at 9"], trouble=2, context="Today is Sunday 27 December 2026, in the country IN.\nThe user is called Mira.", style="Answer in English.", links=[[3, "The clinic", "https://clinic.example/"]], found="The clinic: 9 to 5"))
plan("it keeps facts", "Compare the days", ["keep: Friday is free\nkeep: Monday 9:00 is taken\nkeep: Friday is free\nclick Today", "done: Friday is free."])

ROUND = [row("Avatar", BUTTON, 40, 140), row("Search", BUTTON, 200, 140), row("Home", BUTTON, 360, 140), row("Queue", BUTTON, 520, 140)]
LINES = [row("History", LINK, 40, 300), row("Settings", LINK, 200, 300)]
plan("the same button does nothing again and again", "Open Credit", ["click Avatar"] * 9, rules=(), pages=dict(home=dict(rows=ROUND)))
plan("the same button while a song plays", "Open Credit", ["click Avatar"] * 9, rules=(), pages=dict(home=dict(rows=ROUND, films=[[600, 300, 200, 100]])))
plan("a menu that opens and closes", "Open Credit", ["click Avatar"] * 9, rules=[rule("click Avatar", dict(page=[11, "menu"]), times=1), rule("click Avatar", dict(page=[11, "home"]), times=1), rule("click Avatar", dict(page=[11, "menu"]), times=1), rule("click Avatar", dict(page=[11, "home"]), times=1)], pages=dict(home=dict(rows=ROUND), menu=dict(rows=[*ROUND, *LINES])))
TABS = [row(name, BUTTON, 40 + 160 * n, 140) for n, name in enumerate(("Billing", "Speed", "Home", "Help"))]
TWO = dict(home=dict(rows=TABS), a=dict(title="Billing", rows=[*TABS, *[row(f"tokens {n}", TEXT, 40, 200 + 40 * n) for n in range(5)]]), b=dict(title="Speed", rows=[*TABS, *[row(f"seconds {n}", TEXT, 40, 200 + 40 * n) for n in range(5)]]))
GOES = [rule("click Billing", dict(page=[11, "a"])), rule("click Speed", dict(page=[11, "b"])), rule("click Home", dict(page=[11, "home"]))]
plan("in circles between two pages", "Check if caching works", ["click Billing", "click Speed"] * 6, rules=GOES, pages=TWO)
plan("out of a circle", "Check it", [*["click Billing", "click Speed"] * 2, "click Home", "done: It works."], rules=GOES, pages=TWO)
plan("no circle when it reads", "Compare them", dict(see=[*["click Billing", "read: the price", "click Speed", "read: the speed"] * 2, "done: Both are fine."], page=["5 cents"] * 4), rules=GOES, pages=TWO)

# ---- clicks
plan("a click by a wrong number and name", "Open the form", ["click Neuer Termin #9\ndone: It is open.", "click New event #1", "done: The form is open."])
plan("done after something that did not work", "Open it", ["click Nothing #30", "done: It is open.", "done: It is open."])
plan("who admits it is believed", "Open it", ["click Nothing #30", "done: That did not work, there is no such button."])
plan("a button of the browser itself", "Reload it", ["click Refresh #40", "done: It is fresh."], rules=[rule("click Refresh", dict(page=[11, "kept"]))])
plan("a place without a picture", "Open the form", ["click at 100,160", "click at 100,160", "done: It is open."])
plan("a place outside of the picture", "Click the red dot", ["click at 5000,20", "click at 100,150", "done: It is open."])
plan("a place that is a control", "Click the blue one there", ["click at 100,157", "done: The form is open."])
plan("a place that nobody has a name for", "Click the green field", ["click at 700,500: the field\nlook", "done: It is green now."], rules=[rule("click ", dict(value=[11, "Search", "x"]))])
plan("a control that is gone meanwhile", "Do both", ["click Today\nclick Next week", "done: One is done."], rules=[rule("click Today", dict(drop=[11, "Next week"]), dict(value=[11, "Search", "now"]))])
plan("a window that comes up meanwhile", "Do both", ["click Today\nclick Next week", "press escape", "done: It is closed."], rules=[rule("click Today", dict(add=win(12, "Really?", "msedge.exe", rect=(200, 200, 600, 400), pid=110, page="ask"))), rule("press escape", dict(gone=12), at=12)], pages=dict(PLANNER, ask=dict(rows=buttons("Yes", "No", x=220, y=300))))
plan("a button that moves", "Open the form", ["click New event", "done: It is open."], later=[[0.9, [dict(shift=[11, "New event", 0, 60])]], [1.2, [dict(shift=[11, "New event", 0, 40])]]])
plan("double and right", "Open the menu of Friday", ["right Friday #4", "double Today", "done: The menu is there."], rules=[rule("right Friday", dict(row=[11, row("Copy", MENU, 60, 220, 120, 28, top=True)]))])
plan("a click with a key", "Mark both", ["click Today #2 with ctrl\nclick Next week #3 with ctrl+shift", "done: Both are marked."], rules=[rule("click Today", dict(select=[11, "Today"]))])
plan("the first click was only slow", "Open the form", ["click New event", "click New event", "done: It is open."], rules=[rule("click New event", dict(later=[2.6, [dict(page=[11, "form"])]]))])
plan("an app that falls silent", "Save it", ["click Save it", "done: It is saved."], rules=[rule("click Save it", dict(silent=[41, 2.4]), dict(later=[2.0, [dict(title=[41, "Saved"]), dict(drop=[41, "Save it"])]]))], pages=dict(tool=dict(rows=buttons("Save it", "Undo", "Help", "Pages"))))
OUT[-1][1]["windows"] = [win(41, "Drawing", "draw.exe", page="tool")]
OUT[-1][1]["front"] = 41
plan("an app that never answers again", "Save it", ["click Save it", "done: It is saved."], rules=[rule("click Save it", dict(silent=[41, 9000]))], pages=dict(tool=dict(rows=buttons("Save it", "Undo", "Help", "Pages"))))
OUT[-1][1]["windows"] = [win(41, "Drawing", "draw.exe", page="tool")]
OUT[-1][1]["front"] = 41
plan("only the clock goes on", "Start it", ["click Play", "done: It plays."], rules=[rule("click Play", dict(value=[11, "Search", ""]))], pages=dict(home=dict(rows=[*buttons("Play", "Next", "Queue"), row("0:04 / 2:15", TEXT, 40, 300)])), later=[[n / 2, [dict(drop=[11, f"0:0{3 + n} / 2:15"]), dict(row=[11, row(f"0:0{4 + n} / 2:15", TEXT, 40, 300)])]] for n in range(1, 6)])
plan("a film goes on beside it", "Start it", ["click Play", "done: It plays."], rules=[rule("click Play", dict(drop=[11, "Play"]), dict(row=[11, row("Pause", BUTTON, 40, 140, 170, 36)]))], pages=dict(home=dict(rows=buttons("Play", "Next", "Queue"), films=[[100, 300, 500, 300]])))
plan("our own bar lies there", "Open the form", ["click New event", "done: It is open."], own=990)
OUT[-1][1]["windows"].insert(0, win(99, "Bar", "xenode.exe", rect=(20, 120, 260, 200), pid=990, float=True))
OUT[-1][1]["front"] = 11
OUT[-1][1]["later"] = [[1.3, [dict(gone=99)]]]
plan("another window lies there", "Open the form", ["click New event", "stuck: Something is over it.", "stuck: It is over it."])
OUT[-1][1]["windows"].insert(0, win(98, "Ruler", "ruler.exe", rect=(20, 120, 260, 200), float=True, tool=True, cls="x"))
OUT[-1][1]["front"] = 11
plan("the X of the window means this tab", "Close this", ["click Close at 980,20\ndone: Closed.", "done: The tab is closed."])
OUT[-1][1]["windows"] = [edge(others=[("Mail", "https://mail.example/", "kept"), ("News", "https://news.example/", "form")])]

LINKS = [row("The first post", LINK, 40, 140, 300, 30, value=SITE + "post/7"), row("Unfollow", LINK, 40, 200, 120, 30, value=SITE + "unfollow"), row("How to delete a post and send it again", LINK, 40, 240, 400, 30, value=SITE + "help"), *buttons("Reply", "Share", y=300)]
POST = [row("All of the post", TEXT, 40, 140, 400), row("Comment", EDIT, 40, 600, 300, 34, value="")]
FEED = dict(home=dict(rows=LINKS), post=dict(title="Post 7", rows=POST), help=dict(title="Help", rows=[row("How it works", TEXT, 40, 140, 300)]))
SITES = [dict(url=SITE + "post/7", title="Post 7", page="post"), dict(url=SITE + "help", title="Help", page="help"), dict(url=SITE, title="Planner", page="home"), dict(url="https://www.google.com/search", title="search - Google", page="found"), dict(url="https://mail.google.com/", title="Inbox - Gmail", page="kept"), dict(url="https://www.youtube.com/", title="YouTube", page="videos")]


def feed(title, task, answers, rules=(), **more):
    play(title, [edge()], dict(PLANNER, **FEED, found=dict(rows=[row("Kick-off 20 January 2027 1:30 AM", TEXT, 40, 160, 400), *LINKS]), videos=dict(rows=buttons("Search", "Shorts", "Library"))), task, answers, rules, sites=SITES, **more)


feed("a link is followed", "Open the first post", ["click The first post #1", "done: The post is open."], [rule("click The first post", dict(visit=SITE + "post/7"))])
feed("a page that does not react to its link", "Open the first post", ["click The first post #1\ndone: The post is open.", "done: The post is open."])
feed("a link that comes late", "Open the first post", ["click The first post #1", "done: The post is open."], [rule("click The first post", dict(later=[1.4, [dict(visit=SITE + "post/7")]]))])
feed("the title of a page is no order", "Open the help", ["click How to delete a post and send it again #3", "done: The help is open."], [rule("click How to delete a post and send it again", dict(visit=SITE + "help"))])
feed("a link that does something", "Unfollow them", ["click Unfollow #2", "done: Unfollowed."], [rule("click Unfollow", dict(drop=[11, "Unfollow"]))])
feed("open a link by its number", "Open the first post", ["open [link 1]", "done: It is open."])
feed("a picture on top is no other page", "Go to the 1st post", ["click Share\ndone: It is open.", "done: Only a picture is open."], [rule("click Share", dict(row=[11, row("Close lightbox", BUTTON, 800, 160)]))])
feed("a link behind something", "Open the first post", ["click Reply", "done: The box is open."], [rule("click Reply", dict(row=[11, row("Write a reply", EDIT, 40, 500, 300, 40, value="")]))])
OUT[-1][1]["pages"]["home"]["rows"] = [*LINKS, row("Adverts of buses", TEXT, 0, 290, 900, 60, top=True)]
feed("what cannot be reached is pressed itself", "Open the first post", ["click Reply", "done: The box is open."], [rule("click Adverts of buses", dict(value=[11, "x", "y"])), rule("click Reply", dict(row=[11, row("Write a reply", EDIT, 40, 500, 300, 40, value="")]))])
OUT[-1][1]["pages"]["home"]["rows"] = [*LINKS, row("Adverts of buses", TEXT, 0, 290, 900, 60, top=True)]
OUT[-1][1]["pages"]["home"]["hidden"] = [row("Reply", BUTTON, 40, 500, 170, 36)]

COOKIES = [row("We use cookies to make this better.", TEXT, 40, 560, 400), *buttons("Accept all", "Reject all", "Manage cookies", y=600)]
LAID = dict(PLANNER, home=dict(rows=[*HOME, *COOKIES]), clean=dict(rows=HOME))
plan("a question about cookies", "Create an event", ["click New event", "done: The form is open."], rules=[*PLANS, rule("click Reject all", dict(page=[11, "clean"]))], pages=LAID)
plan("a question about cookies that stays", "Create an event", ["click Manage cookies", "click New event", "done: The form is open."], rules=[*PLANS, rule("click Manage cookies", dict(page=[11, "clean"]))], pages=LAID)
plan("who speaks of cookies decides", "Accept the cookies", ["click Accept all", "done: Accepted."], rules=[*PLANS, rule("click Accept all", dict(page=[11, "clean"]))], pages=LAID)

# ---- buttons that send, pay, delete
RISKS = dict(home=dict(rows=[row("Inbox", TEXT, 40, 100), *buttons("Delete", "Archive", "Reply", "Buy now", "Post"), row("Mail from Ravi Menon", ROW, 40, 200, 500, 40), row("Mail from Dana Cole", ROW, 40, 250, 500, 40)]), done=dict(rows=[row("Inbox", TEXT, 40, 100), *buttons("Undo", "Archive", "Reply"), row("Mail from Dana Cole", ROW, 40, 250, 500, 40)]))
RISKY = [rule(f"click {name}", dict(page=[11, "done"])) for name in ("Delete", "Buy now", "Post")]


def risk(title, task, answers, rules=RISKY, **more):
    plan(title, task, answers, rules=rules, pages=RISKS, **more)


risk("deleting when it was asked for", "Delete this mail", ["click Delete #1", "done: The mail is deleted."])
risk("deleting when nobody asked", "Tidy up my inbox", ["click Delete #1", "click Delete #1", "done: ok"])
risk("deleting when somebody understands it", "Get this mail out of my sight for good", dict(see=["click Delete #1", "done: It is gone."], wish=["yes"]))
risk("buying when it was asked for", "Buy it", ["click Buy now", "done: It is bought."])
risk("posting without a word of it", "Look at the mail", ["click Post", "stuck: I may not.", "stuck: I may not."])
risk("a click that cannot be taken back and shows nothing", "Delete this mail", ["click Delete #1\ndone: It is deleted."], rules=[])
risk("the ring is broken off by words", "Delete this mail", ["click Delete #1", "done: I left it."], later=[[1.9, [dict(voice="hold")]], [2.3, [dict(voice="said No, leave it")]]])
risk("ask first and yes", "Delete this mail", ["click Delete #1", "done: The mail is deleted."], ways=dict(asks_first=True), yes=[True])
risk("ask first and no", "Delete this mail", ["click Delete #1", "done: ok"], ways=dict(asks_first=True), yes=[False])
risk("ask first and something else", "Delete this mail", ["click Delete #1", "click Archive", "done: It is archived."], ways=dict(asks_first=True), yes=[False], later=[[2.2, [dict(voice="said No, archive it")]]])
risk("ask first and the screen changes", "Delete this mail", ["click Delete #1", "done: It was gone already."], ways=dict(asks_first=True), yes=[True], later=[[1.6, [dict(page=[11, "done"])]]])
ASKS = dict(home=dict(rows=buttons("Leave page", "Settings", "Help")), ask=dict(rows=[row("Discard your draft?", TEXT, 200, 260, 300), *buttons("Discard", "Stay", x=200, y=320)]), pay=dict(rows=[row("Do you want to pay 20 dollars?", TEXT, 200, 260, 300), *buttons("Yes", "No", x=200, y=320)]))
plan("a yes that would lose something", "Go to the settings", ["click Leave page", "click Discard", "click Stay", "done: I stayed."], rules=[rule("click Leave page", dict(page=[11, "ask"])), rule("click Stay", dict(page=[11, "home"]))], pages=ASKS)
plan("a yes that would pay", "Go on", ["click Leave page", "click Yes", "click Yes", "done: ok"], rules=[rule("click Leave page", dict(page=[11, "pay"]))], pages=ASKS)
plan("a permission that nobody spoke of", "Show the map", ["click Allow", "done: The map is there."], rules=[rule("click Allow", dict(page=[11, "home"]))], pages=dict(PLANNER, home=dict(rows=[row("The site wants to know your location", TEXT, 40, 100, 400), *buttons("Allow", "Block")])))


def chat(title, task, answers, rows=CHAT, rules=None, **more):
    rules = [rule("click Send", dict(page=[31, "sent"])), rule("press enter", dict(page=[31, "sent"]))] if rules is None else rules
    play(title, [whatsapp()], dict(chat=dict(rows=rows), sent=dict(rows=SENT), omar=dict(rows=[*CHAT[:3], row("Omar", BUTTON, 300, 90, 300, 40), row("Type a message to Omar", EDIT, 300, 640, 500, 40, value=""), CHAT[6]])), task, answers, rules, **more)


BOX = "Type a message to Asha Rao #6"
chat("a message by the button", "Tell Asha Rao see you at five", [f"type {BOX}: see you at five\nclick Send #7\ndone: Sent it.", "done: Sent it to Asha Rao."])
chat("a message by enter", "Tell Asha Rao see you at five", [f"type {BOX}: see you at five\npress enter\ndone: Sent it.", "done: Sent it to Asha Rao."])
chat("words that ask for nothing are not sent", "Cloud code please", [f"type {BOX}: cloud code\npress enter", "press enter", "done: ok"])
chat("words that ask for nothing in another language", "Cloud கொடுப்போம்", [f"type {BOX}: cloud\npress enter\ndone: Sent.", "done: It is typed. “Send it” sends it."])
chat("a yes to that question", "Cloud code\nYou asked: Shall I send “cloud code”?\nThe user answered: yes", [f"type {BOX}: cloud code\npress enter\ndone: Sent.", "done: Sent."])
chat("a no to that question", "Cloud code\nYou asked: Shall I send “cloud code”?\nThe user answered: no, leave it", [f"type {BOX}: cloud code\npress enter", "done: It is only typed."])
chat("only a draft", "Write Asha Rao a draft but do not send it", [f"type {BOX}: see you\nclick Send", "done: The draft is there."])
chat("an empty box is not sent", "Tell Asha Rao hello", ["click Send", f"type {BOX}: hello\nclick Send", "done: Sent hello."])
chat("the wrong chat is open", "Tell Omar I am late", ["type Type a message to Asha Rao: I am late\nclick Send", "click Omar #2", "type Type a message to Omar: I am late\nclick Send", "done: Told Omar."], rules=[rule("click Omar 6:40 pm ok", dict(page=[31, "omar"])), rule("click Send", dict(page=[31, "sent"]))])
chat("somebody whom nobody here is called like", "Tell Vikram I am late", ["type Type a message to Asha Rao: I am late\nclick Send", "click Send", "done: Sent."])
chat("the sending shows nothing", "Tell Asha Rao see you", [f"type {BOX}: see you\nclick Send\ndone: Sent."], rules=[])
chat("the sending shows only later", "Tell Asha Rao see you", [f"type {BOX}: see you\nclick Send\ndone: Sent.", "done: Sent."], rules=[rule("click Send", dict(later=[3.0, [dict(page=[31, "sent"])]]))])
chat("a second message after new words", "Tell Asha Rao see you", [f"type {BOX}: see you\nclick Send", "type Type a message to Asha Rao: thanks\nclick Send", "done: ok"], later=[[4.6, [dict(voice="said thanks a lot")]]])
chat("ask first with a chat", "Tell Asha Rao see you", [f"type {BOX}: see you\nclick Send", "done: Sent."], ways=dict(asks_first=True), yes=[True])
chat("ask first and the other chat", "Tell Omar see you", ["type Type a message to Asha Rao: see you\nclick Send", "click Send", "done: ok"], ways=dict(asks_first=True), yes=[False])
chat("which of two is meant", "Open the chat with Ravi", ["click Ravi Menon 5:12 pm thanks #3", "done: ok"], rows=[CHAT[2], row("Ravi Kumar 4:00 pm hi", ROW, 10, 330, 260, 60), *CHAT[3:]])

# ---- forms that say nothing
SILENT = [rule("click Save", dict(value=[11, "x", "y"]))]
plan("a form saved without a sign", "Save Dentist", ["type Title: Dentist\nclick Save", "click Save", "done: It is saved."], rules=SILENT, pages=dict(PLANNER, home=dict(rows=FORM)))
play("a form of an app saved without a sign", [win(42, "Bookings", "booking.exe", page="form")], dict(form=dict(rows=FORM)), "Save Dentist", ["type Title: Dentist\nclick Save", "click Save", "click Save", "press f5", "click Save", "done: ok"], [rule("click Save", dict(value=[42, "x", "y"])), rule("press f5", dict(value=[42, "Title", "Dentist "]))])
plan("the next try knows the silent button", "Save Dentist", ["click Save", "done: It is saved."], rules=SILENT, pages=dict(PLANNER, home=dict(rows=FORM)), memo=dict(silent=["Save"], story=["x"]))
plan("somebody checks a silent form", "Save Dentist", dict(see=["type Title: Dentist\nclick Save\ndone: Dentist is saved.", "done: Dentist is saved.", "done: Dentist is saved.", "done: Dentist is saved.", "done: Dentist is saved."], check=["no: It is nowhere", "look", "unseen", "yes: all"]), rules=SILENT, pages=dict(PLANNER, home=dict(rows=FORM)))
plan("the check finds the proof", "Save Dentist", dict(see=["type Title: Dentist\nclick Save", "done: Dentist is saved."], check=["Dentist -> field Title\nyes"]), rules=SILENT, pages=dict(PLANNER, home=dict(rows=FORM)))
ITEMS = dict(home=dict(rows=[row("Add an item", EDIT, 40, 140, 300, 34, value=""), *buttons("Add", y=140, x=360), row("Bread", CHECK, 40, 200, 200, 30, toggle=0, togglable=True), row("Eggs", CHECK, 40, 240, 200, 30, toggle=0, togglable=True)]))
plan("added once and the check does not see it", "Add milk to the list", dict(see=["type Add an item: milk\nclick Add", "done: Milk is added.", "click Add", "type Add an item: milk", "done: Milk is added.", "done: ok"], check=["no: There is no milk"] * 3), rules=[rule("click Add", dict(value=[11, "Add an item", ""]), dict(value=[11, "x", "y"]))], pages=ITEMS)
plan("what is not there is not made to be ticked", "Tick the milk", ["type Add an item: milk", "stuck: There is no milk.", "stuck: There is no milk."], rules=(), pages=ITEMS)
plan("a box is ticked", "Tick the bread", ["click Bread\ndone: Bread is on.", "done: Bread is ticked."], rules=(), pages=ITEMS)
plan("enter hands the form in", "Pay the bill", ["type Card name: Mira\npress enter", "done: Paid."], rules=[rule("press enter", dict(page=[11, "kept"]))], pages=dict(PLANNER, home=dict(rows=[row("Card name", EDIT, 40, 140, 300, 34, value=""), *buttons("Pay", y=200)])))
plan("enter in a search", "Search for lunch", ["type Search: lunch\npress enter", "done: ok"], rules=[rule("press enter", dict(page=[11, "kept"]))])
MAILS = dict(home=dict(rows=[row("Mail from Ravi Menon", ROW, 40, 200, 500, 40, focused=True), row("Mail from Dana Cole", ROW, 40, 250, 500, 40)]), less=dict(rows=[row("Mail from Dana Cole", ROW, 40, 250, 500, 40)]))
play("delete by key", [win(43, "Mail", "olk.exe", page="home")], MAILS, "Delete the mail from Ravi", ["press delete", "done: It is deleted."], [rule("press delete", dict(page=[43, "less"]))])
play("delete by key when nobody asked", [win(43, "Mail", "olk.exe", page="home")], MAILS, "Show the mail from Ravi", ["press delete", "stuck: I may not.", "stuck: no"], [rule("press delete", dict(page=[43, "less"]))])
play("enter on a button that has the keyboard", [win(44, "Question", "tool.exe", page="ask", rect=(300, 200, 700, 420))], dict(ask=dict(rows=[row("Delete the file?", TEXT, 320, 260, 300), dict(row("Delete", BUTTON, 320, 340), focused=True), row("Cancel", BUTTON, 460, 340)]), gone=dict(rows=[row("Empty", TEXT, 320, 260)])), "Delete the file", ["press enter", "done: It is deleted."], [rule("click Delete", dict(page=[44, "gone"]))])

# ---- texts
WRITING = [row("Name", EDIT, 40, 140, 300, 34, value="Old name"), row("About", DOC, 40, 200, 500, 200, value="This is a draft.\nIt has two lines."), row("Password", EDIT, 40, 420, 300, 34, sealed=True, value=""), row("Country", COMBO, 40, 470, 300, 34, value="India"), *buttons("Next", "Back", y=520)]
WRITES = dict(home=dict(rows=WRITING), kept=dict(rows=[row("Thank you", TEXT, 40, 140)]))


def text(title, task, answers, rules=(), rows=WRITING, **more):
    play(title, [edge()], dict(WRITES, home=dict(rows=rows)), task, answers, rules, **more)


text("a field is replaced", "Change the name to Mira", ["type Name #1: Mira\ndone: The name is Mira.", "done: The name is Mira."])
text("a field gets more", "Add Rao to the name", ["add Name #1: Rao", "done: Rao is added."])
text("a text is kept", "Say in it that Tom has checked it", ["type About #2: Checked by Tom", "done: It is written."])
text("a text is replaced when they say so", "Replace the text with hello", ["type About #2: Hello", "done: It says hello."])
text("a text in a new version", "Make it better", ["type About #2: This is a draft.\\nIt has two good lines.", "done: It is better."])
text("no field", "Write Mira", ["type Next #5: Mira", "done: That did not work."])
text("a password field", "Write marigold into the password", ["type Password #3: marigold", "done: The password is filled in."])
text("a form with a password is not looked over", "Sign me in as Mira", ["type Name: Mira\nclick Next", "done: It wants the password."], [rule("click Next", dict(page=[11, "kept"]))])
text("where the cursor is", "Write Mira", ["click Name\ntype: Mira", "done: Mira is written."])
text("where no cursor is", "Write Mira", ["type: Mira", "done: It is written."])
text("on a button", "Write Mira", ["type: Mira", "stuck: There is no field.", "stuck: no"], rows=[dict(WRITING[4], focused=True), *WRITING[:4]])
text("mark some words and write over them", "Change two to three", ["click About\nselect: two\ntype: three\ndone: It says three.", "done: It says three."])
text("mark words that are not there", "Change four to three", ["click About\nselect: four\ntype: three", "done: There is no four."])
text("the same text was taken already", "Write a comment", ["type Name: hello\nclick Next", "type Name: hello", "type Name: hello", "done: ok"], [rule("click Next", dict(value=[11, "Name", ""]))])
text("a phone number that is too short", "My number is that", ["type Mobile number #1: 987650012\nclick Next"], rows=[row("Mobile number", EDIT, 40, 140, 300, 34, value=""), *buttons("Next", y=200)], memo=dict(context="Now it is noon in the country IN."))
text("a phone number that is right", "My number is that", ["type Mobile number #1: 9876500123\nclick Next", "done: ok"], [rule("click Next", dict(page=[11, "kept"]))], rows=[row("Mobile number", EDIT, 40, 140, 300, 34, value=""), *buttons("Next", y=200)], memo=dict(context="Now it is noon in the country IN."))
text("messages in English letters", "Write to them that I come", ["type Name: நான் வரேன்", "type Name: naan varen", "done: ok"], memo=dict(writes="ta-latn"))
text("messages in English letters, and they insist", "Write it in Tamil", ["type Name: நான் வரேன்", "type Name: நான் வரேன்", "done: ok"], memo=dict(writes="ta-latn"))
text("links in a text", "Write the address", ["type Name: see [link 3] and [link 9]", "done: ok"], memo=dict(links=[[3, "Clinic", "https://clinic.example/"]]))
PICKS = [row(name, OPTION, 40, 510 + 30 * n, 300, 28) for n, name in enumerate(("Chile", "China", "India"))]
OPENED = [rule("click Country", *[dict(row=[11, one]) for one in PICKS]), rule("click Chile", dict(value=[11, "Country", "Chile"]), *[dict(drop=[11, one["title"]]) for one in PICKS])]
text("a choice in a list", "Choose Chile", ["pick Country #4: Chile", "done: Chile is chosen."], OPENED)
text("a choice that is not there", "Choose Peru", ["pick Country #4: Peru", "done: There is no Peru."], OPENED)
text("a choice further down", "Choose Peru", ["pick Country #4: Peru", "done: Peru is chosen."], [*OPENED, rule("click Peru", dict(value=[11, "Country", "Peru"]), *[dict(drop=[11, one["title"]]) for one in PICKS])])
OUT[-1][1]["pages"]["home"]["hidden"] = [row("Peru", OPTION, 40, 600, 300, 28)]
text("a plain list that takes keys", "Choose Peru", ["pick Country #4: Peru", "done: ok"], [rule("press enter", dict(value=[11, "Country", "Peru"]))])
text("a list that does not say what is chosen", "Choose Chile", ["pick Country #4: Chile", "done: ok"], OPENED, rows=[dict(WRITING[3], value=""), *buttons("Next", "Back", y=560)])
OUT[-1][1]["rules"][1]["do"] = [dict(drop=[11, one["title"]]) for one in PICKS]
play("the calculator", [win(45, "Calculator", "applicationframehost.exe", rect=(200, 100, 560, 640), page="sums", cls="ApplicationFrameWindow")], dict(sums=dict(rows=[row(name, BUTTON, 220, 200 + 40 * n) for n, name in enumerate(("One", "Two", "Plus", "Equals"))]), sum=dict(rows=[row("Display is 46", TEXT, 220, 160)])), "Add up 12, 15 and 19", ["type: hello", "type: 12+15+19\npress enter", "done: It is 46."], [rule("press enter", dict(page=[45, "sum"]))])

# ---- a window for commands
CONSOLE = [row("Windows PowerShell", TAB, 10, 10, 200, 30, selected=True), row("Pane", DOC, 0, 60, 1000, 640, console=True, value="PS C:\\>", focused=True)]


def shell(title, task, answers, rules=(), rows=CONSOLE, **more):
    memo = dict(more.pop("memo", {}), permitted=["powershell.exe", "windowsterminal.exe"])
    play(title, [win(51, "Windows PowerShell", "windowsterminal.exe", cls="CASCADIA_HOSTING_WINDOW_CLASS", page="pane")], dict(pane=dict(rows=rows)), task, answers, rules, memo=memo, **more)


RAN = [rule("press enter", dict(later=[0.6, [dict(value=[51, "Pane", "PS C:\\> tool install\ninstalled fine\nPS C:\\>"])]]))]
shell("a command runs", "Install the tool", ["type: tool install\npress enter\ndone: ok", "done: The tool is installed."], RAN)
shell("a command that goes on", "Install the tool", ["type: tool install\npress enter", "wait", "done: It is installed."], [rule("press enter", dict(value=[51, "Pane", "PS C:\\> tool install\nDownloading 4"]), dict(later=[3.0, [dict(value=[51, "Pane", "Downloading 45"])]]), dict(later=[9.0, [dict(value=[51, "Pane", "ready\nPS C:\\>"])]]))])
shell("a command that takes something away", "Install the tool", ["type: Remove-Item -Recurse C:\\data\npress enter", "stuck: That would delete something.", "stuck: no"], RAN)
shell("a command that they wanted", "Delete the folder old in the terminal", ["type: rmdir old\npress enter", "done: The folder is deleted."], RAN)
shell("a tab has the keyboard", "Install the tool", ["type: tool install\npress enter", "done: ok"], RAN, rows=[dict(CONSOLE[0], focused=True), dict(CONSOLE[1], focused=False)])
shell("a command is typed into its place", "Install the tool", ["type command line #2: tool install\npress enter", "done: ok"], RAN)
play("a window for commands is closed until the user allows it", [win(51, "Windows PowerShell", "windowsterminal.exe", page="pane")], dict(pane=dict(rows=CONSOLE)), "Run dir in the terminal", ["click Pane", "allow", "type: dir\npress enter", "done: ok"], [rule("press enter", dict(value=[51, "Pane", "a.txt\nPS C:\\>"]))], yes=[True])
play("the user does not allow it", [win(51, "Windows PowerShell", "windowsterminal.exe", page="pane")], dict(pane=dict(rows=CONSOLE)), "Run dir in the terminal", ["allow"])
play("nothing is closed here", [edge()], PLANNER, "Go on", ["allow", "done: ok"])

# ---- going somewhere
paper, PAPER = notepad()
MANY = dict(PLANNER, paper=PAPER, chat=dict(rows=CHAT), found=dict(rows=[row("Kick-off 20 January 2027 1:30 AM", TEXT, 40, 160, 400), *LINKS]), videos=dict(rows=buttons("Search", "Shorts", "Library")), **{k: v for k, v in FEED.items() if k != "home"})
STARTS = [rule("open notepad.exe", dict(later=[0.5, [dict(add=paper)]])), rule("open explorer.exe shell:AppsFolder\\WhatsApp!App", dict(later=[0.8, [dict(add=whatsapp())]])), rule("open explorer.exe shell:AppsFolder\\powershell.exe", dict(later=[0.6, [dict(add=win(51, "Windows PowerShell", "powershell.exe", page="pane"))]]))]


def goes(title, task, answers, rules=STARTS, windows=None, **more):
    play(title, windows or [edge()], dict(MANY, pane=dict(rows=CONSOLE)), task, answers, rules, sites=SITES, **more)


goes("open an app and write", "Open Notepad and write buy milk", ["open Notepad", "type: buy milk\ndone: It is written.", "done: Buy milk is in Notepad."])
goes("open an app from the start menu", "Open WhatsApp", ["open WhatsApp\ndone: WhatsApp is open."])
goes("open an app that is open", "Go to WhatsApp", ["open WhatsApp\ndone: WhatsApp is in front."], windows=[edge(), whatsapp()])
goes("open an app that nobody has", "Open Photoshop", ["open Photoshop", "done: There is no Photoshop here."])
goes("an app that does not come", "Open Spotify", ["open Spotify", "done: ok"])
goes("an app that is closed and a yes", "Open PowerShell", ["open powershell", "done: It is open."], yes=[True])
goes("an app that is closed and a no", "Open PowerShell", ["open powershell", "done: I left it."])
goes("open a site", "Open YouTube", ["open youtube.com", "done: YouTube is open."])
goes("open a site that is open in a tab", "Open YouTube", ["open youtube\ndone: YouTube is open."], windows=[edge(others=[("YouTube", "https://www.youtube.com/watch?v=1", "videos")])])
goes("open it anew although it is open", "Open YouTube in a new tab", ["open youtube", "done: ok"], windows=[edge(others=[("YouTube", "https://www.youtube.com/watch?v=1", "videos")])])
goes("a site that is only a guess", "Go to Cloudstar", ["open cloudstar.example", "done: ok"], windows=[edge()])
goes("a site that nobody has named", "Read this page", dict(see=["open evil-shop.example", "stuck: no", "stuck: no"], scope=["no"]))
goes("a site that is needed all the same", "Book a table for two", dict(see=["open tables.example", "done: ok"], scope=["yes, for the table"]))
goes("an address that would tell something", "Open planner.example", ["open https://planner.example/save?note=marigold-4711", "done: ok"])
goes("in the same tab on the same site", "Open the help of planner", ["open https://planner.example/help", "done: The help is open."])
goes("a search", "When is the kick-off of Rovers?", dict(see=["search: Rovers kick-off", "done: At 1:30 AM on 20 January 2027.", "read: the kick-off of Rovers", "done: At 1:30 AM on 20 January 2027."], page=["20 January 2027, 1:30 AM India time"]))
goes("a search with a secret and no", "Search my password", ["search: my password is marigold4711", "done: ok"])
goes("a file is no website", "Open report.pdf", ["open report.pdf", "done: There is no such file here."])
goes("the second window", "Go to the second Edge window", ["open Edge 2", "done: It is in front."], windows=[edge(), edge("kept", "Mail", "https://mail.example/", hwnd=12)])
goes("which of two windows", "Go to Edge", ["open Edge", "open Edge 2\ndone: ok"], windows=[whatsapp(), edge(), edge("kept", "Mail", "https://mail.example/", hwnd=12)])
goes("by words of its title", "Go to the window with the mail", ["open Mail inbox window\ndone: ok", "done: ok"], windows=[whatsapp(), edge(), edge("kept", "Mail inbox of Mira", "https://mail.example/", hwnd=12)])
goes("another chat inside of it", "Go to the other WhatsApp chat", ["open other WhatsApp", "done: ok"], windows=[whatsapp()])
goes("the window before", "Switch back", ["press alt+tab", "done: ok"], windows=[edge(), whatsapp()])
goes("no task view", "What is open?", ["press win+tab", "done: Edge and WhatsApp."], windows=[edge(), whatsapp()])
goes("put a window away", "Minimize WhatsApp", ["minimize WhatsApp\ndone: It is minimized."], windows=[edge(), whatsapp()])
goes("put this window away", "Minimize this", ["minimize this window\ndone: It is minimized."], windows=[edge(), whatsapp()])
goes("put away what is not there", "Minimize Paint", ["minimize Paint", "done: It is not open."])
goes("only the desktop", "Click the first button", ["click New event", "open Edge", "done: ok"], windows=[win(60, "Program Manager", "explorer.exe", cls="Progman", rect=(0, 0, 1280, 800)), edge(minimised=True)])
goes("close the window", "Close this window", ["close\ndone: It is closed.", "done: It is closed."], windows=[whatsapp(), edge()])
goes("close a window that nobody spoke of", "Look at the chat", ["close", "stuck: no", "stuck: no"], windows=[whatsapp(), edge()])
goes("close this means the tab", "Close this", ["close", "done: The tab is closed."], windows=[edge(others=[("Mail", "https://mail.example/", "kept")])])
goes("close the tab", "Close this tab", ["close tab", "done: The tab is closed."], windows=[edge(others=[("Mail", "https://mail.example/", "kept")])])
goes("close a tab that nobody spoke of", "Read it", ["close tab", "stuck: no", "stuck: no"], windows=[edge(others=[("Mail", "https://mail.example/", "kept")])])
goes("close the other tabs", "Close all other tabs", ["close other tabs\ndone: Only this one is open."], windows=[edge(others=[("Mail", "https://mail.example/", "kept"), ("News", "https://news.example/", "form")])])
goes("close other tabs that nobody spoke of", "Read it", ["close other tabs", "stuck: no", "stuck: no"], windows=[edge(others=[("Mail", "https://mail.example/", "kept")])])
goes("close tabs in an app", "Close the tab", ["close tab", "close other tabs", "done: There are none."], windows=[whatsapp()])
WRONG = [rule("click Close others", dict(untab=[11, "YouTube Music"]), dict(untab=[11, "Mail"]))]
for name, answers in (("the wrong tabs were closed", ["click Close others\ndone: All tabs except YouTube Music are closed."] + ["done: All tabs except YouTube Music are closed."] * 4), ("the wrong tabs were closed and it is put right", ["click Close others", "press ctrl+shift+t", "press ctrl+shift+t", "done: YouTube Music is open again."])):
    play(name, [browser(11, ("YouTube Music", "https://music.youtube.com/", "menu"), ("Mail", "https://mail.example/", "kept"), ("News", "https://news.example/", "menu"), active=2)], dict(PLANNER, menu=dict(rows=buttons("Close others", "Refresh", "Pin"))), "Close all the tabs other than YouTube Music", answers, WRONG)

# ---- the taskbar
BAR = win(70, "", "explorer.exe", cls="Shell_TrayWnd", rect=(0, 752, 1280, 800), page="bar", pid=700)
TRAY = win(71, "Overflow", "explorer.exe", cls="TopLevelWindowForOverflowXamlIsland", rect=(900, 560, 1200, 740), page="tray", pid=701)
BARS = dict(MANY, bar=dict(rows=[row("Start", BUTTON, 400, 756, 40, 40), row("Task View", BUTTON, 450, 756, 40, 40, id="TaskViewButton"), row("WhatsApp - 1 running window", BUTTON, 500, 756, 40, 40), row("Edge - 2 running windows", BUTTON, 550, 756, 40, 40), row("Show hidden icons", BUTTON, 1000, 756, 30, 40)]), tray=dict(rows=[row("Freefall Listening", BUTTON, 920, 580, 40, 40)]), start=dict(rows=buttons("Pinned", "All apps")))
SHELL = [rule("click Show hidden icons", dict(add=TRAY)), rule("click Start", dict(add=win(72, "Start", "startmenuexperiencehost.exe", rect=(300, 100, 900, 740), page="start")))]


def bar(title, task, answers, windows=None, **more):
    play(title, [*(windows or [edge(), whatsapp()]), BAR], BARS, task, answers, SHELL, **dict(dict(taskbar=[3, False]), **more))


bar("the taskbar", "Open the taskbar", ["open taskbar\ndone: The taskbar is there."])
bar("the hidden icons", "Show the hidden icons", ["open tray", "done: One icon is there."])
bar("an app in the taskbar", "Click WhatsApp in the taskbar", ["open taskbar", "click WhatsApp - 1 running window", "done: WhatsApp is in front."])
bar("an app with two windows in the taskbar", "Click Edge in the taskbar", ["open taskbar", "click Edge - 2 running windows", "open Edge 2\ndone: ok", "done: ok"], windows=[whatsapp(), edge(), edge("kept", "Mail", "https://mail.example/", hwnd=12)])
bar("the task view of the taskbar", "What is open?", ["open taskbar", "click Task View", "done: Edge and WhatsApp."])
bar("start from the taskbar", "Open Start", ["open taskbar", "click Start", "done: Start is open."])

# ---- reading, links and notes
feed("read a page with its links", "What is new?", dict(see=["read: what is new", "keep link The first post #1: new\nkeep page: the feed\ndone: Two posts are new."], page=["- The first post is new [link 1]\n- Nothing else"]))
feed("a page without a text", "What is new?", ["read: what is new", "done: I cannot read it."])
OUT[-1][1]["pages"]["home"] = dict(rows=[], text="x")
feed("keep a link that has no address", "Keep the reply", ["keep link Reply #4", "done: ok"])
feed("a note with a link", "Note the first post", ["keep link The first post #1: good\nnote: Posts\\n[link 1] is good\ndone: It is noted.", "done: ok"], STARTS)
OUT[-1][1]["pages"]["paper"] = PAPER
feed("a note and more of it", "Note the posts", ["note: Posts\n- first", "note add: second\ndone: Noted both.", "done: ok"], STARTS)
OUT[-1][1]["pages"]["paper"] = PAPER
LIST = [row(f"Person {n}", ROW, 40, 120 + 40 * n, 400, 36) for n in range(13)]
CHATS = dict(home=dict(rows=LIST, far=10.0, hidden=[row("Zoe Hart", ROW, 40, 200, 400, 36)]))
plan("scroll down", "Scroll down a little", ["scroll down\ndone: Scrolled down, now showing Person 9."], rules=(), pages=CHATS)
plan("scroll and look for something", "Scroll down and find Person 12", ["scroll down\ndone: Found it.", "done: Person 12 is here."], rules=(), pages=CHATS)
plan("scroll in a part of it", "Scroll the list to find Omar", ["scroll Person 3 #4 down\nscroll at 200,300 up 3\nscroll right", "done: He is not there."], rules=(), pages=CHATS)
plan("scroll to the end", "Scroll to the very end", ["scroll to the bottom\ndone: It is at the end."], rules=(), pages=CHATS)
plan("scroll where it ends already", "Scroll to the top", ["scroll up", "scroll to the top\ndone: ok"], rules=(), pages=dict(home=dict(rows=LIST, far=0.0)))
plan("find a name that is further down", "Open the chat with Zoe Hart", ["find: Zoe Hart", "done: She is there."], rules=(), pages=CHATS)
plan("find a name that is nowhere", "Open the chat with Vikram", ["find: Vikram", "done: He is not there."], rules=(), pages=dict(home=dict(rows=LIST, far=0.0)))
plan("only the pointer", "Show the hint of Today", ["hover Today #2", "done: The hint is there."], rules=(), pages=PLANNER)
plan("the pointer says where the keys go", "Press down over the list", ["hover Today #2\npress down x3", "done: ok"], rules=[rule("press down", dict(select=[11, "Today"]))])

# ---- a picture tells it
GAME = dict(game=dict(rows=[], films=[], far=5.0))


def game(title, task, answers, rules=(), films=(), rows=(), **more):
    play(title, [win(61, "Tiles - level 3", "tiles.exe", page="game")], dict(game=dict(rows=list(rows), films=list(films), far=5.0)), task, answers, rules, **more)


game("a game without names", "Click the tile", ["click at 400,300: the tile", "done: It is turned."], [rule("click ", dict(title=[61, "Tiles - level 4"]))])
game("a game counts to a thousand", "Click the tile", ["click at 400,300: the tile\nclick at 600,500", "done: It is turned."], [rule("click ", dict(title=[61, "Tiles - level 4"]))], ways=dict(sight="norm1000"))
game("a model without eyes", "Click the tile", ["look", "click at 400,300", "stuck: I see nothing.", "stuck: no"], ways=dict(sight="none"))
game("the picture always goes along", "Press the key", ["press space", "done: ok"], [rule("press space", dict(page=[61, "game"]))], ways=dict(always=True))
game("keys of a game", "Go up", ["press up\npress up\npress left x3", "press space", "done: ok"], [rule("press up", dict(row=[61, row("", CUSTOM, 300, 300, 90, 90)]))])
game("it moves all the time", "Click it", ["click at 200,200\nclick at 300,300", "press space", "done: ok"], films=[[100, 100, 500, 400]])
game("drag tiles", "Move the tile", ["drag at 200,300 to 400,300: the tile", "done: It is moved."], [rule("drag  > ", dict(row=[61, row("", CUSTOM, 380, 280, 60, 60)]))])
game("drag a tile that does not come along", "Move the tile", ["drag at 200,300 to 400,300: the tile", "done: It is moved."])
game("drag several tiles", "Move the tiles", ["drag at 200,300 to 400,300\ndrag at 200,400 to 400,400\nclick at 500,500", "done: ok"], [rule("drag  > ", dict(row=[61, row("", CUSTOM, 380, 280, 60, 60)]))])
game("draw a line", "Draw a triangle", ["drag at 200,300 to 300,200 to 400,300: a side\ndrag at 400,300 to 200,300", "done: ok"], [rule("drag  > ", dict(row=[61, row("", CUSTOM, 200, 200, 200, 100)]))])
game("draw the same again and again", "Draw a house", ["drag at 200,300 to 400,300"] * 8, [rule("drag  > ", dict(row=[61, row("", CUSTOM, 200, 200, 200, 100)]))])
game("a line that leaves the window", "Draw a line", ["drag at 200,300 to 300,200 to 1400,300", "done: ok"])
game("watch what goes on", "Play it", ["watch: the ball\nclick at 1,1", "watch: the ball", "done: ok"], later=[[4.0, [dict(row=[61, row("", CUSTOM, 200, 200, 200, 100)])]]])
FILES = dict(home=dict(rows=[row("Report", ROW, 40, 140, 300, 40), row("Archive", ROW, 40, 300, 300, 40), row("Recycle Bin", ROW, 40, 400, 300, 40)]), less=dict(rows=[row("Archive", ROW, 40, 300, 300, 40), row("Recycle Bin", ROW, 40, 400, 300, 40)]))
MOVES = [rule("drag Report > Archive", dict(page=[46, "less"])), rule("drag Report > Recycle Bin", dict(page=[46, "less"]))]
for name, task, answers in (
    ("drag a control", "Move the report into the archive", ["drag Report #1 to Archive #2\ndone: It is moved.", "done: It is moved."]),
    ("drag into the bin", "Delete the report", ["drag Report #1 to Recycle Bin #3", "done: It is deleted."]),
    ("drag into the bin when nobody asked", "Look at the report", ["drag Report #1 to Recycle Bin #3", "done: ok"]),
    ("drag into the bin by a place", "Look at the red report", ["drag at 100,160 to 100,420", "done: ok"]),
    ("cut and not pasted", "Move the report to the archive", ["press ctrl+x", "done: It is moved.", "done: ok"]),
):
    play(name, [win(46, "Papers", "explorer.exe", cls="CabinetWClass", page="home")], FILES, task, answers, MOVES)

# ---- the pen over the apps
plan("write and draw", "Show me where to click", ["write title at 200,100 size 30 red: Click here\ndraw ring circle at 300,200 radius 40\ndraw way arrow: 100,100 to 300,200\ndone: There it is."])
plan("draw at a control", "Show me where New event is", ["draw spot box: #1\nwrite spot #1: Here\ndraw a circle: #4 blue\ndraw line: #5\ndraw arrow: #2\ndone: There it is."])
plan("draw without a picture", "Show me the logo", ["draw box: 100,100 to 200,200", "draw box: 100,100 to 200,200\ndone: There."])
plan("change and erase", "Make it blue", ["change spot: blue bold size 40\nchange way at 400,300 yellow\nchange nothing: red", "erase spot\nerase all\ndone: It is gone."], memo=dict(ink=[dict(kind="text", name="spot", text="Hello\nyou", x=300, y=200, size=24, color="white", capsule=True, chosen=True), dict(kind="line", name="way-1", points=[[10, 10], [200, 100]], width=3, filled=False, color="red"), dict(kind="line", name="way-2", points=[[20, 10], [300, 100]], width=3, filled=False, color="red")]))
plan("a long text on the glass", "Explain it", ["write: " + "This is a long explanation of what a calendar is for. " * 4 + "\n- one\n- two\n- three\ndone: There it is."])

# ---- without the hands
plan("volume and music", "Louder and pause it", ["volume: up\nmedia: pause\ndone: Done both."], playing=[dict(source="Edge", state="Playing", title="Silver Lines", artist="The Band")])
plan("music that nobody plays", "Pause it", ["media: pause", "done: Nothing plays."])
plan("it plays now", "Play Silver Lines", ["click Today\ndone: Silver Lines is playing.", "done: ok"], rules=[rule("click Today", dict(select=[11, "Today"]))], playing=[dict(source="Edge", state="Playing", title="Silver Lines", artist="The Band")])
plan("remember and forget", "Remember that I like tea", ["remember: I like tea\nremember: My password is marigold4711\nlearn: Lives in Pune\nforget 1\nforget 7", "done: I know it now."], memo=dict(known=["I like coffee", "I live in Pune"]))
plan("it may not learn", "Go on", ["learn: Lives in Pune\ndone: ok"], memo=dict(learns=False))
plan("a language from now on", "Always answer in Tamil", ["always answers: Tamil\nalways messages: Tanglish\nalways answers: Klingon", "done: ok"])
plan("nobody was meant", "la la la", ["none"])
plan("only half a sentence", "Can you open the", ["more"])
plan("tell something on the way", "Create an event", ["say: One moment\nclick New event", "done: ok"])
plan("lock the pc", "Lock the PC", ["press win+l"], yes=[True])
plan("not lock the pc", "Lock the PC", ["press win+l"])
plan("run a box", "Open the run box", ["press win+r", "done: ok"], yes=[True])

# ---- small windows on top
FILM = win(81, "Picture in picture", "msedge.exe", rect=(700, 400, 1000, 600), page="film", float=True, pid=810)


def small(title, task, answers, rules=(), rect=None, **more):
    play(title, [dict(FILM, rect=rect or FILM["rect"]), edge()], dict(PLANNER, film=dict(rows=[row("Pause", BUTTON, 820, 480, 40, 40), row("Close", BUTTON, 960, 404, 30, 30)])), task, answers, rules, front=11, **more)


small("a button of a small window", "Pause the film", ["click Pause", "done: It is paused."], [rule("click Pause", dict(page=[81, "none"]))])
small("a small window goes away", "Move it out of the way", ["small window: out of the way", "small window: top left\nsmall window: bigger\nsmall window: smaller", "small window: close", "small window: close", "done: ok"])
small("a small window lies over a button", "Open the form", ["click New event", "done: It is open."], PLANS, rect=(20, 120, 320, 320))
small("a small window lies over a part of a button", "Open the form", ["click New event", "done: It is open."], PLANS, rect=(100, 120, 400, 320))
small("a small window lies over the way of a drag", "Move the green thing", ["drag at 100,300 to 600,500", "done: ok"], rect=(200, 300, 500, 500))

# ---- the user speaks
plan("words while the ai thinks", "Create an event", ["click Today", "click New event", "done: ok"], later=[[1.0, [dict(voice="hold")]], [1.6, [dict(voice="speaks")]], [2.4, [dict(voice="said No, a new event")]]])
plan("a noise while the ai thinks", "Create an event", ["click New event", "done: ok"], later=[[1.0, [dict(voice="hold")]], [1.7, [dict(voice="go")]]])
plan("a noise that does not end", "Create an event", ["click New event", "done: ok"], later=[[1.3, [dict(voice="hold")]]])
plan("words that were not meant", "Create an event", ["none", "click New event", "done: ok"], later=[[0.7, [dict(voice="said yes mum I am coming")]]])
plan("words while it types", "Write a long name", ["click New event", "type Title: a very long name that takes a moment to be typed", "done: ok"], later=[[4.8, [dict(voice="hold")]], [5.3, [dict(voice="said stop there and save it")]]])
plan("words while the pointer is on its way", "Create an event", ["click New event", "click New event", "done: ok"], later=[[1.0 + 0.05 * 3, [dict(voice="hold")]], [1.5, [dict(voice="go")]]])
plan("stop while the ai thinks", "Create an event", ["click New event"], later=[[0.8, [dict(voice="stop")]]])
plan("stop while something is typed", "Write it", ["click New event", "type Title: a very long name that takes a moment to be typed"], later=[[4.9, [dict(voice="stop")]]])
plan("a code is read out", "Sign me in", ["click New event", "click Title", "ask: Which code did you get?", "done: ok"], later=[[4.6, [dict(voice="secret code 482913")]]])
plan("they do not go on speaking", "Create an event", ["click New event", "more", "done: ok"], later=[[3.4, [dict(voice="said and then the")]]])
plan("the ai does not answer", "Create an event", ["error: the model did not answer"])
plan("the ai does not answer to a wish", "Tidy up", dict(see=["click Delete", "done: ok"], wish=["error: no answer"]), pages=RISKS, rules=RISKY)

# ---- the answer comes in pieces
plan("the first line is done while the second is written", "Create an event", ["click New event #1\nsay: I open the form for you now, one moment please\n", "done: The form is open."], pace=20)
plan("the pointer sets out", "Delete the event", dict(see=["click Save #1\nsay: That is saved now, and I will tell you more about it\n", "done: ok"]), pages=dict(PLANNER, home=dict(rows=FORM)), pace=20)
NOTE = "note: " + "\\n".join(f"{n}. Line number {n} of this long note" for n in range(1, 9))
play("a long note is typed while it is written", [edge()], MANY, "Write a long note", [NOTE + "\ndone: The note is there."], STARTS, pace=60, thinks=6.0)
play("a long text is typed while it is written", [paper], MANY, "Write a story", ["type: " + "Once upon a time there was a small house by the sea. " * 5 + "\ndone: The story is there.", "done: ok"], STARTS, pace=60, thinks=5.0)
plan("the end of the answer does not fit", "Create an event", ["hover Today #2\npress down\nclick New event #1\n", "done: ok"], pace=30)
plan("words while the first line is done already", "Create an event", ["click New event #1\nsay: I open the form for you now, one moment please\n", "click Cancel", "done: ok"], pace=20, thinks=3.0, later=[[2.2, [dict(voice="said no, go back")]]])

# ---- before the words are there
plan("the first look was made already", "Create an event", ["click New event", "done: ok"], before=[["prepare"], ["wait", 1.0]])
plan("the first look is out of date", "Create an event", ["click New event", "done: ok"], before=[["prepare"], ["wait", 1.0]], later=[[0.6, [dict(value=[11, "Search", "lunch"])]]])
plan("the first look is of something that moves", "Create an event", ["click New event", "done: ok"], pages=dict(PLANNER, home=dict(rows=HOME, films=[[500, 300, 300, 200]])), before=[["prepare"], ["wait", 1.0], ["prepare", True]])
plan("the first look is too old", "Create an event", ["click New event", "done: ok"], before=[["prepare"], ["wait", 30.0]])
goes("an app is open before the sentence ends", "Open WhatsApp", ["done: ok"], before=[["prepare"], ["begin", "whatsapp", "Open WhatsApp"]])
goes("an app is open and there is more to do", "Open Notepad and write buy milk", ["type: buy milk\ndone: ok", "done: Buy milk is written."], before=[["begin", "notepad", "Open Notepad"]])
goes("a site is open and it is searched", "Open YouTube and search for sea songs", ["done: The songs are there."], before=[["begin", "youtube", "Open YouTube"]])
goes("a window that was asked for plainly", "Go to WhatsApp", ["done: ok"], before=[["begin", "window:31", "Go to WhatsApp"]], windows=[edge(), whatsapp()])
goes("a window is put away before the sentence ends", "Minimize WhatsApp", ["done: ok"], before=[["begin", "minimize:31", "Minimize WhatsApp"]], windows=[edge(), whatsapp()])
goes("there is a button of that name", "Open search", ["click Search", "done: ok"], before=[["prepare"], ["begin", "search", "Open search"]], windows=[edge("videos", "YouTube", "https://www.youtube.com/")])

# ---- what may not be used
play("a page to sign in", [edge("in", "Sign in to your account")], dict(MANY, **{"in": dict(rows=[row("Email", EDIT, 40, 140, 300, 34, value="mira@planner.example"), row("Password", EDIT, 40, 200, 300, 34, sealed=True), *buttons("Sign in", y=260)])}), "Log me in", ["type Email #1: mira", "look", "click Sign in", "done: ok"], [rule("click Sign in", dict(page=[11, "home"]))])
play("a window that guards passwords", [win(91, "Vault", "keepass.exe", page="home"), edge()], PLANNER, "Create an event", ["click New event", "open Edge", "click New event", "done: ok"], PLANS)
play("a window of an administrator", [win(92, "Tools", "mmc.exe", page="home", elevated=True), edge()], PLANNER, "Create an event", ["click New event", "allow", "open Edge", "done: ok"], PLANS)
play("our own window is in front", [win(93, "Settings", "xenode.exe", page="home", pid=990), edge()], PLANNER, "Create an event", ["click New event", "done: ok"], PLANS, own=990, focus=11)
play("a secure screen in between", [edge()], PLANNER, "Create an event", ["click New event", "click New event", "done: ok"], PLANS, later=[[0.6, [dict(shut=True)]], [2.4, [dict(shut=False)]]])
play("a file that is there already", [win(47, "Replace or Skip Files", "explorer.exe", cls="OperationStatusWindow", page="ask")], dict(ask=dict(rows=[row("Replace the files in the destination", BUTTON, 40, 140, 400), row("Skip these files", BUTTON, 40, 190, 400)])), "Copy the report", ["ask: There is one already. Replace it?"])
NOTED, FULL = notepad("tea", "*ideas.txt - Notepad")
play("a note is saved", [NOTED], dict(paper=FULL), "Save this file", ["press ctrl+s\ndone: Saved it.", "done: Saved it."])
play("a note of the user is not written over", [NOTED], dict(paper=FULL), "Write buy milk in Notepad", ["open Notepad", "type: buy milk", "done: ok"], [rule("open notepad.exe", dict(add=dict(paper, hwnd=22, pid=220)))])
SAVE = win(48, "Save As", "paint.exe", cls="#32770", page="ask", folder="C:\\Pictures", owner=49, pid=490, rect=(200, 200, 700, 500))
play("where a file was saved is told", [win(49, "Paint", "paint.exe", page="tool", pid=490), SAVE], dict(ask=dict(rows=[row("File name", EDIT, 220, 300, 300, 30, value="cat"), row("Save", BUTTON, 560, 440)]), tool=dict(rows=buttons("Brush", "Fill"))), "Save the picture", ["click Save", "done: It is saved."], [rule("click Save", dict(gone=48))], front=48)


def all():
    return OUT
