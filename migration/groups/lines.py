"""What the model is shown, and what its answers come to."""

import random

from common import made, phrases, tested

WANTED = {
    "listed.shortlist": 900, "listed.together": 200, "listed.private": 700, "listed.public": 700, "listed.written": 1500, "listed.news": 900, "listed.runs": 300, "listed.unclocked": 200,
    "listed.only_a_clock": 500, "listed.overtaken": 300, "listed.called": 900, "listed.addressed": 1500, "listed.rivals": 900, "listed.brief": 200, "listed.recipient": 700, "listed.fits": 500,
    "listed.heading": 500, "listed._bones": 300, "listed.nth": 500, "listed.misheard": 1500, "listed.question": 300, "listed.sight": 700, "listed.told": 700, "listed.head_of": 200, "listed.sings": 500,
    "listed.again": 500, "listed.places": 200, "listed.route": 300, "listed.look": 700, "listed.drawing": 900, "listed.risky_keys": 200, "listed.parse": 6000, "listed.beside": 700, "listed.holds": 500,
    "listed.meant": 1500, "listed._text": 200, "listed.numbers": 300, "listed.named": 300,
    "agent.worded": 100, "agent.proof_of": 900, "agent.looks": 500, "agent.squeezed": 100, "agent.choice": 700, "eyes.wrong_length": 400, "eyes.told_of": 300, "eyes.pressable": 200,
    "research.subject": 200, "research.link": 100, "research.tidy": 200, "research.safe": 200, "research.material": 50, "research.digest": 200, "research.address": 200, "research.marked": 200, "research.around": 200, "research.notes": 50,
}  # fmt: skip

NAMES = "Asha Rao|Asha Rao Work|Asha|Tom Hill|Tom Reed|Tom|Priya Nair|Prea Nair|Kaveen Anna|Noor|Mia Falk|Family group|Team Lunch|José García|அம்மா|Dr. Rao|Mary Ann".split("|")
WORDS = "Save|Don't save|Cancel|Reply|Send|Add to cart|Remove|Delete|Open settings|Search|Type a message|Message Asha Rao|Password|New password|Verification code|User name|Card number|Lunch|Groceries|Milk|Budget 2026.xlsx|Monday 12:00|0:04 / 2:15|10:42 PM|12:30|3.50 $|Error: wrong password|Please enter a date|Saved successfully|G-482917|my password is tiger77|Chat|WhatsApp|All|New|Claude|Inbox (3)|Tab one - Memory usage - 120 MB|Settings|2:30am|2:30am (1 hr)|2:30am.5|Show more|Back|History|Finish report|Loading…|–|x".split("|")
SAID = "Open Asher Rao|Write to Asha that I am late|Tell Tom hello|message Priya|Mute the third chat|open the second mail|Sev|open the chart with Kaveen Enna|click on Ashurao|go to cloud code|delete the first file|write a reply to Noor in the chat|Remove the milk|reply to Tom from work|open Rao's chat|call Mary Anne|send it to Mia Falk and Tom|Add Milk and Eggs to the Groceries list|Pick 2:30 am|play the next song|what is this song called|I was walking in the rain when you came to me my love|close the tap|open Asha Rao\nIn the user's own words, all of it is to be done: \"open my chat with asha\"|find a flat\nThen the user said: \"the second one\"|type it\nThe user answered: yes, \"Asha\"".split("|")
AFTER = ["", "", "", " 9:58 PM See you tomorrow", ", 2 unread", " yesterday hi", " Work", " typing…", ": hello"]


