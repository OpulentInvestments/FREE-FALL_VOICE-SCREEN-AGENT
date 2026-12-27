"""Conversations that nobody has thought of. Every step is chosen by chance, out of what can happen at that moment: somebody says or types something,
the task process tells something, asks or ends, time goes by, a button is pressed.

    XENODE_SEED=1 XENODE_MANY=300 python -B migration/talks.py ROOT PACKAGES wild > talks.json

XENODE_PARTS=1: also phrases for passwords, dictation, memory, numbers and the grid.
"""

import os
import random

PARTS_TOO = bool(os.environ.get("XENODE_PARTS"))
ONE = [
    "Open my mail", "Write to Asha that I am late", "Find the shoes", "Play the film", "Put milk on the groceries list", "What is the time in Tokyo?", "How long is the film?",
    "Read it to me", "Send it", "Search for a blue lamp", "Tell me what stands there", "Answer the first mail and then open the calendar", "Open YouTube and play something",
    "Write a short poem about rain in Notepad", "Draw a circle around the red button", "Make the text larger", "Book the train to Chennai on Friday at 10:30", "Open the vault",
    "Go to Reddit", "Go to Notes", "Open Notes", "Switch to Notes", "Show me the news", "What does this mean?", "Turn on the lamp in the kitchen", "Sort the list by date", "Email Ravi",
]  # fmt: skip
MORE = [
    "No, the other one", "And the socks", "Actually make it Friday", "Then send it", "I mean the second one", "to Priya", "the one from work", "someone else", "purple elephants", "Yes but later",
    "Delete it", "That I am late", "The blue one", "Not that one", "But before that open the calendar", "With butter", "at half past ten", "Mum, dinner is ready", "I told him already", "She is coming tomorrow",
    "The kettle is on", "Hello?", "What did he say?", "Hey Ada, open my mail", "Ada", "Freefall, open my mail", "Hey Freefall", "Freefall's mail", "It takes 25 minutes", "Room 101 please",
]  # fmt: skip
PLAIN = [
    "Scroll down", "Scroll up", "Scroll to the top", "Press enter", "Press escape", "Press F5", "Undo that", "Copy that", "Volume up", "Louder", "Set the volume to 40", "volume 270", "Mute", "Unmute",
    "Pause the music", "Play the video", "Play the song", "Next song", "What is playing?", "Resume the music", "Open Paint", "Open the calculator", "Open Notepad", "New tab", "Close this tab", "Go back",
    "Minimize this window", "Show the desktop", "Maximize this window", "Switch to Notepad", "Close this window", "Close this", "Open settings", "ஸ்க்ரோல் டவுன்", "Press control s",
]  # fmt: skip
WORDS = [
    "Stop", "Stop", "Stop!", "Stop it", "Cancel", "Top", "Wait", "Hold on", "Pause", "Continue", "Continue", "Go on", "Go ahead", "Skip", "Skip this", "Next step", "Again", "Try again", "Do it again",
    "Quiet", "Be quiet", "Emergency stop", "Okay", "Right", "Mm-hmm", "Thank you", "Hm.", "Please", "  ", "...", "Yes", "Yes", "No", "No", "Yes, please", "Yes, send it", "Okay, do it", "No, to Priya",
    "Yeah sure", "No problem", "What?", "What did you say?", "Say that again", "Which one?", "Read on", "Read it again", "நிறுத்து", "ஆமாம்", "Never mind", "Forget it", "I don't know", "Leave it",
]  # fmt: skip
OWN = [
    "What are you doing?", "What is happening?", "What did you do?", "What did you hear?", "Help", "Are you there?", "Drive mode", "View mode", "Go to sleep", "Okay bye bye, stop listening", "Wake up", "Status",
    "Close Freefall", "How far are you?", "Did it work?", "Are you done?",
]  # fmt: skip
RISKY = ["Shut down the computer", "Restart the computer", "Turn off the Wi-Fi", "Log me out of Windows", "Lock the computer", "Restart"]
DRAWN = ["Clear the screen", "Erase the drawing", "Remove everything you drew"]
SET = ["Larger captions", "Smaller captions", "Speak more", "Speak less", "Speak slower", "Keep it", "Undo", "How many credits are left?", "Reply to me in English from now on", "Write my messages in Tamil", "Reply as I speak"]
PARTS = [
    "Show numbers", "Two", "Hide numbers", "Show grid", "Five", "Click", "Keep scrolling", "Faster", "Hold shift", "Let go of shift", "Click Save", "Click Reply", "Start dictation", "Stop dictation", "Type hello there", "Scratch that",
    "Correct there to where", "Remember that I like tea", "What do you know about me?", "Forget that I like tea", "When I say morning, open Notepad", "Morning", "I am not alone", "I am alone", "Log me in", "Save a login", "My password is marigold",
    "My password is", "Marigold", "I have a code", "4 8 2 9 1 3", "Kilo, seven, papa", "The code is 4821", "My user name is asha",
]  # fmt: skip

