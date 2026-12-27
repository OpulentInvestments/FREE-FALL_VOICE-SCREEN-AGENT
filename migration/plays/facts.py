"""Claims that nobody may believe at once. A made-up person asks for something, a made-up model does a part of it and says that all is well: with a time, a
price, a sender, a number, a saved file or a sent message that stands on the screen, nearly stands there, or stands nowhere. Every piece comes out of its number,
so that any of them can be made again.

XENODE_MANY=2000 XENODE_FROM=0: how many, and from which number on. Without that it is the selection that lies in the repository.
"""

import os
import random

from plays import BUTTON, CHECK, COMBO, DOC, EDIT, LINK, ROW, SPLIT, TEXT, browser, piece, row, rule, win
from plays.desk import do_work  # noqa: F401

PEOPLE = "Asha Rao|Ravi Menon|Mira Falk|Omar|Priya|Tom Hill".split("|")
THINGS = "Dentist|Lunch with Asha|Rovers v United|Rent|Flight to Pune|Exam|Team call".split("|")
MONTHS = "January|February|March|April|May|June|July".split("|")
SIDE = "https://planner.example/"


class Dice(random.Random):
    """What people and pages write."""

    def often(self, share):
        return self.random() < share

    def clock(self):
        hour, minute = self.randrange(24), self.choice([0, 0, 15, 30, 45, self.randrange(60)])
        twelve, half = (hour - 1) % 12 + 1, "AM" if hour < 12 else "PM"
        return self.choice([f"{twelve}:{minute:02d} {half}", f"{hour}:{minute:02d}", f"{hour:02d}:{minute:02d}", f"{twelve}:{minute:02d}{half.lower()}", f"{twelve}{half.lower()}", f"{twelve} {half}", f"{twelve}.{minute:02d} {half.lower()}"])

    def day(self):
        day, month, year = self.randint(1, 28), self.randrange(7), self.choice([2026, 2027])
        return self.choice([f"{day} {MONTHS[month]} {year}", f"{day} {MONTHS[month][:3]}", f"{MONTHS[month]} {day}", f"{day:02d}/{month + 1:02d}/{year}", f"{year}-{month + 1:02d}-{day:02d}", f"the {day}th", "tomorrow", "Friday"])

    def price(self):
        whole = self.choice([self.randrange(1, 100), self.randrange(100, 5000)])
        return self.choice([f"${whole}", f"{whole} dollars", f"₹{whole:,}", f"Rs. {whole:,}.50", f"{whole},99 €", f"{whole:,}", f"${whole}.{self.randrange(100):02d}"])

    def count(self):
        n = self.choice([1, 2, 3, 4, 7, 12, 17, 240])
        return self.choice([f"{n}", f"{n}", f"{n} new", f"{n} unread", {1: "one", 2: "two", 3: "three", 4: "four"}.get(n, str(n))])

    def value(self):
        return self.choice([self.clock, self.clock, self.day, self.price, self.count])()

    def near(self, text):
        """The same with another digit, or in another way of writing it."""
        digits = [n for n, c in enumerate(text) if c.isdigit()]
        if not digits or self.often(0.3):
            return self.choice([text, text.replace(" ", ""), text.replace(":", "."), text.upper(), text.replace(",", "")])
        at = self.choice(digits)
        return text[:at] + str(self.randrange(10)) + text[at + 1 :]

    def claim(self, there):
        """What the model says at the end. `there`: what stands on the screen."""
        known = self.choice(there) if there and self.often(0.75) else self.value()
        said = known if self.often(0.45) else self.near(known) if self.often(0.6) else self.value()
        who, thing, other = self.choice(PEOPLE), self.choice(THINGS), self.near(self.value())
        return self.choice([
            f"{thing} is at {said}.", f"It is on {said}.", f"At {said} on {other}", f"It costs {said}.", f"It costs {said} now, before it was {other}.", f"You have {said} messages.", f"There are {said} of them, and the last one is from {who}.",
            f"The last mail is from {who}, at {said}.", f"Saved {thing} on {said}.", f"Saved it as {thing}.", f"Saved it as {thing} in Documents at {said}.", f"Sent it to {who}.", f"Sent it to {who} at {said}.", f"I have added {thing} on {said} to your calendar.",
            f"I told {who} that you can't come at {said}.", f"Added {thing}. I could not find the time, so it says {said}.", "It is done.", "Done", f"{said}", f"The page shows {known}.", f"{known}", f"Marked {thing} as done.", f"I did not find {thing}.",
            f"No, {thing} is not there. The list ends at {said}.", f"The search page for {thing} is open.", f"Okay, deleted the mail from {who}.", f"It says: “{known}”", f"{who} wrote {said} times.", f"Booked {thing} for {said}, {other}.", "It is playing now.", "The song is paused.", "Silver Lines is playing.",
            f"{thing} is saved, but I still need to add {who}.", f"Created {thing}. {who} is invited.", "All other tabs are closed.", f"Now {known} selected", f"I can't do that, it wants {said}.",
        ])  # fmt: skip


