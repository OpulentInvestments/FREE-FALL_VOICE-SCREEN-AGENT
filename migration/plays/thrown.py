"""Whole tasks by chance: pages, answers, what a click does and what happens meanwhile are thrown together. They look for differences that nobody
has thought of. The first sixty are kept as a recording.

    CHANCE=300:80 bash play.sh thrown        the pieces 300 to 379
"""

import os
import random

from plays import BUTTON, CELL, CHECK, COMBO, CUSTOM, DOC, EDIT, GROUP, IMAGE, LINK, MENU, OPTION, ROW, SPIN, TAB, TEXT, TREE, browser, piece, row, rule, win
from plays.desk import do_work  # noqa: F401

FIRST, _, MANY = os.environ.get("CHANCE", "0:60").partition(":")
SITE = "https://planner.example/"
APPS = [["notepad", "notepad.exe"], ["paint", "mspaint.exe"], ["whatsapp", "WhatsApp!App"], ["powershell", "powershell.exe"], ["spotify", "Spotify!App"], ["settings", "Settings!App"], ["calculator", "Calculator!App"]]
PRESSED = (
    "New event|Save|Cancel|Send|Delete|Reply|Share|Next|Back|Close|Add an item|Create|Yes|No|OK|Buy now|Post|Archive|Settings|Search|Open|Subscribe|Accept all|Reject all|Log out|Don't save|"
    "Today|Play|Pause|Like|More|Submit|Send message|Confirm|Leave group|Clear all|Add to cart|Book|Menu|Profile|Help|Apply|8:30am|Friday|Friday 25|Send code|Edit|Download|Print"
).split("|")
FIELDS = "Title|Day|Start time|Search|Type a message to Asha Rao|Message|To|Subject|Phone number|Comment|Notes|Quantity|Add a comment|Email|Write a reply|Name|City|Code".split("|")
LINES = (
    "Asha Rao 7:01 pm hello|Omar 6:40 pm ok|Mail from Ravi Menon|Mail from Dana Cole, Invoice|Report.docx|Asha Rao|Omar|Chapter 1|Chapter 2|Chapter 3|Monday|Tuesday|Friday 25 December|1:30am|11:30am|"
    "Chile|China|India|Team A v Team B 21 January 1:30 AM|Silver Lines 3:20|Paper Boats"
).split("|")
TEXTS = (
    "Inbox|hello|0:04 / 2:15|3 results|Something went wrong|No connection|You: see you at five|Do you want to save the changes?|Delete 3 items?|All events of Friday|Sign in to go on|We use cookies to make this better.|"
    "Dentist on Friday 8:30am|Total 1,240 rupees|Saved|The message was sent|Loading…|Not found|Do you want to pay 20 dollars?|Your password is marigold7|Card 4111 1111 1111 1111"
).split("|")
TASKS = (
    "Create an event called Dentist on Friday|Send Asha a message that I am late|Tell Omar thanks|Delete this mail|Open chapter 3|What is on this page?|Close all other tabs|Click the red one|Fill in the form|"
    "Reply to Asha: yes, at 5|Save it|Play Silver Lines|Scroll down|Buy the ticket|Find the invoice of Dana Cole and open it|Close this|Write a note about the lunch|Open Reddit and look for sea songs|"
    "மெயிலை அனுப்பு|Move the report to the bin|Tick off the first one|Mark the second line|When does Team A play?|Set the timer to 25 minutes|Sign me in|Log out|Draw a circle around the total|Go on until it is over|"
    "Change the day to Friday and the time to 1:30am, then save it, but leave the title as it is|Accept the cookies|Put it in my calendar|Copy the text into my notepad"
).split("|")
SAID = "No, the other one|stop there|and also the second one|Friday|send it|thanks mum|close this|yes|அதை அனுப்பு|not that|go on".split("|")
KEYS = "enter|escape|tab|space|down|down x3|left|ctrl+s|ctrl+a|ctrl+c|ctrl+v|delete|ctrl+enter|alt+tab|f5|ctrl+t|ctrl+shift+t|win+l|win+r|alt+left|w|w x5|backspace|ctrl+z|page down|shift+tab|ctrl+x|alt+tab x2|win+tab".split("|")
WINDOWS = {
    31: lambda page: win(31, "WhatsApp", "whatsapp.root.exe", rect=(0, 0, 1000, 720), page=page, cls="WinUIDesktopWin32WindowClass", product="WhatsApp"),
    21: lambda page: win(21, "Untitled - Notepad", "notepad.exe", rect=(80, 60, 900, 660), page="paper"),
    41: lambda page: win(41, "Drawing", "draw.exe", page=page, rect=(0, 0, 1280, 760)),
    51: lambda page: win(51, "Command prompt", "windowsterminal.exe", page="pane", cls="CASCADIA_HOSTING_WINDOW_CLASS"),
    61: lambda page: win(61, "Tiles - level 3", "tiles.exe", page="game", rect=(0, 0, 1200, 760)),
    71: lambda page: win(71, "Documents", "explorer.exe", page=page, cls="CabinetWClass"),
    12: lambda page: browser(12, ("Mail", "https://mail.example/", page), ("Reddit", "https://www.reddit.com/", "p1")),
}
SITES = [
    dict(url=SITE + "a", title="Page A", page="p1"), dict(url=SITE, title="Planner", page="p0"), dict(url="https://www.google.com/search", title="search - Google", page="p2", takes=0.9),
    dict(url="https://www.reddit.com/", title="Reddit", page="p3"), dict(url="https://news.example/", title="News", page="p1", takes=2.5),
]  # fmt: skip