NOWS = ["", "", "I look at the list", "Creating the event", "I open Notepad"]
FACTS = ["the red one costs 20", "Rovers v United on 21 January", "a fact"]
ASKS = [
    "What shall I write?", "Shall I write to Asha Rao or to Asha Iyer?", "This page wants you to sign in. Say “continue” when you have.", "I can't find “Midnight Rain” on this page. Shall I search for it?",
    "Notepad asks: Do you want to save changes to a.txt? Say “Save”, “Don't save” or “leave it open”.", "Which window do you mean?",
]  # fmt: skip
YES = [
    "Send this to Asha Rao? It goes to Asha Rao.", 'Click "Pay now"', "Delete the selected file", "Empty the Recycle Bin", 'Click "Allow this time"', "Close this window without saving", "", "Move “notes” to the folder Archive", "Restart the computer",
]  # fmt: skip
if PARTS_TOO:
    ASKS += ["What is the code?", "What is the password?"]
ENDS = dict(
    done=["Your mail is open.", "It takes 142 minutes.", "", "The note is there.", "It is 10:30 there."],
    unverified=["I pressed Send, but I could not see the result.", ""],
    failed=["I could not open that.", "No window is in front.", ""],
    blocked=["This window guards passwords.", "This window runs as administrator. My clicks don't arrive there."],
    stopped=["Stopped.", "Stopped.", "you took over (left button)", "", "The task was interrupted."],
    asked=ASKS,
    error=["I could not verify the target."],
)
TROUBLE = [("network", "There is no internet at the moment."), ("timeout", "The answer took too long."), ("overloaded", "The model is too busy at the moment."), ("rate_limit", "The model needs a short break.")]