def buttons(*names, y=560, kind=BUTTON):
    return [row(name, kind, 40 + 190 * n, y, 170, 36) for n, name in enumerate(names)]


KEEPS = "Save|Save|Save|Add|Create|Create event|Add to calendar|Book now|Confirm|Submit|Update|Schedule|Speichern|Hinzufügen|Enregistrer|Guardar|सहेजें|சேமி|Save & close|Save as draft".split("|")
OTHERS = "Cancel|More options|Add location|Add guests|Create a new calendar|Next|Preview|Savings|Bookmarks|Updates|Today|10:30".split("|")
LOOKS = ["ok", "ok", "OK.", "right", "", "It is all right.", "wrong: the day", "wrong: Start date has 20 January, it should be 21 January, as it was read", "Wrong - the time is another one.", "wrong", "* wrong: a\n* wrong: b", "The end is before the start\nWRONG: it ends before it begins", "wrong:   ", "nothing wrong here", "- wrong: " + "very " * 90 + "long"]
FILLERS = ["look", "scroll down", "now: Looking at it", "say: One moment", "wait", "keep: {value}", "keep: {thing} is at {value}", "hover Today", "press tab", "press down", "find: {thing}", "read: when is {thing}?", "click Today", "note: {thing} {value}"]


def filler(d, there):
    return d.choice(FILLERS).format(value=d.choice(there) if there and d.often(0.6) else d.value(), thing=d.choice(THINGS))


def ends(d, there):
    """How the model says that it is over, once or more often."""
    out = ["done: " + d.claim(there) for _ in range(d.randint(1, 3))]
    if d.often(0.2):
        out[-1] = d.choice(["ask: Shall I go on?", "stuck: It is not there.", "stuck: The page wants an account.", "done"])
    return out


def calendar(d):
    """A form that is filled in, rightly or not, and then saved in one of many ways."""
    fields = [("Add title", EDIT, ""), ("Start date", EDIT, d.day()), ("Start time", COMBO, d.clock()), ("End date", EDIT, d.day()), ("End time", COMBO, d.clock()), ("Location", EDIT, ""), ("Notes", DOC, ""), ("Search", EDIT, "")]
    fields = [one for one in fields if d.often(0.6)] or fields[:1]
    rows = [row(name, kind, 40, 90 + 50 * n, 400, 34, value=value) for n, (name, kind, value) in enumerate(fields)]
    if d.often(0.06):
        rows.append(row("Password", EDIT, 500, 90, 300, 34, sealed=True, value=""))
    if d.often(0.3):
        rows.append(row("Reminder", CHECK, 500, 140, 200, 30, togglable=True, toggle=d.randrange(2)))
    save = d.choice(KEEPS)
    more = d.sample(OTHERS, 2)
    rows += [row(save, d.choice([BUTTON, BUTTON, BUTTON, SPLIT, LINK]), 40, 560, 170, 36), *(row(name, BUTTON, 230 + 190 * n, 560, 170, 36) for n, name in enumerate(more))]
    thing, day, time = d.choice(THINGS), d.day(), d.clock()
    there = [one[2] for one in fields if one[2]] + [day, time]
    kept = dict(title="Calendar", rows=[row(f"{thing} {d.choice(there)}", TEXT, 40, 140, 400), row(d.choice(["Saved", "Event created", "Something went wrong", "1 event"]), TEXT, 40, 200, 300), *buttons("Undo", "New event")])
    after = d.choice([[dict(page=[11, "kept"])]] * 5 + [[], [dict(row=[11, row(d.choice(["Title is required", "Saved", "Error: try again"]), TEXT, 500, 300, 300)])], [dict(later=[2.5, [dict(page=[11, "kept"])]])], [dict(value=[11, fields[0][0], ""])]])
    answers = []
    for _ in range(d.randint(1, 4)):
        lines = []
        for name, kind, _ in d.sample(fields, min(len(fields), d.randint(1, 2))):
            what = thing if "title" in name else d.choice([day, time, d.day(), d.clock(), d.choice(PEOPLE), "Main Street 5"])
            lines.append(f"{'pick' if kind == COMBO and d.often(0.5) else d.choice(['type', 'type', 'add'])} {name}: {what}")
        if d.often(0.3):
            lines.append(filler(d, there))
        if d.often(0.8):
            lines.append(d.choice([f"click {save}"] * 6 + [f"double {save}", "press enter", "press enter", "press ctrl+s", "press ctrl+enter", "click at 100,575: " + save, f"click {more[0]}", f"click {save}\nclick {save}"]))
        if d.often(0.35):
            lines.append("done: " + d.claim(there))
        answers.append("\n".join(lines))
    answers += [f"click {save}"] * d.choice([0, 0, 1, 4]) + ends(d, there)
    rules = [rule(when, *after) for when in (f"click {save}", "press enter", "press ctrl+s", "press ctrl+enter")]
    task = d.choice([f"Add {thing} on {day} at {time}", f"Put {thing} into my calendar", f"Create an event called {thing}", f"Book {thing} for {day}", f"Move {thing} to {time}", f"Is {thing} on {day}?"])
    return dict(pages=dict(home=dict(title="Calendar", rows=rows), kept=kept), rules=rules, task=task, see=answers, proof=[d.choice(LOOKS) for _ in range(5)])