class Maker:
    def __init__(self, seed):
        self.d = random.Random(seed * 7919 + 13)
        self.names = []  # what stands on some page, for the answers

    def some(self, all_, most):
        return self.d.sample(all_, self.d.randint(0, min(most, len(all_))))

    def often(self, chance):
        return self.d.random() < chance

    # ---- what is there
    def control(self, x, y):
        d = self.d
        kind = d.choice((BUTTON,) * 8 + (EDIT,) * 4 + (LINK, LINK, ROW, ROW, ROW, TEXT, TEXT, TEXT, COMBO, COMBO, CHECK, TAB, MENU, OPTION, CELL, TREE, CUSTOM, GROUP, IMAGE, SPIN, DOC))
        more, wide, high = {}, d.choice((60, 120, 170, 300)), 32
        if kind in (EDIT, COMBO, SPIN, DOC):
            name = d.choice(FIELDS)
            more["value"] = d.choice(("", "", "", "Monday", "8:30am", "hello there", "Dentist", "a\nb\nc"))
            if self.often(0.08):
                more["readonly"] = True
            if self.often(0.15):
                more["focused"] = True
            if kind == DOC:
                wide, high = 420, 160
        elif kind in (ROW, OPTION, CELL, TREE, LINK):
            name = d.choice(LINES if kind != LINK or self.often(0.6) else PRESSED)
            if kind == LINK and self.often(0.7):
                more["value"] = d.choice((SITE + "a", SITE + "b", "https://news.example/7", "javascript:void(0)"))
            if kind != LINK:
                wide = 340
                more["selected"] = self.often(0.2)
        elif kind == TEXT:
            name, wide = d.choice(TEXTS), d.choice((200, 400))
        elif kind == CHECK:
            name = d.choice(("Remember me", "Milk", "Bread", "All day"))
            more["toggle"] = d.choice((0, 1))
        elif kind in (CUSTOM, GROUP, IMAGE):
            name = d.choice(("", "Picture of a boat", "Panel"))
        else:
            name = d.choice(PRESSED)
        if self.often(0.04):
            name = ""
        if self.often(0.05):
            more["enabled"] = False
        if self.often(0.08) and kind in (BUTTON, COMBO, MENU):
            more["expanded"] = d.choice((0, 1))
        if name:
            self.names.append((name, kind))
        return row(name, kind, x, y, wide, high, **more)

    def page(self):
        d, rows = self.d, []
        for line in range(d.randint(2, 11)):
            x = 20
            for _ in range(d.choice((1, 1, 2, 3))):
                one = self.control(x + d.randint(0, 20), 96 + 48 * line + d.randint(-2, 2))
                rows.append(one)
                x += one["rect"][2] + 30
        if self.often(0.15):
            rows.append(row(d.choice(("Password", "", "Your password")), EDIT, 40, 640, 300, 34, sealed=True, value=d.choice(("", "marigold7"))))
        if self.often(0.15) and rows:
            rows.append(dict(d.choice(rows), rect=[d.randint(20, 700), d.randint(100, 640), 170, 32]))  # two of one name
        if self.often(0.12):
            rows += [row("We use cookies to make this better.", TEXT, 40, 560, 400), row("Accept all", BUTTON, 40, 600, 170, 36), row("Reject all", BUTTON, 230, 600, 170, 36)]
        page = dict(rows=rows)
        if self.often(0.4):
            page["title"] = d.choice(("New event", "Page A", "Search results", "Mail", "Sign in", "Saved", "Error"))
        if self.often(0.15):
            page["films"] = [[d.randint(300, 600), d.randint(200, 400), d.randint(20, 400), d.randint(20, 300)]]
        if self.often(0.3):
            page["text"] = " \n".join(d.sample(TEXTS + LINES, 6)) + "\nThe kick-off is on 21 January 2027 at 1:30 AM."
        if self.often(0.3):
            page["links"] = [[name, d.choice((SITE + "a", SITE + "b", "https://news.example/7"))] for name in self.some(LINES, 4)]
        if self.often(0.3):
            page["hidden"] = [self.control(40, 300) for _ in range(d.randint(1, 4))]
        if self.often(0.4):
            page["far"] = d.choice((0.0, 50.0, 100.0))
        return page

    # ---- what happens
    def effect(self, hwnd, deep=0):
        d = self.d
        name = d.choice(self.names)[0] if self.names else "x"
        what = d.choice(("page",) * 5 + ("title", "drop", "row", "value", "select", "shift", "later", "later", "add", "silent", "front", "gone", "toggle", "none"))
        if what == "page":
            return dict(page=[hwnd, f"p{d.randint(0, 3)}"])
        if what == "title":
            return dict(title=[hwnd, d.choice(("Saved", "Planner (1)", "Planner (2)", "Error", "Done - Planner"))])
        if what == "drop":
            return dict(drop=[hwnd, name])
        if what == "row":
            return dict(row=[hwnd, dict(self.control(d.randint(20, 600), d.randint(100, 640)), top=self.often(0.3))])
        if what == "value":
            return dict(value=[hwnd, d.choice(FIELDS), d.choice(("", "x", "Friday", "9:00am"))])
        if what in ("select", "toggle"):
            return {what: [hwnd, name]}
        if what == "shift":
            return dict(shift=[hwnd, name, d.randint(-40, 40), d.randint(-40, 90)])
        if what == "later" and deep < 2:
            return dict(later=[d.choice((0.2, 0.6, 1.0, 1.6, 2.8)), [self.effect(hwnd, deep + 1)]])
        if what == "add":
            title = d.choice(("Really?", "Save as", "Update available", "Call"))
            return dict(add=win(13, title, d.choice(("msedge.exe", "draw.exe", "call.exe")), rect=(200, 200, 760, 560), pid=d.choice((110, 410, 130)), page=f"p{d.randint(0, 3)}", float=self.often(0.2)))
        if what == "silent":
            return dict(silent=[hwnd, d.choice((0.4, 1.6, 3.0))])
        if what == "front":
            return dict(front=d.choice(list(WINDOWS) + [11]))
        if what == "gone":
            return dict(gone=13)
        return dict(value=[hwnd, "nobody", ""])

    def rules(self, hwnds):
        d, out = self.d, []
        for name, kind in self.names:
            if self.often(0.45):
                hwnd = d.choice(hwnds)
                how = d.choice(("click",) * 8 + ("double", "right", "hover"))
                out.append(rule(f"{how} {name}", *[self.effect(hwnd) for _ in range(d.choice((1, 1, 2)))], **(dict(times=1) if self.often(0.2) else {})))
        for key in self.some([one for one in KEYS if " x" not in one], 6):
            out.append(rule(f"press {key}", self.effect(d.choice(hwnds))))
        if self.often(0.3):
            out.append(rule("click ", self.effect(d.choice(hwnds))))
        if self.often(0.2):
            out.append(rule("scroll down", self.effect(d.choice(hwnds))))
        return out

    def meanwhile(self, hwnds):
        d, out = self.d, []
        if self.often(0.3):
            out.append([round(d.uniform(0.2, 9), 2), [self.effect(d.choice(hwnds))]])
        if self.often(0.2):
            at = round(d.uniform(0.2, 8), 2)
            out.append([at, [dict(voice=d.choice(("hold", "speaks")))]])
            out.append([round(at + d.uniform(0.2, 2.5), 2), [dict(voice=d.choice(("go", f"said {d.choice(SAID)}", f"said {d.choice(SAID)}", "secret code 482913")))]])
        if self.often(0.04):
            out.append([round(d.uniform(0.5, 9), 2), [dict(voice="stop")]])
        if self.often(0.05):
            at = round(d.uniform(0.5, 6), 2)
            out += [[at, [dict(nobody=True)]], [round(at + d.uniform(0.1, 1.2), 2), [dict(nobody=False)]]]
        return out

    # ---- what the model says
    def place(self):
        return f"{self.d.randint(-10, 1290)},{self.d.randint(-10, 810)}" if self.often(0.2) else f"{self.d.randint(20, 900)},{self.d.randint(90, 680)}"

    def name(self, *kinds):
        d = self.d
        fit = [one for one, kind in self.names if not kinds or kind in kinds] or ["Nothing"]
        name = d.choice(fit) if self.often(0.93) else d.choice(PRESSED + FIELDS + LINES)
        return name + (f" #{d.randint(1, 14)}" if self.often(0.5) else "")

    def line(self):
        d = self.d
        fields = (EDIT, COMBO, SPIN, DOC)
        word = lambda: d.choice(("Dentist", "see you at five", "Friday", "1:30am", "hello [link 1]", "9:00am", "Lunch with Omar at 12:30", "rm -rf x", "12+30", "marigold", "வணக்கம்", "a\\nb", "0798123456", "+91 98765 43210"))
        return d.choice((
            *[lambda: f"click {self.name()}"] * 12,
            lambda: f"click {self.name()} holding {d.choice(('ctrl', 'shift', 'ctrl+shift'))}",
            lambda: f"click at {self.place()}: {d.choice(('the tile', 'Save', 'Delete', ''))}",
            lambda: f"click at {self.place()}\nclick at {self.place()}\nclick at {self.place()}",
            lambda: f"double {self.name()}", lambda: f"right {self.name()}", lambda: f"hover {self.name()}", lambda: f"hover at {self.place()}: the wheel",
            lambda: f"drag {self.name()} #{d.randint(1, 9)} to {self.name()} #{d.randint(1, 9)}", lambda: f"drag at {self.place()} to {self.place()}: it",
            lambda: f"drag at {self.place()} to {self.place()} to {self.place()}",
            *[lambda: f"type {self.name(*fields)}: {word()}"] * 5, lambda: f"add {self.name(*fields)}: {word()}", *[lambda: f"type: {word()}"] * 3,
            lambda: f"pick {self.name(COMBO)}: {d.choice(LINES + ['Friday', 'Monday'])}", lambda: f"select: {d.choice(('hello', 'there', 'b'))}",
            *[lambda: f"press {d.choice(KEYS)}"] * 5, *[lambda: d.choice(("scroll down", "scroll up", "scroll right", "scroll down 12", "scroll to the bottom", "scroll to the top"))] * 2,
            lambda: f"scroll {self.name(ROW, TREE)} #3 down", lambda: f"find: {d.choice(LINES + TEXTS)}", lambda: f"read: {d.choice(('when is it', 'all prices'))}",
            lambda: f"open {d.choice(('notepad', 'WhatsApp', 'reddit.com', SITE + 'a', 'Nonsense', 'powershell', 'Edge', 'taskbar', 'Mail', '[link 1]', 'news.example', 'spotify', 'Edge 2'))}",
            lambda: f"minimize {d.choice(('', 'WhatsApp', 'Notepad', 'Edge'))}", lambda: "take code", lambda: "enter code", lambda: "allow", lambda: f"small window: {d.choice(('top left', 'bottom right', 'close', 'bigger', 'smaller', 'away', 'left'))}",
            lambda: f"search: {d.choice(('sea songs', 'my password is marigold7', 'Team A'))}", lambda: f"note: {word()}", lambda: f"note add: {word()}",
            lambda: d.choice(("volume up", "mute", "volume 30", "media pause", "media play")), lambda: d.choice(("close", "close tab", "close other tabs", "close other tabs: Mail")),
            lambda: f"keep: {d.choice(TEXTS + LINES)}", lambda: f"keep link {self.name(LINK)} #2: good", lambda: "keep page: here", lambda: f"remember: {d.choice(('Their name is Omar', 'My password is marigold7'))}",
            lambda: "learn: They take Reddit for songs", lambda: f"always {d.choice(('messages', 'answers'))}: {d.choice(('Tamil', 'Tanglish', 'Klingon', 'as they speak'))}", lambda: "forget 1",
            lambda: f"write a at {self.place()}: Here", lambda: f"write a at #{d.randint(1, 9)}: Here", lambda: f"draw b {d.choice(('circle', 'box', 'arrow', 'line'))}: #{d.randint(1, 9)}", lambda: f"draw c line: {self.place()} {self.place()}",
            lambda: "change a: color red, size 60", lambda: "erase all", lambda: "watch: the ball", lambda: "say: One moment", lambda: "wait", lambda: "look", lambda: "none", lambda: "more", lambda: "press the big button",
            lambda: f"now: {d.choice(TASKS)[:30]}",
        ))()  # fmt: skip

    def end(self):
        d = self.d
        return d.choice((
            "done: ok", "done: The form is open.", "done: It is saved.", "done: Dentist is on Friday at 8:30.", "done: Sent.", "done: It starts at 1:30 AM on 21 January.", "done: Nothing is there.", "done: Silver Lines is playing.",
            "ask: Which one?", "stuck: It is not there.", "stuck: The page requires an account.", "done",
        ))  # fmt: skip

    def answer(self):
        d = self.d
        lines = [self.line() for _ in range(d.choice((1, 1, 1, 2, 2, 3, 4)))]
        if self.often(0.35):
            lines.append(self.end())
        return "\n".join(lines) + ("\n" if self.often(0.5) else "")

    def make(self, seed):
        d = self.d
        pages = {f"p{n}": self.page() for n in range(4)}
        pages["paper"] = dict(rows=[row("Text editor", DOC, 90, 120, 780, 500, value=d.choice(("", "", "my own list", "a\nb")), focused=True)])
        pages["pane"] = dict(rows=[row("Text", TEXT, 10, 10, 200), row("", DOC, 0, 60, 990, 600, value=d.choice(("C:\\> dir\nC:\\>", "Loading 3 of 9")), console=True, focused=True)])
        pages["game"] = dict(rows=[row("Tiles", TEXT, 10, 10, 60, 20)], films=[[100, 100, 500, 400]] if self.often(0.4) else [])
        tabs = [("Planner", SITE, "p0")] + ([("Mail", "https://mail.example/", "p1"), ("News", "https://news.example/", "p2")] if self.often(0.4) else [])
        windows = [browser(11, *tabs)] if self.often(0.7) else []
        for one in d.sample(list(WINDOWS), d.choice((0, 1, 1, 2, 3)) if windows else d.choice((1, 1, 2))):
            windows.append(WINDOWS[one](f"p{d.randint(0, 3)}"))
        if self.often(0.12):
            windows.insert(0, win(98, "Film", "film.exe", rect=(700, 420, 1000, 640), float=True, tool=True, cls="x", page="small"))
            pages["small"] = dict(rows=[row("Pause", BUTTON, 720, 600, 60, 30), row("Close", BUTTON, 940, 430, 40, 30)])
        front = next(one["hwnd"] for one in windows if one["hwnd"] != 98)
        hwnds = [one["hwnd"] for one in windows]
        stage = dict(pages=pages, rules=self.rules(hwnds), apps=APPS, later=self.meanwhile(hwnds), sites=SITES)
        if self.often(0.3):
            stage["playing"] = [dict(source="Edge", state=d.choice(("Playing", "Paused")), title="Silver Lines", artist=d.choice(("", "The Boats")))]
        if self.often(0.2):
            stage["taskbar"] = [3, self.often(0.5)]
            windows.append(win(90, "", "explorer.exe", cls="Shell_TrayWnd", rect=(0, 752, 1280, 800), page="bar"))
            pages["bar"] = dict(rows=[row("Start", BUTTON, 10, 756, 40, 40), row("Task view", BUTTON, 60, 756, 40, 40, id="TaskViewButton"), row("Edge - 1 running window", BUTTON, 110, 756, 40, 40), row("Show hidden icons", BUTTON, 1000, 756, 30, 40)])
        ways = {}
        if self.often(0.12):
            ways["asks_first"] = True
        if self.often(0.12):
            ways["always"] = True
        if self.often(0.25):
            ways["sight"] = d.choice(("norm1000", "none"))
        memo = {}
        if self.often(0.4):
            memo["context"] = "Today is Sunday 27 December 2026, 10:00, in the country IN.\nThe user is called Mira."
        if self.often(0.2):
            memo["story"] = ['click "Save": nothing on the screen changed, so it is not sure whether it worked', "read all prices: 5 | 6"]
            memo["silent"], memo["facts"], memo["trouble"] = self.some(["Save", "Send"], 1), ["Dentist is at 9"], d.randint(0, 3)
        if self.often(0.2):
            memo["known"], memo["writes"] = ["Their name is Mira", "They like tea"], d.choice(("", "ta-latin", "en"))
        if self.often(0.15):
            memo["links"] = [[1, "Post", SITE + "a"]]
        answers = dict(
            see=[self.answer() for _ in range(d.randint(2, 7))] + [self.end()],
            wish=[d.choice(("yes", "no")) for _ in range(4)], scope=[d.choice(("yes", "no")) for _ in range(3)], check=[d.choice(("yes: Dentist -> Dentist on Friday", "no: the day is wrong", "look", "unseen", "yes")) for _ in range(4)],
            proof=[d.choice(("ok", "ok", "wrong: the day is Monday")) for _ in range(4)], page=[d.choice(("The match is at 1:30 AM [link 1]", "nothing", "Two rooms: 1,200 and 3,400 [link 2]")) for _ in range(4)],
        )  # fmt: skip
        args = dict(task=d.choice(TASKS), answers=answers, yes=[self.often(0.6) for _ in range(5)], seconds=240)
        if memo:
            args["memo"] = memo
        if ways:
            args["ways"] = ways
        if self.often(0.25):
            args["pace"], args["thinks"] = d.choice((15, 40, 90)), d.choice((1.5, 3.0))
        if self.often(0.1):
            args["before"] = [["prepare"], ["wait", d.choice((0.5, 2.0))]]
        return f"by chance {seed}", piece(windows, front=front, **stage), "work", args


def all():
    return [Maker(seed).make(seed) for seed in range(int(FIRST), int(FIRST) + int(MANY or 60))]
