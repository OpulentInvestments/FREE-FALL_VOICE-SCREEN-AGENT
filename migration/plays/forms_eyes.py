"""Passwords and codes while the AI works: what the user reads out goes into its field on this PC, a code comes out of a message, and the AI learns
only that it was written.
"""

from plays import BUTTON, EDIT, ROW, TEXT, piece, row, rule
from plays import desk as desks
from plays.eyes import APPS, whatsapp
from plays.forms import GOOD, SITE, boxes, button, document, edge, field, hidden, page, text, wear


class Desk(desks.Desk):
    def hears(self, words):
        """“read password|the field|Tiger77|sure”: something is read out for a field."""
        if not words.startswith("read "):
            return super().hears(words)
        what, place, said, sure = (words[5:] + "|||").split("|")[:4]
        self.secrets.append(dict(what=what, place=place, text=said, sure=bool(sure), blind=False))
        self.talking = self.speaking = False


def do_work(p, now, task, answers, **more):
    wear(p)
    real, desks.Desk = desks.Desk, Desk
    try:
        return desks.do_work(p, now, task, answers, **more)
    finally:
        desks.Desk = real


def all():
    form = [document(GOOD, field("Email"), hidden(), button("Sign in"), button("Help"))]
    code = [document(SITE + "/code", text("We have sent you a code"), field("Verification code"), button("Verify"))]
    plain = [document("http://example.com/", field("Email"), hidden(), button("Sign in"))]
    message = whatsapp()
    pages = {
        "code": page(*code),
        "boxes": page(document(SITE + "/code", text("We have sent you a code"), *boxes(), button("Verify"))),
        "inside": page(document(SITE + "/home", text("Welcome, Asha"), button("Log out"))),
        "chat": dict(rows=[row("Example Bank", BUTTON, 300, 90, 300, 40), row("Your Example code is 1111", TEXT, 300, 200, 300), row("Your new Example code is 482 913. Do not share it", TEXT, 300, 260, 300), row("Type a message to Example Bank", EDIT, 300, 640, 500, 40, value="")]),
        "quiet": dict(rows=[row("Example Bank", BUTTON, 300, 90, 300, 40), row("Hello Asha", TEXT, 300, 200, 300)]),
        "long": dict(rows=[row("Example Bank", BUTTON, 300, 90, 300, 40)], text="Dear Asha,\nyour one-time password for the login is 4711.\nYours, Example Bank"),
        "list": dict(rows=[row("Example Bank 9:12 Your code is 482913", ROW, 10, 120, 260, 60), row("Asha Rao 7:01 pm hello", ROW, 10, 190, 260, 60)]),
    }

    def one(title, shown, task, answers, windows=None, rules=(), extra=None, front=11, **more):
        there = piece(windows or [edge()], front=front, pages={**pages, "home": page(*shown), **(extra or {})}, rules=list(rules), apps=APPS, **more)
        return title, there, "work", dict(task=task, answers=answers)

    def at(second, *words):
        return dict(later=[[second, [dict(voice="read " + word) for word in words]]])

    ask = "ask: What is your password?"
    sends = [rule("click Sign in", dict(page=[11, "code"])), rule("click Verify", dict(page=[11, "inside"]))]
    yield one("a password while it thinks", form, "Sign me in", ["click Email", "done: You can sign in now"], **at(1.4, "password|password|marigold-77"))
    yield one("a password after the question, and on it goes", form, "Sign me in", ["click Password", "click Sign in", "done: You are in"], rules=sends, **at(2.0, "password|password|marigold-77"))
    yield one("a user name and a password", form, "Sign me in", ["click Help", "click Sign in", "done: ok"], rules=sends, **at(1.4, "user|email|asha@example.com", "password|password|marigold-77"))
    yield one("a password, and there is no field for it", [document(GOOD, text("Hello"), button("Help"))], "Sign me in", ["click Help", ask, "done: ok"], **at(1.4, "password|password|marigold-77"))
    yield one("a password on a page that is not encrypted", plain, "Sign me in", ["click Email", "done: ok"], windows=[edge("http://example.com/")], **at(1.4, "password|password|marigold-77"))
    yield one("and all the same", plain, "Sign me in", ["click Email", "done: ok"], windows=[edge("http://example.com/")], **at(1.4, "password|password|marigold-77|sure"))
    yield one("a code into its field", code, "Finish it", ["click Verification code", "click Verify", "done: ok"], rules=sends, windows=[edge(SITE + "/code")], **at(2.2, "code|code|482913"))
    yield one("a code into boxes", [], "Finish it", ["click Verify", "done: ok"], windows=[edge(SITE + "/code", "boxes")], **at(1.4, "code|code|482913"))
    yield one("a code with too few digits for the boxes", [], "Finish it", ["click Verify", "ask: What is the code?", "done: ok"], windows=[edge(SITE + "/code", "boxes")], **at(1.4, "code|code|4829"))
    yield one("letters for a field", form, "Sign me in", ["click Help", "done: ok"], **at(1.4, "|email|tkm42"))
    yield one("letters for the password field with the cursor", [document(GOOD, field("Email"), hidden(focused=True), button("Sign in"))], "Sign me in", ["click Sign in", "done: ok"], **at(0.6, "||tkm42"))
    yield one("a password into a field that takes only keys", [document(GOOD, hidden(stiff=True), button("Sign in"))], "Sign me in", ["click Sign in", "done: ok"], rules=sends, **at(0.6, "password|password|marigold-77"))
    yield one("a password into an open field", [document(GOOD, field("Password", focused=True), button("Sign in"))], "Sign me in", ["click Sign in", "done: ok"], rules=sends, **at(0.6, "password|password|marigold-77"))

    # ---- a code out of a message
    yield one("a code out of a chat, and into the page", [], "Take the code from Example Bank and enter it", ["take code", "press alt+tab", "enter code", "click Verify", "done: ok"], windows=[message, edge(SITE + "/code", "code")], front=31, rules=[*sends, rule("press alt+tab", dict(front=11))])
    yield one("the code goes into the page behind it", [], "Take the code from Example Bank and enter it", ["take code", "open Example", "enter code", "done: ok"], windows=[message, edge(SITE + "/code", "code")], front=31, rules=sends)
    yield one("no code stands there", [], "Take the code from Example Bank and enter it", ["take code", "enter code", "done: ok"], windows=[whatsapp(), edge(SITE + "/code", "code")], front=31, extra=dict(chat=pages["quiet"]))
    yield one("a code in the text of a mail", [], "Take the code out of it", ["take code", "done: ok"], windows=[whatsapp()], front=31, extra=dict(chat=pages["long"]))
    yield one("a code in a list of chats", [], "Take the code out of it", ["take code", "done: ok"], windows=[whatsapp()], front=31, extra=dict(chat=pages["list"]))
    yield one("a code, and no field for it", form, "Take the code from Example Bank and enter it", ["take code", "open Example", "enter code", "done: ok"], windows=[message, edge()], front=31, extra=dict(home=page(document(GOOD, text("Hello"), button("Help")))))
    yield one("enter code before there is one", code, "Enter the code", ["enter code", "done: ok"], windows=[edge(SITE + "/code")])