class Walk:
    def __init__(self, rnd, long):
        self.r, self.left, self.asks, self.confirms = rnd, long, 0, 0

    def one(self, *all):
        """One of these, each with its weight."""
        return self.r.choices([what for what, _ in all], [weight for _, weight in all])[0]

    def words(self, d):
        pick, asks = self.r.choice, bool(d.confirmation or d.own.question)
        lists = [(ONE, 4), (MORE, 3), (PLAIN, 4), (WORDS, 14 if asks else 6), (OWN, 1), (RISKY, 0.4), (DRAWN, 0.4), (SET, 0.6)]
        if d.pending_q or d.plan.asked:
            lists += [(MORE, 6)]
        if PARTS_TOO:
            lists += [(PARTS, 5)]
        return pick(self.one(*lists))

    def says(self, d):
        ear, text = d.listener, self.words(d)
        if ear.active and not ear.asleep and d.plan.enabled() and self.r.random() < 0.8:
            return "say", text
        return self.one(("type", 3), ("field", 1)), text

    def result(self):
        r = self.r
        status = self.one(("done", 10), ("unverified", 2), ("failed", 2), ("blocked", 1), ("stopped", 2), ("asked", 4), ("error", 0.5))
        more = {}
        if status == "done":
            kind = self.one(("", 10), ("none", 1.5), ("more", 1.5), ("drawn", 1), ("say", 1))
            if kind:
                more[kind] = True
        if status in ("done", "failed", "asked", "stopped") and r.random() < 0.4:
            more["heard"] = r.choice([0, 1, 2])
        if r.random() < 0.2:
            more["actions"] = r.choice([0, 1, 4])
        if r.random() < 0.1:
            more["sighted"] = r.sample(["game.exe Chess", "paint.exe Drawing", "notes.exe Notes"], 2)
        if r.random() < 0.1:
            more["permitted"] = r.sample(["app:bank.exe", "secret.exe Vault", "notes.exe Notes"], 2)
        if status == "asked" and r.random() < 0.15:
            more["routed"] = "clarify"
        if r.random() < 0.2:
            more.update(total_ms=r.choice([800, 12345]), calls=r.choice([1, 3]))
        return "tell", dict(ev="result", status=status, summary=r.choice(ENDS[status]), **more)

    def tells(self, d):
        """Something from the task process."""
        r = self.r
        ev = self.one(
            ("progress", 6), ("ask", 5), ("confirm", 3), ("told", 1), ("noted", 1), ("style", 0.7), ("heeded", 1.5), ("free", 0.7), ("log", 1.5), ("ink", 0.7), ("aside", 0.3), ("ring", 0.2), ("start", 0.5), ("route", 0.3),
            ("failure", 0.2),
        )  # fmt: skip
        if ev == "progress":
            many = r.randrange(4)
            return "tell", dict(ev=ev, now=r.choice(NOWS), story=[f"line {k}" for k in range(many)], facts=r.sample(FACTS, r.randrange(3)), found=r.choice(["", "", "what it read"]), silent=[], links=[])
        if ev == "ask":
            self.asks += 1
            use = r.choice(["see", "see", "act", "read", "page", "wish"])
            return "tell", dict(ev=ev, id=f"q{self.asks}", use=use, text='In front: Notes, window "Notes"\nlist', effort=r.choice(["", "low", "medium"]), **(dict(image="aGk=") if r.random() < 0.3 else {}))
        if ev == "confirm":
            self.confirms += 1
            return "tell", dict(ev=ev, id=f"c{self.confirms}", summary=r.choice(YES), reason="", app="notes")
        more = dict(
            told=lambda: dict(text=r.choice(["It is about a town.", "The code is 482913."])), noted=lambda: dict(text=r.choice(["likes tea", "x" * 80])), heeded=lambda: dict(ok=r.random() < 0.5),
            style=lambda: dict(key=r.choice(["types_in", "answers_in", "tone"]), value=r.choice(["", "ta", "en", "klingon"])), free=lambda: dict(summary="An advertisement comes first, then “The film”."),
            log=lambda: dict(msg=r.choice(["Esc twice: stopping", "you took over (left button): stopping", "waited for the page"])), ink=lambda: dict(name=r.choice("ab"), kind="circle", x=400, y=300, radius=60),
            ring=lambda: dict(x=300, y=300, text="Sending", seconds=2), failure=lambda: dict(failure="slow", path="click"),
        )  # fmt: skip
        return "tell", dict(ev=ev, **more.get(ev, dict)())

    def waits(self):
        return "wait", self.one((0.0, 10), (0.1, 3), (0.4, 2), (1.0, 5), (2.0, 3), (3.7, 2), (5.0, 1), (12.5, 1), (26.0, 1), (61.0, 1), (125.0, 0.5), (301.0, 0.5), (601.0, 0.3))

    def beside(self, d):
        """What is done beside the talking."""
        r, ear = self.r, d.listener
        what = self.one(
            ("button", 5), ("talks", 1.5), ("listens", 0.7), ("sleeps", 0.4), ("heed", 1), ("set", 1), ("begin", 1), ("local", 1.5), ("field", 3), ("escape", 1), ("elsewhere", 0.7), ("esc", 1), ("shortcut", 0.7),
        )  # fmt: skip
        if what == "button":
            works = d.task or d.plan.busy or d.pending_q or d.confirmation  # else it turns the microphone off
            return what, self.one(("pill", 3 if works or PARTS_TOO else 0), ("stop", 1), ("emergency", 1), *((("yes", 8), ("no", 5)) if d.confirmation or d.own.question else ()))
        if what == "talks":
            return what, not ear.talking_since
        if what == "listens":
            return what, not ear.active
        if what == "sleeps":
            return what, not ear.asleep
        if what == "heed":
            return what, r.random() < 0.6, r.random() < 0.4
        if what == "set":
            return what, *r.choice([
                ("voice_replies", True), ("voice_replies", False), ("quiet", True), ("quiet", False), ("mode", "view"), ("mode", "drive"), ("private", True), ("private", False), ("local_direct_tasks", False),
                ("local_direct_tasks", True), ("learn", False), ("ask_first", True), ("head_start", False), ("drawing", False), ("activity_log", False), ("activity_log", True), ("cloud_models", {}), ("cloud_models", dict(local="model-1")),
            ])  # fmt: skip
        if what == "begin":
            return what, r.choice(["open YouTube and", "Open Notepad and write", "open paint", "Go to Reddit and", "write a note"]), r.random() < 0.3, r.random() < 0.3
        if what == "local":
            return what, r.choice(["point", "drag", "roll", "dictate"] if PARTS_TOO else ["point", "drag"]), "a click", dict(x=5, y=6, hwnd=42)
        if what == "field":
            return what, self.words(d)
        if what == "shortcut":
            return what, r.choice([2, 2, 3])
        return (what,)

    def next(self, d, now):
        """The next step, or None at the end."""
        self.left -= 1
        if self.left < 0:
            return None
        task = d.task
        cloud, host = bool(task) and d.task_kind == "cloud", bool(task) and d.task_kind != "cloud"
        gone = host and task.reported or cloud and task.over is not None
        what = self.one(
            ("say", 1 if gone else 5), ("wait", 4), ("beside", 0.3 if gone else 1.6), ("end", 9 if gone and host else 0.25 if host else 0), ("tell", 5 if host and not gone else 0),
            ("result", 2.5 if host and not gone else 0), ("model", 4 if d.asked else 0), ("answered", 5 if cloud and not gone else 0),
        )  # fmt: skip
        if what == "say":
            return self.says(d)
        if what == "wait":
            return self.waits()
        if what == "beside":
            return self.beside(d)
        if what == "end":
            return "end", 0 if task.reported else self.r.choice([0, 1])
        if what == "tell":
            return self.tells(d)
        if what == "result":
            return self.result()
        if what == "model":
            if self.r.random() < 0.2:
                code, error = self.r.choice(TROUBLE)
                return "model", dict(error=error, code=code)
            return "model", self.r.choice(["click Mail #1", "done: ok", "say It is ten.\nwait"])
        return "answered", self.r.choice([dict(answer="A ball of ice and dust.", usage=dict(input=5, output=9)), dict(error="There is no internet at the moment.")])


def walks(_clock):
    seed, many = int(os.environ.get("XENODE_SEED", "1")), int(os.environ.get("XENODE_MANY", "300"))
    for n in range(many):
        r = random.Random(f"{seed}/{n}")
        state = r.choice(["Playing", "Paused"])
        talk = dict(title=f"by chance {seed}/{n}", steps=[], voice=r.random() < 0.75)
        if r.random() < 0.3:
            talk["playing"] = [dict(source="Edge", state=state, title="Silver Lines", artist=r.choice(["", "Tara Quill"]))]
        if r.random() < 0.3:
            talk["spare"] = True
        if r.random() < 0.4:
            talk["set"] = dict(voice_replies=True)
        yield talk, Walk(r, r.choice([6, 12, 20, 35])).next