def screen(dice, states=True):
    from ffdrive import listed as L

    rows, y = [], 60
    kinds = [L.ROW, L.ROW, L.BUTTON, L.BUTTON, L.TEXT, L.TEXT, L.LINK, L.EDIT, L.TREE, L.CELL, L.CHECK, L.COMBO, L.TAB, L.MENU, L.OPTION, L.GROUP, L.IMAGE, L.SLIDER, L.SPIN, L.LIST, L.HEAD, L.CUSTOM, L.SPLIT, 50033]
    if dice.random() < 0.3:
        rows.append(dict(title="Page", kind=L.DOC, rect=(0, dice.choice([0, 80]), 900, 700), enabled=True, selected=False, value=dice.choice(["", "A long text\n\nwith  lines", "Your code is 482917\nBye"])))

    def one(title, kind, rect):
        row = dict(title=title, kind=kind, rect=rect, enabled=dice.random() > 0.08, selected=dice.random() < 0.12)
        if states:
            field = kind in (L.EDIT, L.COMBO, L.SPIN, L.DOC, L.SLIDER)
            row.update(value=dice.choice([None, "", "Tuesday", "12:00", "482917", "a longer text  with\nlines", "https://example.com/x"]) if field else None, togglable=kind == L.CHECK or dice.random() < 0.04, toggle=dice.choice([0, 1, 2, None]), focused=field and dice.random() < 0.2, expanded=dice.choice([None, None, 0, 1, 3]), readonly=field and dice.random() < 0.25, help=dice.choice([None, "", "Close this tab", "Password"]) if not title else "", id=dice.choice(["", "", "CloseButton", "btn_more-items", "a1b2c3", "passwordField"]))
        if dice.random() < 0.03:
            row["locked"] = True
        return row

    for _ in range(dice.randint(1, 16)):
        kind = dice.choice(kinds)
        x, wide, high = dice.choice([10, 10, 330, 600]), dice.choice([280, 280, 90, 40]), dice.choice([16, 24, 60])
        title = dice.choice([dice.choice(NAMES) + dice.choice(AFTER), dice.choice(WORDS), dice.choice(WORDS), ""])
        rows.append(one(title, kind, (x, y, wide, high)))
        if kind in (L.ROW, L.TREE, L.CELL):  # what is in a line: its name, a button, a column
            for _ in range(dice.randint(0, 3)):
                rows.append(one(dice.choice([title.split(" 9")[0], title, dice.choice(WORDS), dice.choice(NAMES)]), dice.choice([L.TEXT, L.BUTTON, L.LINK, L.EDIT]), (x + dice.choice([4, 90, 180]), y + dice.choice([2, high // 2]), 60, 12)))
        y += dice.choice([0, high + 2, high + 10])
    return rows


def line(dice, rows):
    """A line of the model, right or nearly so."""
    n = dice.randint(0, len(rows) + 2)
    row = rows[n - 1] if 0 < n <= len(rows) else None
    name = dice.choice([row["title"] if row else "Save", row["title"] if row else "Tom", "Save", "field " + (row["title"] if row else "Add"), "a button without a name", str(n), ""])[:60]
    x, y = dice.randint(0, 1200), dice.randint(0, 800)
    place = dice.choice([f"{x},{y}", f"({x}, {y})", f"{x}.5, {y}"])
    text = dice.choice(["hello", "Buy milk\\nCall Tom", '"quoted text"', "12:30", "", "a: b", 'say \\"hi\\"', "https://example.com/a?b=c", "1. Open it"])
    verb = dice.choice(["click", "double", "right", "hover", "Click", "hover over"])
    forms = [
        f"{verb} {name} #{n}", f"{verb} {name} #{n}", f"{verb} at {place}: the {name}", f"{verb} {name}", f"click {name} #{n} holding ctrl", f"click at {place} with ctrl + shift: it", f"drag {name} #{n} to Trash #{dice.randint(1, 9)}",
        f"drag at {x},{y} to {y},{x}: the slider", f"drag at {place} to {y},{x} to 5,6 to 7, 8: along the path", f"type {name} #{n}: {text}", f"add {name} #{n}: {text}", f"pick {name} #{n}: {text}", f"type: {text}", f"type {name}: {text}", f"pick Day: {text}", f"write {name} #{n}: {text}",
        f"write at {place}: {text}", f"write note1 at {place} size 40, color red: {text}", f"write near #{n} bold: {text}", f"draw circle: {place} radius 20", f"draw a red arrow: {x},{y} to {y},{x} width 3", f"draw box1 box: #{n}", f"draw line: {x},{y} {y},{x} 5,5", f"draw mark box #{n} green", f"draw rectangle: {x},{y} to {y},{x}, filled", "draw line: 5,5",
        f"change note1: size 60, not bold, at {place}", "change note1 colour blue, font Comic Sans, plain", "erase note1", "erase all.", "watch: the score", f"scroll {dice.choice(['up', 'down', 'left', 'right'])}", f"scroll at {place} down 3", f"scroll {name} #{n} down", f"scroll {name} #{n} to the bottom", "scroll to the very top", "scroll all the way down to the end", "scroll down 99",
        f"press {dice.choice(['enter', 'ctrl+s', 'ctrl + w', 'alt+f4', 'win+r', 'windows + x', 'ctrl+shift+t', 'delete', 'f5', 'any key', 'ctrl+alt+delete', 'down x5', 'win+l', 'ctrl+q', 'shift+delete', 'the enter key twice'])}",
        f"open {dice.choice(['Notepad', 'https://example.com/very/long?x=1', '\"YouTube Music\".', 'my mail'])}", "switch to Edge", "go back to the mail", "focus Notepad", "new tab", "open a new tab", "previous tab.", "go back", "refresh the page", "reload", "close", "close the window", "close tab", "close this browser tab", "close all other tabs: Asha #3", "close other tabs",
        f"find: {text}", f"read: {text}", f"select: {text}", f"search: {text}", f"note: {text}", f"say: {text}", f"now: {text}", f"keep: {text}", f"remember: {text}", f"learn: {text}", f"keep link {name} #{n}: {text}", f"keep this page: {text}", "keep page", f"note add: {text}", f"always messages: Tanglish", "always answers = English", "forget 3", "forget: number #12.",
        "take the code", "enter code.", "type the code", "minimize: Edge.", "minimise", "allow", "allow it: yes", "small window to the top left", "small window: larger", "small window lower right.", "small window", "volume up", "volume: 40 %", "mute", "volume 7000", "media next", "media: pause.", "chess: play e4", "chess best move", "more", "none", "none. It is a song", "more: things",
        "wait", "look", "wait: it loads", f"done: {text}", "done", f"ask: Which {name}?", f"stuck: {text}", "- a point", "2. Open the settings", "• and this", "```", "```python", "Some words that are no order", "", "  indented text", "fast: hit them all", "fast 60: draw it", "fast 90 seconds: go", "click(find('Play'))\nwhile True:\n    break", "end", "end.", "fast again", "fast again #2: once more", "1) click Save #3", f"* {verb} {name} #{n}",
    ]
    return dice.choice(forms)


def more(notes):
    from ffdrive import agent, eyes, listed, research

    dice = random.Random(33)
    area = (0, 0, 960, 900)
    said = [*SAID, *phrases()[::6]]
    asked = [None, dict(title="Type a message", kind=listed.EDIT, rect=(330, 800, 300, 40), enabled=True, selected=False), dict(title="Message to Asha Rao", kind=listed.EDIT, rect=(330, 700, 300, 40), enabled=True, selected=False)]
    before = []
    for n in range(900):
        entries = screen(dice)
        rows = listed.shortlist(entries, area, dice.random() < 0.3, dice.random() < 0.2)
        if dice.random() < 0.15:
            rows = listed.together(rows, listed.shortlist(screen(dice), area)[:4])
        for r in rows:
            if dice.random() < 0.02:
                r.update(sealed=True, filled=dice.random() < 0.5)
            if dice.random() < 0.02:
                r.update(console=True, value="C:\\> dir\n\nerror: not found\n")
            if dice.random() < 0.02:
                r["small"] = True
        shown = listed.public(rows)
        listed.written(rows), listed.written(shown), listed.news(before, rows), listed.unclocked(rows)
        changed = [dict(r) for r in rows if dice.random() > 0.1]
        for r in changed:
            if dice.random() < 0.15:
                r["title"] = {"10:42 PM": "10:43 PM", "0:04 / 2:15": "0:05 / 2:15", "12:30": "12:31", "3.50 $": "13.50 $"}.get(r["title"], r["title"] if dice.random() < 0.7 else dice.choice(WORDS))
            if dice.random() < 0.08:
                r["selected"] = not r["selected"]
        saw = listed.news(rows, changed)
        ticked = [dict(r, title={"10:42 PM": "10:43 PM", "0:04 / 2:15": "0:05 / 2:15", "12:30": "12:31"}.get(r["title"], r["title"])) for r in rows]
        listed.only_a_clock(rows, changed), listed.only_a_clock(rows, ticked), listed.overtaken(dice.choice(["It costs 3.50 dollars", "12:30 is free", "nothing"]), [saw, 'new: text "159 dollars"; gone: text "59 dollars"; now: x'], [*changed, dict(title="159 dollars")][: len(changed) + 1])
        task = dice.choice(said)
        for r in dice.sample(rows, min(len(rows), 3)):
            listed.private(r), listed.runs(r), listed.called(r["title"], r.get("head") or ""), listed.rivals(task, r, rows), listed.again(r, changed), listed.beside(r, rows), agent.looks(r)
        listed.addressed(task, rows, dice.choice(asked)), listed.nth(task, rows), listed.misheard(task, rows), eyes.told_of(rows, area), eyes.pressable(rows)
        listed.heading(rows, asked[dice.randint(1, 2)])
        for _ in range(3):
            text = line(dice, rows)
            for order in listed.parse(text, True):
                listed.meant(order, rows)
        if n < 700:
            story = [dice.choice(["clicked Save", "typed Milk: done", "clicked Add: nothing happened", "opened Notepad", "press enter: refused"]) for _ in range(dice.choice([0, 3, 30]))]
            told = dict(title=dice.choice(["", "Inbox - Mail"]), context=dice.choice(["", "It is Friday."]), playing=dice.choice(["", "“Rain” is playing in Edge", "“Rain” is paused"]), tips=dice.choice(["", listed.TIPS["terminal"]]), before=dice.choice([None, ("Mail", "item Tom #1")]), hint=dice.choice(["", listed.HINT]), size=dice.choice([None, (1200, 800)]), why=dice.choice(["", "", "", "it is a password manager"]), drawn=dice.choice([(), ["note1 at 5,5: hi"]]), screen=dice.choice(["", "The screen goes to 1920,1080."]), spared=dice.random() < 0.3, small=dice.choice([(), ["a film in its own window"]]))
            others, kept = dice.choice([(), ["Edge", "Notepad"]]), dice.choice([(), ["Lunch, Friday"]])
            listed.told(task, "Edge", rows if dice.random() > 0.05 else [], story, others, kept, **told)
            listed.sight(task, "Edge", rows, story, others, kept, **told)
            listed.question(task, "Edge", rows if dice.random() > 0.05 else [], story, others, kept, title=told["title"], tips=told["tips"], before=told["before"], seen=dice.choice([(), [("Mail", "text Hi #1")]]), claim=dice.choice(["", "It is saved."]), hint=told["hint"], picture=dice.random() < 0.4)
            listed.brief(story, dice.choice([20, 5]), dice.choice([20, 2]))
        claim = dice.choice(["Milk -> checkbox shown", "Lunch is there", "the list shows Asha Rao", "Tom -> missing", f"{n % 9}", "Saved as “Budget 2026.xlsx”", "Milk is no longer listed", 'it says "a longer text with"'])
        agent.proof_of(claim, rows, dice.choice(["", 'new: text "Lunch"; gone: item "Milk"', '- item Tom Hill #3 (selected)\nbutton Save #4']), dice.choice(["", "Milk", "“Lunch”"]))
        before = rows
    # whole answers
    rows = listed.shortlist(screen(random.Random(1)), area)
    for _ in range(2600):
        text = "\n".join(line(dice, rows) for _ in range(dice.randint(1, 7)))
        listed.parse(text, True), listed.parse(text)
    for pattern in made(listed, 10):
        listed.parse(pattern, True), listed.parse(pattern), listed.drawing(pattern), listed.look(pattern), listed.route(pattern), listed.places(pattern), listed.risky_keys(pattern)
    for text in ["win + r", "Windows+X", "super+l.", "meta + e", "win+l", "ctrl+c", "windows  +  r"]:
        listed.risky_keys(text)
    looks = ["size 40", "size: 3.5", "color red", "colour #ff8800", "in blue", "width=3", "radius 12", "filled", "not filled", "unfilled", "capsule", "no capsule", "plain", "bold", "not bold", "non-bold", "italic", "normal", "font Georgia", "font bold", "font: Times New Roman, size 3", "grey", "GOLD", "x"]
    for _ in range(600):
        listed.look(dice.choice([", ", " "]).join(dice.sample(looks, dice.randint(1, 4))))
    for text in [*said, *tested("listed")[:500]]:
        listed.recipient(text), listed.sings(text), listed.head_of(text), listed.numbers(text), listed._text(text), listed.misheard(text, rows), listed.sings(text + " and I will wait for you until the end of all time")
        listed.named(dice.choice(["Example Films", "www.reddit.com", "the app", "WhatsApp"]), text), listed.holds(text, dice.choice(["Asha", "Tom Hill", "the chat", "it", "Rao"]))
    for a in [*NAMES, *WORDS]:
        listed._bones(a), listed.called(a), listed.called(a + dice.choice(AFTER), dice.choice(["", a]))
        for b in dice.sample(NAMES, 6):
            listed.fits(a, b)
    # choices and proof
    offers = ["2:30am", "2:30am (1 hr)", "2:30pm", "12:00 PM", "12:00pm sharp", "Tuesday", "Tue", "1", "10", "10.5", "Straße", "STRASSE 5", "Germany (+49)", "Germany"]
    for want in [*offers, "2:30 am", "12:00 pm", "tues", "", "strasse", "germany", "0", "2:30"]:
        for _ in range(12):
            agent.choice(want, dice.sample(offers, dice.randint(1, 8)))
        agent.squeezed(want)
    for task in said[:20]:
        agent.worded(task), agent.worded(task, task.upper() + "."), agent.worded(task, "do it all"), agent.worded(task, "do it all", False)
    for number in ["98765 43210", "+91 98765 43210", "0987654321", "919876543210", "12345", "+1 (555) 123-4567", "555-1234", "+44 20 7946 0958", "abc", "99999999999999999", "9876543"]:
        for country in ("IN", "US", "CA", "DE", ""):
            eyes.wrong_length(number, country)
    # long texts
    page = "\n".join(dice.choice([*said, *WORDS, "", "== History ==", "A sentence about rain and the river that goes on for a while.", "Best mattress 2026 for back sleepers", "Read more", "my password is tiger77!X", "• a point"]) for _ in range(120))
    links = [(n + 1, name) for n, name in enumerate(dice.sample([*WORDS, "Best mattress 2026 for back sleepers and others", "Read more", "A sentence about rain and the river"], 30))]
    for room in (300, 2000, 36000):
        research.marked(page, links, room), research.around(page, dice.sample(page.splitlines(), 5), room), research.around(page, ["nothing like that at all"], room)
        for start in range(0, 100, 9):
            some = "\n".join(page.splitlines()[start:]) * dice.choice([1, 3])
            research.around(some, [one for one in dice.sample(some.splitlines(), 6)] + ["A sentence about rain"], room)
    for text in [page, *tested("research")[:120]]:
        research.tidy(text), research.safe(text), research.digest(text), research.subject(text[:80]), research.link(text[:60])
    for reply in ["SAY: It rains.\n- one\n- two\n\nNotes:\n3. three", "**Bold** answer\n* a\n# Head\n---\nb", "", "Say it: well\n• x"]:
        research.digest(reply)
        research.notes("Rain", research.digest(reply)[1])
    for url in ["https://www.example.com/a/ref=sr_1_2?utm_source=x&id=5&ref=abc", "https://www.google.com/url?q=https://example.com/x%20y&sa=D", "https://example.com/?q=a+b&empty=&gclid=1#part", "https://example.com/plain?x=%E0%AE%95", "not a url", "https://a[b/", "https://shop.example/dp/B0?th=1&psc=1&qid=99&sr=8-1", "https://www.google.co.in/url?url=http://a.example/&x=1"]:
        research.address(url)
    research.material("text", "what is it", "https://example.com")