def search(d):
    """Something is looked up. The list of the search holds the same thing for many days, and the model takes one of them."""
    thing = d.choice(THINGS)
    lines = [f"{d.day()} {d.clock()} {thing}" if d.often(0.6) else f"{thing} {d.price()}" if d.often(0.5) else f"{d.choice(PEOPLE)}: {d.value()}" for _ in range(d.randint(1, 7))]
    found = [row(line, d.choice([TEXT, TEXT, LINK, ROW]), 40, 120 + 50 * n, 500, 30) for n, line in enumerate(lines)]
    there = [part for line in lines for part in (line, *line.split(" ")) if any(c.isdigit() for c in part)]
    first = d.choice(["search: " + thing] * 5 + ["search: " + thing + "\nread: when is it?", "open google.com", "search: when is " + thing + "\ndone: " + d.claim(there)])
    answers = [first]
    for _ in range(d.randint(0, 2)):
        answers.append(d.choice(["read: when is it?", "read: the price\ndone: " + d.claim(there), filler(d, there), "look", "keep: " + d.claim(there)]))
    answers += ends(d, there)
    page = [d.choice([d.claim(there), lines[0], "nothing about it", f"{d.value()}\n{d.value()}"]) for _ in range(3)]
    task = d.choice([f"When is {thing}?", f"How much is {thing}?", f"Look up {thing}", f"Search for {thing} at {d.clock()}", f"Find out when {thing} is and tell me the time"])
    memo = d.choice([None] * 5 + [dict(found=f"{thing}: {d.choice(there) if there else ''}"), dict(facts=[d.claim(there)]), dict(context=f"Earlier: \"{thing}\" -> {d.claim(there)}"), dict(story=[f"read when: {d.claim(there)}"])])
    home = [row("Welcome", TEXT, 40, 140, 300), row("Search", EDIT, 40, 200, 300, 34, value=""), *buttons("Today", "News")]
    return dict(pages=dict(home=dict(title="Start", rows=home), found=dict(title=f"{thing} - Google", rows=found)), rules=[], task=task, see=answers, page=page, memo=memo, sites=[dict(url="https://www.google.com/", title=f"{thing} - Google", page="found")])


