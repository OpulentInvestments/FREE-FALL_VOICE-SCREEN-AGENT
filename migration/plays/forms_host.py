"""The steps “login” and “secret” on their way through the task process: what the desk orders, and what it gets to hear about it."""

from plays import win
from plays.forms import ASHA, GOOD, SITE, app, button, document, edge, field, hidden, page, wear
from plays.host import do_host as whole
from plays import piece, rule


def do_host(p, now, step, logins=(), focus=0):
    wear(p, logins)
    return whole(p, now, text="Sign in", step=dict(arg="", **step), focus=focus)


def all():
    form = page(document(GOOD, field("Email"), hidden(), button("Sign in")))
    code = page(document(SITE + "/code", field("Verification code"), button("Verify")))
    home = page(document(SITE + "/home", button("Log out")))

    def one(title, shown, step, windows=None, rules=(), focus=0, **more):
        there = piece(windows or [edge()], pages=dict(home=shown, code=code, inside=home), rules=list(rules), **more)
        return title, there, "host", dict(step=step, logins=[ASHA], focus=focus)

    login = dict(kind="login", id="0000000a", key="", text="", place="", had="")
    said = dict(kind="secret", what="password", place="password", text="marigold-77", sure=False, blind=False)
    yield one("a password of a login", form, dict(login, what="password"))
    yield one("a user name of a login", form, dict(login, what="user"))
    yield one("sending", page(document(GOOD, hidden(value="x"), button("Sign in"))), dict(login, what="submit"), rules=[rule("click Sign in", dict(page=[11, "code"]))])
    yield one("a code without a login", code, dict(login, id="", what="code", text="482913", place=SITE))
    yield one("a login for another page", page(document("https://evil.test/", hidden())), dict(login, what="password"), windows=[edge("https://evil.test/")])
    yield one("an order that nobody knows", form, dict(login, what="everything"))
    yield one("from the window of before", form, dict(login, what="password"), windows=[win(93, "Freefall", "xenode.exe", pid=990), edge()], focus=11, own=990)
    yield one("only our own window", form, dict(login, what="password"), windows=[win(93, "Freefall", "xenode.exe", pid=990)], own=990)
    yield one("they say stop", page(document(GOOD, hidden(value="x"), button("Sign in"))), dict(login, what="submit"), later=[[1.0, [dict(voice="stop")]]])
    yield one("the lock screen", form, dict(login, what="password"), later=[[0.0, [dict(shut=True)]]])
    yield one("a password that was read out", form, said)
    yield one("where the cursor is", page(document(GOOD, field("Name", focused=True))), dict(said, blind=True))
    yield one("a page that is not encrypted", page(document("http://example.com/", hidden())), said, windows=[edge("http://example.com/")])
    yield one("and all the same", page(document("http://example.com/", hidden())), dict(said, sure=True), windows=[edge("http://example.com/")])
    yield one("letters for a field", page(document(GOOD, field("Name"), field("City"))), dict(said, what="", place="city", text="tkm42"))
    yield one("no field for it", page(document(GOOD)), said)
    yield one("in a program", page(hidden()), said, windows=[app()])
