"""Pieces made at random: windows that move, close, hang or lie over each other, rows that change while the pointer is on its way, clicks, drags,
wheels, keys, notes and tabs in any order, a stop at any moment, and the hand of the user in between.

    CHANCE=SEED:MANY bash play.sh chance

Each seed makes other pieces. What was once different stays in the repository as migration/fixtures/plays-chance.json: `KEPT` names those pieces.
"""

import os
import random

from plays import BUTTON, CELL, CHECK, COMBO, DOC, EDIT, GROUP, IMAGE, LINK, MENU, OPTION, ROW, SPIN, TAB, TEXT, TREE, row, rule, win
from plays.hands import *  # noqa: F403  the ways to play them
from plays.hands import __dict__ as _hands

globals().update({name: act for name, act in _hands.items() if name.startswith("do_")})
del globals()["all"]

PEOPLE = "Asha Rao|Asha Menon|Tom Berg|Tom|Lea Sommer|Philippa Berg|Kaveen Anna|Kaveen Kumar|Priya Nair|Noor|Meera Shah|Zoë|Mary Ann|அம்மா|Team Lunch".split("|")
CONTROLS = "Reply|Save|Send|Settings|Cancel|OK|Search|Details|New event|Next|Back|Add to cart|Save and close|Close|Delete|Allow|Sign in|Menu|Help|Copy|Reply all|Share|Play|Subscribe|Dark mode|Today|Archive|Don't save|Edit profile|1|A".split("|")
LATER = ["", "", "", " 9:58 PM See you", ", 2 unread", " yesterday", " Work", ": hello", " - draft", " (2)"]
WORDS = "Milk|Two words|Hello, வணக்கம்!|naïve €5|One\nTwo|Nice 😀|Three\nshort\nlines|a|Ab 9 ü|x = 1|“quoted”|tab\there|A longer sentence that goes on for a while.".split("|")
KEYS = "enter|escape|tab|ctrl+s|ctrl+c|down x5|down x20|ctrl+shift+t|alt+f4|f5|win+d|shift+tab x2|pagedown|ctrl+w|space|ctrl+plus|menu|numpad7|alt+left|win+tab|right x3|ctrl+a|backspace x4|home|f11".split("|")
SITES = [("Shop - Memory usage - 80 MB", "https://shop.example.com/"), ("Gmail", "https://mail.example.org/"), ("Wiki: Cats", "https://en.example.net/wiki/Cats"), ("Shop", "https://shop.example.com/milk"), ("News", "https://news.example.com/"), ("New tab", ""), ("Player", "https://play.example.com/"), ("Sign in to your account", "https://login.example.com/")]