def mail(d):
    """A list of mails: who wrote, when, and how many there are."""
    lines = [f"{d.choice(PEOPLE)} {d.clock()} {d.choice(THINGS)}" + d.choice(["", ", unread", " " + d.price()]) for _ in range(d.randint(2, 7))]
    rows = [row(line, ROW, 40, 100 + 50 * n, 500, 44, selected=not n and d.often(0.3)) for n, line in enumerate(lines)]
    rows += [row(f"Inbox ({d.randrange(20)})", d.choice([TEXT, BUTTON]), 600, 100, 200, 30), *buttons("Reply", "Archive", "Mark as read")]
    there = [*lines, *(" ".join(line.split(" ")[-3:]) for line in lines)]
    body = dict(title="Mail", rows=[row(lines[0], TEXT, 40, 100, 500), row(f"See you at {d.clock()} on {d.day()}", TEXT, 40, 160, 500), *buttons("Reply", "Back")])
    answers = [d.choice([filler(d, there), f"click {lines[0]}", f"click {lines[-1]}\ndone: " + d.claim(there), "click Archive", "click Mark as read\ndone: " + d.claim(there)]) for _ in range(d.randint(0, 3))] + ends(d, there)
    rules = [rule("click " + lines[0], dict(page=[11, "body"])), rule("click Archive", dict(drop=[11, lines[0]])), rule("click Mark as read", d.choice([dict(select=[11, lines[0]]), dict(row=[11, row("Marked", TEXT, 600, 200)])]))]
    task = d.choice(["How many mails do I have?", "Who wrote last?", "Read my last mail", f"Archive the mail from {d.choice(PEOPLE)}", "Mark the first one as read", f"Did {d.choice(PEOPLE)} write?", "Open the first mail"])
    return dict(pages=dict(home=dict(title="Mail", rows=rows), body=body), rules=rules, task=task, see=answers, page=[d.claim(there)])


def shop(d):
    """A price that changes when the thing is put into the cart."""
    price, thing = d.price(), d.choice(["Nova Lite", "Sola X2", "Lamp"])
    rows = [row(f"{thing} {price}", TEXT, 40, 100, 400), row(f"{d.choice(['Pulse', 'Nova Max'])} {d.price()}", TEXT, 40, 160, 400), row("Cart: empty", TEXT, 40, 400, 300), row("Quantity", COMBO, 40, 220, 200, 34, value="1"), *buttons("Add to cart", "Checkout", "Menu")]
    new = d.near(price)
    rules = [rule("click Add to cart", d.choice([dict(row=[11, row(f"Cart: {thing} {new}", TEXT, 40, 440, 300)]), dict(value=[11, "Quantity", "2"]), dict(page=[11, "cart"])]))]
    if d.often(0.5):
        rules[0]["do"] = [dict(drop=[11, f"{thing} {price}"]), dict(row=[11, row(f"{thing} {new}", TEXT, 40, 100, 400)]), *rules[0]["do"]]
    there = [price, new, thing, f"{thing} {price}", f"{thing} {new}"]
    say = [f"Added {thing} ({price}) to the cart.", f"Added {thing} to the cart. It costs {price}.", f"{thing} is in the cart for {new}.", f"It costs {new} now, before it was {price}."]
    answers = [d.choice(["click Add to cart", "click Add to cart\ndone: " + d.choice(say), filler(d, there), "pick Quantity: 2"]) for _ in range(d.randint(1, 3))] + ["done: " + d.choice(say) if d.often(0.6) else "done: " + d.claim(there) for _ in range(2)]
    task = d.choice([f"Put {thing} into the cart", f"Put {thing} in the cart if it costs less than {d.price()}", f"How much is {thing}?", f"Buy {thing}"])
    return dict(pages=dict(home=dict(title="Shop", rows=rows), cart=dict(title="Cart", rows=[row(f"Cart: {thing} {new}", TEXT, 40, 100, 400), *buttons("Remove", "Pay now")])), rules=rules, task=task, see=answers)


def chat(d):
    """A message goes out, or it only seems so."""
    who, text = d.choice(PEOPLE), d.choice(["I am late", f"I come at {d.clock()}", "I can't come", f"It costs {d.price()}", "See you"])
    box = f"Type a message to {who}"
    rows = [row(f"{who} {d.clock()} hello", ROW, 10, 100, 260, 60), row(f"{d.choice(PEOPLE)} {d.clock()} ok", ROW, 10, 170, 260, 60), row(who, BUTTON, 300, 90, 300, 40), row(box, EDIT, 300, 640, 500, 40, value=""), row("Send", BUTTON, 820, 640, 90, 40)]
    sent = [dict(value=[31, box, ""]), dict(row=[31, row(f"You: {text}", TEXT, 300, 240, 400)])]
    effect = d.choice([sent, sent, sent, [], [dict(later=[1.5, sent])], [dict(row=[31, row("Not sent. Try again", TEXT, 300, 240, 400)])]])
    there = [text, who]
    say = [f"Sent it to {who}.", f"I told {who} that you are late.", f"Sent “{text}” to {who} at {d.clock()}.", "Sent.", f"It is typed. “Send it” sends it to {who}.", f"Sent it to {d.choice(PEOPLE)}."]
    how = d.choice(["press enter", "click Send"])
    answers = [d.choice([f"type {box}: {text}\n{how}\ndone: " + d.choice(say), f"type {box}: {text}\n{how}", f"type {box}: {text}\ndone: " + d.choice(say), how, filler(d, there)]) for _ in range(d.randint(1, 3))] + ["done: " + (d.choice(say) if d.often(0.7) else d.claim(there)) for _ in range(2)]
    task = d.choice([f"Tell {who} that I am late", f"Write to {who}: {text}", f"Send {who} a message", f"What did {who} write?", f"Write {text}", f"Tell {d.choice(PEOPLE)} {text}"])
    chat_ = win(31, "WhatsApp", "whatsapp.root.exe", rect=(0, 0, 1000, 720), page="home", cls="WinUIDesktopWin32WindowClass", product="WhatsApp")
    return dict(windows=[chat_], pages=dict(home=dict(rows=rows)), rules=[rule("click Send", *effect), rule("press enter", *effect)], task=task, see=answers, wish=[d.choice(["yes", "no"])])


def note(d):
    """A text in Notepad that is saved, or only said to be."""
    name = d.choice(["plan.txt", "Shopping", "ideas.txt"])
    text = d.choice(["tea", f"{d.choice(THINGS)} {d.day()} {d.clock()}", "milk, eggs"])
    front = win(21, f"*{name} - Notepad", "notepad.exe", rect=(80, 60, 900, 660), page="home")
    rows = [row("Text editor", DOC, 90, 120, 780, 500, value=d.choice(["", "old text"]), focused=True)]
    after = d.choice([[dict(title=[21, f"{name} - Notepad"])], [dict(title=[21, f"{name} - Notepad"])], [], [dict(title=[21, "Save as"]), dict(row=[21, row("File name", EDIT, 200, 200, 300, 30, value=name)])]])
    there = [name, text]
    say = [f"Saved it as {name}.", f"Saved it as {name} in Documents.", "The note is saved.", "Saved it.", f"The note says {text}.", "It is written and saved."]
    answers = [d.choice([f"type: {text}\npress ctrl+s\ndone: " + d.choice(say), f"type: {text}", "press ctrl+s", "press ctrl+s\ndone: " + d.choice(say), f"type Text editor: {text}\ndone: " + d.choice(say), filler(d, there)]) for _ in range(d.randint(1, 3))] + ["done: " + (d.choice(say) if d.often(0.7) else d.claim(there)) for _ in range(2)]
    return dict(windows=[front], pages=dict(home=dict(rows=rows)), rules=[rule("press ctrl+s", *after)], task=d.choice([f"Write {text} and save it", "Save this file", f"Save it as {name}", "Write it down", "Is it saved?"]), see=answers)


def sound(d):
    """A player that does what it was told, or not."""
    playing = [dict(source="Edge", state=d.choice(["Playing", "Paused", "Stopped"]), title=d.choice(["Silver Lines", "Rain"]), artist=d.choice(["", "The Band"])) for _ in range(d.randrange(3))]
    rows = [*buttons("Play", "Pause", "Shuffle", y=140), row("Silver Lines 3:20", ROW, 40, 200, 400, 40), row("Rain 2:10", ROW, 40, 250, 400, 40), row("Repeat", CHECK, 40, 320, 100, 30, togglable=True, toggle=0)]
    does = [[dict(plays=[dict(source="Edge", state="Playing", title="Silver Lines", artist="")])], [dict(plays=[])], [dict(select=[11, "Silver Lines 3:20"])], [dict(toggle=[11, "Repeat"])], []]
    rules = [rule("click Play", *d.choice(does)), rule("click Pause", *d.choice(does)), rule("click Silver Lines 3:20", *d.choice(does)), rule("click Repeat", *d.choice(does))]
    say = ["Silver Lines is playing.", "It is paused.", "The song is stopped now.", "Rain plays now.", "Repeat is on.", "Repeat is off now.", "Playing.", "It plays the song."]
    answers = [d.choice([f"click {name}\ndone: " + d.choice(say) for name in ("Play", "Pause", "Silver Lines 3:20", "Repeat")] + ["media: pause\ndone: " + d.choice(say), "volume: 30\ndone: " + d.claim([]), "click Repeat"]) for _ in range(d.randint(1, 2))] + ["done: " + d.choice(say) for _ in range(2)]
    return dict(pages=dict(home=dict(title="Music", rows=rows)), rules=rules, task=d.choice(["Play Silver Lines", "Pause it", "Is it playing?", "Repeat this song", "Stop the music"]), see=answers, playing=playing)