class Chance:
    """One stage, and what is done on it."""

    def __init__(self, seed):
        self.dice = random.Random(seed)
        self.wide, self.high = self.dice.choice([(1280, 800), (1280, 800), (1280, 800), (1920, 1080), (2560, 1440)])
        self.pages, self.windows, self.names, self.own = {}, [], [], self.dice.choice([0, 0, 0, 77])

    def often(self, share):
        return self.dice.random() < share

    # ---- what is there
    def rect(self, small=False):
        dice = self.dice
        if small:
            x, y = dice.randrange(0, self.wide - 200, 10), dice.randrange(0, self.high - 100, 10)
            return x, y, x + dice.randrange(60, 520, 10), y + dice.randrange(30, 320, 10)
        if self.often(0.4):
            return 0, 0, self.wide, self.high - 40
        x, y = dice.randrange(-60, self.wide // 2, 10), dice.randrange(-20, self.high // 2, 10)
        return x, y, x + dice.randrange(260, self.wide - 100, 10), y + dice.randrange(200, self.high - 60, 10)

    def rows(self, rect):
        """A list, some buttons and fields. Some lie half outside, some under others."""
        dice, out = self.dice, []
        l, t, r, b = rect
        y = t + 60
        for _ in range(dice.randrange(0, 6)):
            name = dice.choice(PEOPLE)
            kind, high = dice.choice([ROW, ROW, ROW, TREE, OPTION, CELL]), dice.choice([24, 40, 50])
            wide = max(40, min(500, r - l - 220))
            out.append(row(name + dice.choice(LATER), kind, l + 200, y, wide, high, selected=self.often(0.12)))
            if self.often(0.5):
                out.append(row(name, TEXT, l + 210, y + 4, 90, 16))
            if self.often(0.2):
                out.append(row(dice.choice(["See you on Friday", dice.choice(PEOPLE), "ok"]), TEXT, l + 210, y + 22, 140, 14))
            y += high + dice.choice([4, 12])
        for _ in range(dice.randrange(0, 8)):
            kind = dice.choice([BUTTON, BUTTON, BUTTON, LINK, CHECK, COMBO, EDIT, TAB, TEXT, MENU, SPIN, IMAGE, GROUP])
            x, y = dice.randrange(l - 30, max(l + 1, r - 20)), dice.randrange(t - 10, max(t + 1, b - 10))
            one = row(dice.choice(CONTROLS + PEOPLE), kind, x, y, dice.choice([20, 80, 120, 300]), dice.choice([16, 26, 34]), enabled=self.often(0.93), selected=self.often(0.07))
            if kind in (EDIT, COMBO, SPIN):
                one["value"] = dice.choice(["", "", "tea", "Monday"])
                if self.often(0.06):
                    one["sealed"] = True
            if kind == CHECK or self.often(0.05):
                one["toggle"] = dice.choice([0, 1])
            out.append(one)
        fields = [one for one in out if one["kind"] in (EDIT, COMBO, SPIN)]
        if fields and self.often(0.4):
            dice.choice(fields)["focused"] = True
        return out

    def page(self, rect, kind=""):
        name = f"p{len(self.pages)}"
        dice, rows, more = self.dice, self.rows(rect), {}
        l, t, r, b = rect
        if kind == "note":
            rows = [row("Text editor", DOC, l + 10, t + 60, r - l - 20, b - t - 70, value=dice.choice(["", "", "Shopping\n1. Milk\n2. Eggs", "hello", "- a\n- b"]), focused=self.often(0.9))]
        elif kind == "question":
            answers = dice.choice([("Save", "Don't save", "Cancel"), ("Yes", "No"), ("Discard", "Keep"), ("OK",), ("Leave", "Stay")])
            rows = [row(dice.choice(["Do you want to save changes to Notes?", "Leave this page?", "Really?"]), TEXT, l + 20, t + 40, 300, 20)]
            rows += [row(name, BUTTON, l + 20 + 100 * n, t + 100, 90, 28) for n, name in enumerate(answers)]
        elif kind == "tabs":
            for n, name in enumerate(dice.sample(["main.txt", "other.txt", "notes.txt"], dice.randrange(1, 4))):
                rows += [row(name, TAB, l + 10 + 170 * n, t + 40, 160, 30, selected=n == 0), row(dice.choice([f"Close {name}", "Close", "Close tab"]), BUTTON, l + 140 + 170 * n, t + 44, 20, 20)]
        elif kind == "folder":
            rows.append(row("Address: C:\\" + dice.choice(["Papers", "Trips"]), TEXT if self.often(0.2) else 50021, l + 100, t + 10, 500, 24))
        elif kind == "player":
            songs = dice.sample(["Silver Lines", "Parsley", "Blue Door", "Copper Moon", "Silver Lines"], dice.randrange(1, 5))
            rows = [row(dice.choice(["Evening songs - YouTube Music", "Clips"]), DOC, l, t + 90, r - l, b - t - 90, value=dice.choice(["https://music.youtube.com/playlist?list=PL7", "https://www.youtube.com/watch?v=x1", "https://songs.example/list"]))]
            for n, name in enumerate(songs):
                rows += _hands["song"](n, name, dice.choice(["The Band", "Ada Finch"]))[dice.choice([0, 0, 1]) :]
            if self.often(0.3):
                rows += [row("Play (k)", BUTTON, l + 100, t + 500, 60, 40)]
        if self.often(0.5):
            more["far"] = dice.choice([0.0, 20.0, 97.0, 100.0])
        if self.often(0.2):
            more["films"] = [[l + 210, t + 70, dice.choice([40, 400]), dice.choice([20, 200])]]
        if self.often(0.1):
            more["title"] = dice.choice(["Inbox - Mail", "Untitled", "Asha Rao", "Sign in"])
        self.pages[name] = dict(rows=rows, **more)
        self.names += [one["title"] for one in rows]
        return name

    def window(self, hwnd, kind=None):
        dice, rect = self.dice, self.rect()
        kind = kind or dice.choice(["app"] * 5 + ["mail", "mail", "notepad", "notepad", "edge", "edge", "edge", "folder", "editor", "player", "shell", "chat", "own", "admin", "safe", "calc", "question", "sign in", "tool", "ghost"])
        if kind == "question" and (hwnd == 11 or self.windows and self.windows[0].get("owner")):
            kind = "app"  # nobody belongs to itself
        more = dict(rect=rect, pid=hwnd * 10)
        if self.often(0.1):
            more["minimised"] = True
        elif self.often(0.1):
            more["maximised"] = True
        if self.often(0.06):
            more["stubborn"] = True
        if self.often(0.06):
            more["silent"] = dice.choice([-1.0, 0.4, 2.0, 9.0])
        if self.often(0.05):
            more["cloaked"] = True
        if kind == "edge" or kind == "player" and self.often(0.7):
            tabs = [dict(title=t, url=u, page=self.page(rect, "player" if kind == "player" or t == "Player" else ""), active=False) for t, u in dice.sample(SITES, dice.randrange(1, 5))]
            dice.choice(tabs)["active"] = True
            if self.often(0.3):
                tabs[0]["past"] = ["https://en.example.net/"]
            if self.often(0.3):
                more["shut"] = [dict(title="Gmail", url="https://mail.example.org/", page=self.page(rect))]
            return win(hwnd, "", dice.choice(["msedge.exe", "msedge.exe", "msedge.exe", "chrome.exe", "firefox.exe"]), cls="Chrome_WidgetWin_1", tabs=tabs, **more)
        made = dict(
            app=lambda: win(hwnd, dice.choice(["Talk", "Planner", "Untitled - Paint", "Budget 2026.xlsx - Excel", "Asha Rao - Talk", "Maps"]), dice.choice(["talk.exe", "planner.exe", "mspaint.exe", "excel.exe"]), product=dice.choice(["", "Talk", "Microsoft Excel"]), page=self.page(rect), **more),
            mail=lambda: win(hwnd, "Mail", "mail.exe", product="Blue Mail", page=self.page(rect), **more),
            notepad=lambda: win(hwnd, dice.choice(["Notes - Notepad", "Untitled - Notepad", "*todo.txt - Notepad"]), "notepad.exe", cls="Notepad", page=self.page(rect, dice.choice(["note"] * 5 + ["question"])), **more),
            folder=lambda: win(hwnd, dice.choice(["Papers", "Trips", "Downloads"]), "explorer.exe", cls="CabinetWClass", page=self.page(rect, "folder"), **more),
            editor=lambda: win(hwnd, "Code", "editor.exe", page=self.page(rect, "tabs"), **more),
            player=lambda: win(hwnd, "Film", "player.exe", page=self.page(rect, "player"), **dict(more, float=self.often(0.6), bare=self.often(0.5), rect=self.rect(True))),
            shell=lambda: win(hwnd, "Commands", dice.choice(["cmd.exe", "windowsterminal.exe"]), page=self.page(rect), **more),
            chat=lambda: win(hwnd, dice.choice(["Holiday plans - Claude", "Port the app - Claude", "ChatGPT"]), dice.choice(["claude.exe", "claude.exe", "chatgpt.exe"]), product=dice.choice(["Claude", "ChatGPT"]), page=self.page(rect), **more),
            own=lambda: win(hwnd, "Freefall", "pythonw.exe", page=self.page(rect), **dict(more, pid=77, float=True, bare=True, rect=self.rect(True))),
            admin=lambda: win(hwnd, "Task Manager", "taskmgr.exe", page=self.page(rect), elevated=True, **more),
            safe=lambda: win(hwnd, "Passwords", "keepass.exe", page=self.page(rect), **more),
            calc=lambda: win(hwnd, "Calculator", "applicationframehost.exe", inner=dict(hwnd=hwnd + 500, title="Calculator", cls="Windows.UI.Core.CoreWindow", exe="calculatorapp.exe", pid=hwnd * 10 + 1, rect=list(rect)), page=self.page(rect), **more),
            question=lambda: win(hwnd, "Mail", "mail.exe", page=self.page(rect, "question"), **dict(more, owner=11, pid=110, rect=self.rect(True))),
            tool=lambda: win(hwnd, "Palette", "paint.exe", tool=True, page=self.page(rect), **dict(more, rect=self.rect(True))),
            ghost=lambda: win(hwnd, "Mail", "mail.exe", cls="Ghost", page=self.page(rect), **more),
        )  # fmt: skip
        if kind == "sign in":
            return win(hwnd, "Sign in to your account", "msedge.exe", page=self.page(rect), **more)
        return made[kind]()

    # ---- what happens
    def title(self):
        return self.dice.choice(self.names or ["Save"])

    def effect(self, deep=0):
        dice, some = self.dice, self.dice.choice(self.windows)
        hwnd, name = some["hwnd"], self.title()
        way = dice.randrange(24)
        if way < 4:
            return dict(shift=[hwnd, name, dice.choice([0, 0, 5, -40, 200]), dice.choice([0, 2, 60, -80, 400])])
        if way < 6:
            return dict(drop=[hwnd, name])
        if way == 6:
            return dict(row=[hwnd, dict(self.dice.choice(self.rows(some["rect"]) or [row("Sent", TEXT, 300, 300)]), top=self.often(0.3))])
        if way < 9:
            return dict(page=[hwnd, dice.choice(list(self.pages))])
        if way == 9:
            return dict(value=[hwnd, name, dice.choice(["typing", "", "42"])])
        if way == 10:
            return dict(title=[hwnd, dice.choice(["Inbox (3) - Mail", "Asha Rao - Talk", "Sign in", some["title"] + " *"])])
        if way == 11:
            return dict(select=[hwnd, name])
        if way == 12:
            return dict(toggle=[hwnd, name])
        if way == 13:
            return dict(gone=hwnd)
        if way == 14:
            return dict(front=hwnd)
        if way == 15 and len(self.windows) < 9:
            one = self.window(30 + len(self.windows))
            self.windows.append(one)
            return dict(add=one)
        if way == 16:
            return dict(silent=[hwnd, dice.choice([0.3, 1.5, 4.0, 400.0])])
        if way == 17:
            return dict(pointer=[dice.randrange(self.wide), dice.randrange(self.high)])
        if way == 18:
            return dict(hold=[dice.choice([0x10, 0x11, 0x12, 0x5B, 0x41]), self.often(0.6)])
        if way == 19:
            return dict(voice=dice.choice(["stop", "stop", "hold", "go", "faster"]))
        if way == 20 and self.often(0.3):
            return dict(shut=self.often(0.7))
        if way == 21 and self.often(0.3):
            return dict(nobody=self.often(0.6))
        if way == 22:
            return dict(plays=[dict(source="Edge", state=dice.choice(["Playing", "Playing", "Paused"]), title=dice.choice(["Silver Lines", "Parsley", "Buy more shoes"]), artist=dice.choice(["", "The Band"]))])
        return dict(later=[dice.choice([0.05, 0.4, 1.2, 3.0]), [self.effect(deep + 1)]]) if deep < 2 else dict(shift=[hwnd, name, 0, 30])

    def rules(self):
        dice, out = self.dice, []
        for _ in range(dice.randrange(0, 7)):
            hwnd = dice.choice(self.windows)["hwnd"]
            when = dice.choice(["click {n}", "click {n}", "click {n}", "click *", "double {n}", "right {n}", "drag {n} > {m}", "drag *", "press {k}", "press *", "close {w}", "scroll down", "scroll up", "open {o}", "close tab {t}"])
            when = when.replace("{n}", self.title()).replace("{m}", self.title()).replace("{k}", dice.choice(["ctrl+w", "ctrl+s", "enter", "alt+left", "ctrl+t", "f5", "escape"])).replace("{w}", str(hwnd))
            when = when.replace("{o}", dice.choice(["notepad.exe", "mspaint.exe", "calc.exe", "explorer.exe"])).replace("{t}", dice.choice(SITES)[0])
            out.append(rule(when, *[self.effect() for _ in range(dice.choice([0, 1, 1, 1, 2]))], times=dice.choice([0, 0, 1])))
        return out

    # ---- what is done
    def spot(self):
        """A place in a window: with the control that stands there, or only the dot."""
        dice = self.dice
        some = dice.choice([w for w in self.windows if not w.get("minimised")] or self.windows)
        page = next((t["page"] for t in some.get("tabs", ()) if t["active"]), some.get("page"))
        rows = self.pages.get(page, {}).get("rows") or []
        if rows and self.often(0.75):
            one = dice.choice(rows)
            x, y, w, h = one["rect"]
            at = dict(x=x + w // 2, y=y + h // 2, hwnd=some["hwnd"])
            if self.often(0.7):
                at |= dict(title=one["title"], role=one["kind"], rect=[x + dice.choice([0, 0, 0, 2, 30]), y, w, h])
            return some, at
        l, t, r, b = some["rect"]
        return some, dict(x=dice.randrange(l - 20, r + 20), y=dice.randrange(t - 20, b + 20), hwnd=some["hwnd"])

    def said(self):
        """A plain command, or None when it is none of those that Windows carries out alone."""
        from ffdrive import router as R, window_actions as WA

        dice = self.dice
        app = lambda: dice.choice(["Mail", "Notepad", "Edge", "the browser", "Claude", "Talk", "Paint", "the calculator", "Code", "file explorer", "Excel", "ChatGPT", "it", "this", "this window", "the other window", "Planner", "Zebra", "Film", "the second Claude window", "Commands", "Gmail"])
        text = dice.choice(
            ["minimize {a}", "maximize {a}", "restore {a}", "close {a}", "close {a}", "switch to {a}", "go to {a}", "minimize everything", "show the desktop", "scroll down", "scroll up a bit", "scroll to the bottom", "scroll to the top", "scroll down in {a}", "scroll down a lot", "open a new tab", "next tab", "previous tab", "close this tab", "close the tab", "close all other tabs", "close all tabs except {t}", "reopen the closed tab", "go back", "go forward", "close this", "open {a}", "open {a} and maximize it", "minimize {a} and switch to {b}", "close {a} and open {b}", "open {b} and scroll down", "close the {t} tab", "previous window"]
        )
        text = text.replace("{a}", app()).replace("{b}", app()).replace("{t}", dice.choice(["Gmail", "Shop", "zebra", "this one", "News"]))
        if self.often(0.12):
            asked = dice.choice(['Do you mean "Notepad"?', "Which window do you mean? Please give a distinctive title.", "Notepad asks: Do you want to save changes to Notes? Say “Save”, “Don't save” or “leave it open”.", "Mail asks: Really? Say “Discard” or “leave it open”."])
            text += f"\nYou asked: {asked}\nThe user answered: " + dice.choice(["yes", "no", "save it", "don't save", "leave it open", "Mail", "discard it", "the second one", "cancel"])
        chain, _ = WA.continuation(text, R.parse)
        chain = chain or WA.plan(text, R.parse) or [R.parse(text)]
        fits = lambda one: one is not None and (one.kind == "open_app" if isinstance(one, R.Plan) else one.kind not in ("move", "snap", "settings", "full", "select_tab"))
        return text if all_(map(fits, chain)) else None

    def act(self):
        from ffdrive import onpage

        dice = self.dice
        way = dice.choice(["click"] * 6 + ["run"] * 9 + ["step"] * 4 + ["put"] * 2 + ["point"] * 6 + ["move", "focus", "focus", "aim", "aim", "which", "play", "play"])
        focus = dice.choice([0, 0, 0, self.windows[0]["hwnd"], dice.choice(self.windows)["hwnd"]])
        if way == "click":
            name = self.title() if self.often(0.8) else dice.choice(CONTROLS + PEOPLE)
            if self.often(0.4):
                name = name.split(" ")[0]
            if self.often(0.2) and len(name) > 3:  # as it is heard
                at = dice.randrange(len(name))
                name = name[:at] + dice.choice(["", "a", "e", "h"]) + name[at + 1 :]
            more = dict(name=name.strip() or "Save", what=dice.choice(["", "", "", "chat", "button", "link", "field", "tab", "exact", "item"]), wait=dice.choice([0.3, 0.6, 2.0]))
            if self.often(0.3):
                more["named_apps"] = ["claude.exe"]
            return "click", more
        if way == "run":
            for _ in range(20):
                if text := self.said():
                    return "run", dict(text=text, focus=focus)
            way = "step"
        if way == "step":
            kind = dice.choice(["press", "press", "press", "note", "note", "add"])
            more = dict(kind=kind, text=dice.choice(KEYS) if kind == "press" else dice.choice(WORDS), focus=focus)
            if kind == "add":
                more |= dict(hwnd=dice.choice([12, 0, 77, *(w["hwnd"] for w in self.windows)]), start=dice.choice(["Shopping", "", "hello", "Milk"]))
            return "step", more
        if way == "put":
            return "put", dict(hwnd=dice.choice(self.windows)["hwnd"], text=dice.choice(WORDS), newline=dice.choice([[0x0D], [0x10, 0x0D]]), keys=self.often(0.3))
        if way == "point":
            some, at = self.spot()
            kind = dice.choice(["point", "point", "point", "drag", "drag", "roll"])
            if kind == "point":
                return "point", dict(kind="point", how=dice.choice(["click", "click", "double", "right", "move"]), hold=dice.choice([[], [], [], ["ctrl"], ["ctrl", "shift"], ["alt"]]), **at)
            if kind == "drag":
                return "point", dict(kind="drag", start=at, end=self.spot()[1])
            at = {name: at[name] for name in ("x", "y", "hwnd")}
            return "point", dict(kind="roll", way=dice.choice(["up", "down"]), words=[dice.choice(["", "", "faster", "slower", "up", "down", "hold", "go", "stop"]) for _ in range(dice.randrange(0, 12))] + ["stop"], **at)
        if way == "move":
            points = [[dice.randrange(self.wide), dice.randrange(self.high)] for _ in range(dice.randrange(2, 6))]
            how = dice.choice(["glide", "drag", "trace"])
            return "move", dict(how=how, points=points[:2] if how == "drag" else points)
        if way == "focus":
            return "focus", dict(hwnds=[dice.choice([1, 1, -1]) * dice.choice(self.windows)["hwnd"] for _ in range(dice.randrange(1, 4))], seconds=dice.choice([0.5, 1.0]))
        if way == "aim":
            some, at = self.spot()
            exe = some["exe"] if self.often(0.85) else "mail.exe"
            return "aim", dict(exe=exe, point=[at["x"], at["y"]], how=dice.choice(["click", "click", "double", "right"]), limit=dice.choice([30.0, 30.0, 1.0, 256.0]), still=self.often(0.9))
        if way == "which":
            words = ["claude", "cloud code", "claude 2", "the other claude window", "notepad", "excel", "gmail", "mail", "edge", "browser", "talk", "zebra", "paint", "the", "film", "chat gpt", "planner", "holiday plans", "this", "it", "code", "previous app", "that window", "news"]
            how = dice.choice(["find", "clear", "away", "nearly", "before", "told", "name", "reach", "resolve"])
            if how in ("told", "name", "reach"):
                return "which", dict(how=how, phrases=[w["hwnd"] for w in self.windows])
            if how == "before":
                return "which", dict(how=how, phrases=[1, 2, 5])
            if how == "resolve":
                return "which", dict(how=how, phrases=[[dice.choice(words), dice.choice(["any", "any", "browser"]), self.often(0.5)] for _ in range(8)])
            lead = dict(find=[""], clear=["go to ", "switch to ", "open ", "show me ", "go back to "], away=["minimize ", "hide ", "put away "], nearly=["go to ", "open ", "switch to "])[how]
            return "which", dict(how=how, phrases=[dice.choice(lead) + dice.choice(words) for _ in range(8)])
        while True:
            text = dice.choice(["Play number {n} on this page", "Play the video on this page", "Play this playlist", "Play {s} on this page", "Play this song on this page", "Play the last song on this page", "Play {s} on the screen", "Play some music", "Play {s}", "Play {s} by Ada Finch on this page"])
            text = text.replace("{n}", str(dice.randrange(1, 6))).replace("{s}", dice.choice(["Silver Lines", "Parsley", "Copper", "blue dor", "Midnight Rain"]))
            if onpage.wish(text):
                return "play", dict(text=text)

    def piece(self):
        dice = self.dice
        for n in range(dice.choice([1, 2, 2, 3, 3, 4, 6])):
            self.windows.append(self.window(11 + n))
        act, args = self.act()
        later = sorted(([round(dice.uniform(0, 1.2) if self.often(0.7) else dice.uniform(0, 6), 2), [self.effect()]] for _ in range(dice.choice([0, 0, 1, 1, 2, 3, 5]))), key=lambda one: one[0])
        rules = self.rules()
        shown = [w["hwnd"] for w in self.windows if w["hwnd"] < 30 and not w.get("minimised")]
        front = dice.choice(shown) if shown and self.often(0.95) else 0
        apps = [["calculator", "calc!App"], ["paint", "paint!App"], ["blue mail", "BlueMail"], ["photos", "photos!App"], ["windows terminal", "term!App"]]
        made = dict(
            windows=[w for w in self.windows if w["hwnd"] < 30], front=front, cursor=[dice.randrange(self.wide), dice.randrange(self.high)], screen=[0, 0, self.wide, self.high],
            volume=40, pages=self.pages, rules=rules, later=later, apps=apps if self.often(0.7) else [], own=self.own,
        )  # fmt: skip
        if self.often(0.15):
            made["playing"] = [dict(source="Player", state=dice.choice(["Playing", "Paused"]), title="Old Film", artist="")]
        return made, act, args


all_ = __builtins__["all"] if isinstance(__builtins__, dict) else __builtins__.all
KEPT = []


def all():
    told = os.environ.get("CHANCE", "")
    if told.startswith("@"):  # only these
        numbers = map(int, told[1:].split(","))
    elif told:
        seed, many = map(int, told.split(":"))
        numbers = range(seed * 100000, seed * 100000 + many)
    else:
        numbers = KEPT
    for number in numbers:
        piece, act, args = Chance(number).piece()
        yield f"chance {number}", piece, act, args