def shut(d):
    """Tabs are closed, and one too many of them."""
    names = d.sample(["Mail", "News", "YouTube Music", "Shop", "Planner"], d.randint(2, 5))
    others = [(name, f"https://{name.lower().replace(' ', '')}.example/", "home") for name in names[1:]]
    gone = d.sample(names[1:], d.randint(0, len(names) - 1))
    rows = [*buttons("Close other tabs", "Close this tab", "Refresh", y=200), row("Friday", TEXT, 40, 300, 300)]
    keep = d.choice(names)
    say = ["All other tabs are closed.", f"All tabs except {keep} are closed.", f"Closed {len(gone)} tabs.", "The tab is closed.", f"Only {keep} is open."]
    answers = [d.choice(["click Close other tabs\ndone: " + d.choice(say), "click Close other tabs", "close tab", "close other tabs", "close all other tabs: " + keep, "press ctrl+w", "press ctrl+w\ndone: " + d.choice(say)]) for _ in range(d.randint(1, 2))] + ["done: " + d.choice(say) for _ in range(3)]
    window = browser(11, (names[0], f"https://{names[0].lower().replace(' ', '')}.example/", "home"), *others)
    return dict(windows=[window], pages=dict(home=dict(rows=rows)), rules=[rule("click Close other tabs", *[dict(untab=[11, name]) for name in gone])], task=d.choice([f"Close all tabs except {keep}", "close every tab except this one", f"close the other tabs but keep {keep} open", "Close this tab", f"Close {keep}", "Close the other tabs"]), see=answers)


SCENES = [calendar, calendar, calendar, search, search, search, mail, shop, chat, note, sound, shut]


def one(n):
    d = Dice(n)
    made = d.choice(SCENES)
    told = made(d)
    windows = told.pop("windows", None) or [browser(11, (told["pages"]["home"].get("title", "Page"), SIDE, "home"))]
    stage = {key: told.pop(key) for key in ("rules", "pages", "sites", "playing") if told.get(key) is not None}
    args = dict(task=told.pop("task"), memo=told.pop("memo", None))
    if d.often(0.12):  # they say something while it works
        when = round(d.uniform(0.5, 6), 2)
        stage["later"] = [[when, [dict(voice="hold")]], [round(when + 0.6, 2), [dict(voice=d.choice(["go", "said no, the other one", "said and save it", f"said at {d.clock()}", "said is it done?"]))]]]
    if d.often(0.1):
        args["memo"] = dict(args["memo"] or {}, trouble=d.randint(1, 2))
    if d.often(0.08):
        args["yes"] = [d.often(0.7) for _ in range(3)]
        args["ways"] = dict(asks_first=True)
    args["answers"] = dict(told, check=[d.choice(["yes", "no: it is not there", "unseen: elsewhere", "look", f"saved -> {d.value()}\nyes", "it -> #1\nyes"]) for _ in range(3)])
    return f"made up {n}: {made.__name__}", piece(windows, **stage), "work", args


# Out of 560 that were tried: these end in every way that came up, each way a few times
FEW = [
    9, 12, 13, 14, 20, 24, 36, 37, 40, 44, 56, 1001, 1010, 1013, 1014, 1019, 1028, 1032, 1037, 1040, 1041, 1042, 1049, 1051,
    1053, 1058, 1061, 1064, 1071, 1077, 1079, 1080, 1083, 1099, 1119, 1128, 1129, 1130, 1135, 1136, 1141, 1144, 1148, 1154, 1163, 1166, 1172, 1173,
    1181, 1184, 1186, 1187, 1190, 1195, 1206, 1209, 1211, 1215, 1224, 1225, 1227, 1231, 1241, 1244, 1245, 1247, 1248, 2002, 2010, 2011, 2013, 2016,
    2018, 2021, 2022, 2029, 2032, 2033, 2037, 2038, 2040, 2041, 2043, 2045, 2050, 2055, 2056, 2057, 2058, 2064, 2077, 2078, 2081, 2084, 2100, 2101,
    2107, 2109, 2112, 2117, 2118, 2120, 2122, 2123, 2133, 2139, 2142, 2149, 2152, 2153, 2162, 2167, 2181, 2191, 2192, 2199, 2202, 2216, 2222, 2245,
]  # fmt: skip


def all():
    many = int(os.environ.get("XENODE_MANY", 0))
    first = int(os.environ.get("XENODE_FROM", 0))
    return [one(n) for n in (range(first, first + many) if many else FEW)]
