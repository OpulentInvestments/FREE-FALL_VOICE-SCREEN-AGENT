"""Signing in on the invented Windows: what a page asks for, what goes into which field, which button is pressed, what comes of it, and what is
refused. The sites, the people and the passwords are invented. By meaning these are the tests of `test_vault.py` and `test_secrets.py`.
"""

import contextlib
import tempfile
from pathlib import Path

from plays import BUTTON, COMBO, EDIT, SPIN, TEXT, browser, piece, row, rule, win

SITE, SECRET = "https://example.com", "s3cret-Marker"
GOOD, OTHER = SITE + "/in", "https://example.com.evil.test/in"
WAYS = "limit", "stiff", "numb", "deaf", "away", "strange"


def field(name="", kind=EDIT, **more):
    return dict(dict(title=name, kind=kind, value=""), **more)


def hidden(name="Password", **more):
    return field(name, sealed=True, **more)


def button(name, **more):
    return dict(title=name, kind=BUTTON, **more)


def text(name, **more):
    return dict(title=name, kind=TEXT, **more)


def boxes(n=6, name="", gap=12, wide=44, high=48, half=0, y=500, **more):
    """A field for each digit of a code, side by side. `name` may hold the number of the box. After the third one there may be more space."""
    return [field(name.format(i + 1), rect=[100 + i * (wide + gap) + (half if i > 2 else 0), y, wide, high], **more) for i in range(n)]


def document(url, *inside, **more):
    return url, inside, more


def page(*inside, **more):
    """`document(…)` once: that is the page of a browser. Without one it is a program, or what lies outside of any document."""
    rows, frames, ways, outside = [], [], {}, []

    def add(one, home):
        if isinstance(one, tuple):
            url, below, told = one
            frames.append(dict(url=url, rect=told.get("rect", [200, 200, 400, 300]), inside=home if home != "page" else None, rows=[]))
            return put(below, len(frames) - 1)
        n, one = len(rows), dict(one)
        if said := {name: one.pop(name) for name in WAYS if name in one}:
            ways[str(n)] = said
        rows.append(dict(dict(rect=[40, 100 + 44 * n, 300 if one["kind"] != BUTTON else 160, 34], enabled=True, selected=False), **one))
        if home is None:
            outside.append(n)
        now = home
        while isinstance(now, int):  # what lies in a frame lies in those around it as well, but only the innermost one counts
            frames[now]["rows"].append(n)
            break

    def put(all_, home):
        for one in all_:
            add(one, home)

    first = inside[0] if inside and isinstance(inside[0], tuple) else None
    if first:
        put(first[1], "page")
        put(inside[1:], "page")
        more = dict(dict(url=first[0]), **more)
    else:
        put(inside, None)
    return dict(dict(rows=rows, frames=frames, ways=ways, outside=outside), **more)


def edge(url=GOOD, name="home", **more):
    return browser(11, ("Example", url, name), **more)


def app(name="app.exe", **more):
    return win(5, "App", name, page="home", **more)


# ---- the live app on this stage


def wear(p, logins=(), key="", salt=None):
    from ffdrive import uia, vault

    class Page(vault.Page):
        def ask(self, what, *more):
            return p.stage("form", self.win, what, *more)

        def search(self, *kinds):
            return self.ask("search", list(kinds))

        def above(self, el):
            return self.ask("above", el)

        def prop(self, el, number):
            return self.ask("prop", el, number)

        def id(self, el):
            return self.ask("id", el)

        def focus(self, el):
            self.ask("focus", el)

        def put(self, el, text):
            self.ask("put", el, text)

        def press(self, el):
            self.ask("press", el)

    @contextlib.contextmanager
    def opened(window):
        p.stage("form", window, "open")
        yield Page(window)

    vault.opened = opened
    vault.program, vault.replaceable = lambda pid: p.stage("program", pid), lambda path: p.stage("replaceable", path)
    uia.into_sealed = lambda window: p.stage("into_sealed", window)
    vault.PATH = Path(tempfile.gettempdir()) / "xenode-plays" / "logins.bin"
    if logins:
        vault.save(vault.PATH, [vault.Login(**one) for one in logins], bytes.fromhex(key), bytes.fromhex(salt or "00" * 16))
    return vault


def do_look(p, now, hwnd=11):
    vault = wear(p)
    return vault.look(p.window(p.stage("info", hwnd)))


def do_typed(p, now, hwnd=11):
    vault = wear(p)
    return vault.typed(p.window(p.stage("info", hwnd)))


def hands(vault, now, focus):
    return vault.Hands(now.emit, now.stop, ui_pid=now.own, focus_hwnd=focus)


def do_fill(p, now, order, logins=()):
    """Only the filling in, without a look whether the page in front is the right one: that is looked at once more here."""
    vault = wear(p, logins)
    login, window = vault.load(vault.PATH)[0], p.window(p.stage("info", p.stage("front")))
    with vault.opened(window) as shown:
        return vault.fill(shown, login, order["what"], lambda: p.wu.foreground() == window, order.get("text", ""), now.stop)


def do_sign(p, now, orders, logins=(), focus=0, key="", salt=None, wait=0):
    """`orders`: one after the other, each on what the last one has left."""
    vault = wear(p, logins, key, salt)
    p.sleep(wait) if wait else None
    out = []
    for order in orders:
        out.append(hands(vault, now, focus).run("login", "", **order))
        p.stage("write", ["then"])
    return out


def do_secret(p, now, orders, focus=0, wait=0):
    vault = wear(p)
    p.sleep(wait) if wait else None
    return [hands(vault, now, focus).run("secret", "", **order) for order in orders]


# ---- the pieces

BAR = dict(later=[[0.0, [dict(bar=11)]]])
ASHA = dict(place=SITE, user="asha", password=SECRET, old="older", also=["https://login.example.com"], id="0000000a")
GO = dict(id="0000000a")


def all():
    out = []

    def one(title, inside, act, windows=None, rules=(), pages=None, more=None, **args):
        """`inside`: what the first page shows. `more`: for the piece itself."""
        shown = inside if isinstance(inside, dict) else page(*inside)
        there = piece(windows or [edge()], pages=dict(dict(home=shown), **(pages or {})), rules=list(rules), **(more or {}))
        out.append((title, there, act, args))

    def sign(title, inside, *orders, logins=(ASHA,), **more):
        one(title, inside, "sign", orders=[dict(GO, **order) for order in orders], logins=list(logins), **more)

    def say(title, inside, *orders, **more):
        one(title, inside, "secret", orders=list(orders), **more)

    fill = dict(what="password")
    form = [document(GOOD, field("Email"), hidden(), button("Sign in"))]

    # ---- where it belongs, and what is asked for
    for title, inside, more in (
        ("the right page", form, {}),
        ("not encrypted", [document("http://example.com/login", hidden())], dict(windows=[edge("http://example.com/login")])),
        ("a page of this pc", [document("http://127.0.0.1:8000/login", hidden())], dict(windows=[edge("http://127.0.0.1:8000/login")])),
        ("a box from another website", [document(GOOD, document("https://evil.test/", hidden()))], {}),
        ("a box without an address", [document(GOOD, document("about:srcdoc", hidden()))], {}),
        ("a frame of the same site", [document(GOOD, document(SITE + "/box", field("Email"), hidden(), button("Log in")), button("Sign in"))], {}),
        ("a file", [document("file:///C:/login.html", hidden())], {}),
        ("no website", [], dict(windows=[win(11, "New tab", "msedge.exe", page="home")])),
        ("a page without an address", dict(page(document("", field("Search")))), {}),
        ("another address at the top", form, dict(windows=[edge("https://other.test/login")])),
        ("the address at the top without www", [document("https://www.example.com/", hidden())], dict(windows=[edge("example.com")])),
        ("a big foreign frame is not the page", [document(SITE + "/", document("https://ads.test/", field("Search")))], dict(windows=[edge(SITE)])),
        ("nobody knows which app", [hidden()], dict(windows=[win(11, "Settings", "applicationframehost.exe", page="home")])),
        ("a program", [field("User name"), hidden(), button("Log in")], dict(windows=[win(11, "App", "app.exe", page="home")])),
        ("a program that others can change", [hidden()], dict(windows=[win(11, "App", "app.exe", page="home", loose=True)])),
        ("a browser that others can change", form, dict(windows=[edge(loose=True)])),
        ("only a user name", [document(GOOD, field("Search"), field("E-Mail oder Telefon"), button("Weiter"))], {}),
        ("only a code", [document(GOOD, field("Verification code"), button("Verify"), button("Send it again"))], {}),
        ("a code in boxes", [document(GOOD, field("Search"), *boxes(), button("Verify"))], {}),
        ("a new account", [document(GOOD, button("Help"), field("Email", value="  asha@example.com "), hidden("New password"), hidden("Repeat"), button("Create my account"), button("Sign in with Example ID"), button("S'inscrire"))], {}),
        ("it knows the password already", [document(GOOD, field("Email", value="asha"), hidden(value=SECRET), button("Log-in"))], {}),
        ("a change", [document(GOOD, hidden("Current password"), hidden("New password"), hidden("Repeat it"), button("Change password"))], {}),
        ("nothing at all", [document(GOOD, text("Hello"))], {}),
        ("one field without a name", [document(GOOD, field(), button("Continue"))], {}),
        ("two hidden documents", [document(GOOD, document(SITE + "/a", hidden(), rect=[0, 0, 900, 500]), document(SITE + "/b", hidden("Again"), rect=[0, 0, 10, 10]))], {}),
        ("many buttons", [document(GOOD, hidden(), *[button(name) for name in ("Continue", "Next", "Weiter", "Submit", "Save", "Register", "Join")])], {}),
    ):  # fmt: skip
        one("look: " + title, inside, "look", **more)
        one("typed: " + title, inside, "typed", **more)
    one("look: a page that is still being listed", [document(GOOD, field("Email"))], "look", pages=dict(there=form[0:1] and page(*form)), more=dict(later=[[0.4, [dict(page=[11, "there"])]]]))
    one("look: a page that comes after a while", [document(GOOD)], "look", pages=dict(there=page(*form)), more=dict(later=[[1.0, [dict(page=[11, "there"])]]]))
    one("look: a page that does not come to rest", [document(GOOD, field("Email"))], "look", pages=dict(a=page(document(GOOD, field("Email"), field("Phone"))), b=page(*form)), more=dict(later=[[0.2, [dict(page=[11, "a"])]], [0.7, [dict(page=[11, "home"])]], [1.2, [dict(page=[11, "a"])]], [1.45, [dict(page=[11, "home"])]]]))
    one("look: an app that does not answer", form, "look", windows=[edge(silent=-1)])

    # ---- only the one right field is filled
    code = dict(what="code", text="482913")
    three = hidden("One"), hidden("Two"), hidden("Three")
    for title, inside, order, more in (
        ("the right page", form, fill, {}),
        ("the user name", form, dict(what="user"), {}),
        ("an added origin, also as a frame", [document(GOOD, document("https://login.example.com/x", hidden()))], fill, {}),
        ("an added origin as the page", [document("https://login.example.com/x", hidden())], fill, dict(windows=[edge("https://login.example.com/x")])),
        ("a lookalike", [document(OTHER, hidden())], fill, dict(windows=[edge(OTHER)])),
        ("our frame in another page", [document(OTHER, document(GOOD, hidden()))], fill, dict(windows=[edge(OTHER)])),
        ("another frame in our page", [document(GOOD, document(OTHER, hidden()))], fill, {}),
        ("not encrypted", [document("http://example.com/", hidden())], fill, dict(windows=[edge("http://example.com/")])),
        ("a frame without an address", [document(GOOD, document("about:srcdoc", hidden()))], fill, {}),
        ("no document", dict(page(hidden()), url=GOOD), fill, {}),
        ("no field", [document(GOOD, text("Hello"))], fill, {}),
        ("two fields for one password", [document(GOOD, hidden(), hidden())], fill, {}),
        ("switched off", [document(GOOD, hidden(enabled=False))], fill, {}),
        ("off the screen", [document(GOOD, hidden(away=True))], fill, {}),
        ("without a place", [document(GOOD, hidden(rect=[0, 0, 0, 0]))], fill, {}),
        ("read only", [document(GOOD, hidden(readonly=True))], fill, {}),
        ("shown in clear", [document(GOOD, field("Password"))], fill, {}),
        ("no user name saved", form, dict(what="user"), dict(logins=[dict(ASHA, user="")])),
        ("a new password twice", [document(GOOD, hidden("New password"), hidden("Repeat"))], dict(what="new"), {}),
        ("a new password, the second field elsewhere", [document(GOOD, hidden(), document(OTHER, hidden()))], dict(what="new"), {}),
        ("a new password, one field", [document(GOOD, hidden())], dict(what="new"), {}),
        ("three fields, the old one", [document(GOOD, *three)], dict(what="old"), {}),
        ("three fields, the new ones", [document(GOOD, *three)], dict(what="new"), {}),
        ("the old field by its name", [document(GOOD, hidden("New password"), hidden("Repeat it"), hidden("Current password"))], dict(what="old"), {}),
        ("the new fields beside a named old one", [document(GOOD, hidden("New password"), hidden("Repeat it"), hidden("Aktuelles Passwort"))], dict(what="new"), {}),
        ("one field for the old one", [document(GOOD, hidden())], dict(what="old"), {}),
        ("no old password saved", [document(GOOD, *three)], dict(what="old"), dict(logins=[dict(ASHA, old="")])),
        ("a code", [document(GOOD, field("Search"), field("Verification code"))], code, {}),
        ("no field for a code", [document(GOOD, field("Postal code"), field("Promo code"), field("Card security code"))], code, {}),
        ("a user name before the password", [document(GOOD, field("Newsletter"), field("Email"), hidden(), field("Comment"))], dict(what="user"), {}),
        ("a search is no user name", [document(GOOD, field("Search"), hidden())], dict(what="user"), {}),
        ("a user name in another document", [document(GOOD, field("Email"), document(GOOD, hidden()))], dict(what="user"), {}),
        ("a user name alone", [document(GOOD, field("Search"), field("E-Mail oder Telefon"))], dict(what="user"), {}),
        ("two user names", [document(GOOD, field("Email"), field("Phone"))], dict(what="user"), {}),
        ("a combo box for the user name", [document(GOOD, field("Benutzername", kind=COMBO), hidden())], dict(what="user"), {}),
        ("a field that cuts it off", [document(GOOD, hidden(limit=8))], fill, {}),
        ("a field that takes nothing", [document(GOOD, hidden(numb=True))], fill, {}),
        ("a field whose value cannot be set", [document(GOOD, hidden(stiff=True))], fill, {}),
        ("an empty place that was added", [document("about:blank", hidden())], fill, dict(logins=[dict(ASHA, also=[""])], windows=[edge("about:blank")])),
        ("a login of another place", form, fill, dict(logins=[dict(ASHA, place="https://other.example", also=[])])),
        ("another port", form, fill, dict(logins=[dict(ASHA, place=SITE + ":8443", also=[])])),
        ("a foreign box beside our field", [document(GOOD, hidden(), document(OTHER, field("Email")))], fill, {}),
    ):  # fmt: skip
        sign("fill: " + title, inside, order, **more)
        one("straight: " + title, inside, "fill", **dict(dict(logins=[ASHA]), **more), order=order)
    for title, more in (
        ("without names", boxes()),
        ("numbered", boxes(name="Digit {} of 6")),
        ("called code", boxes(name="Verification code, character {}")),
        ("hidden like a password", boxes(sealed=True)),
        ("in two halves", boxes(half=40)),
        ("close together", boxes(gap=0)),
        ("narrow", boxes(wide=30, high=50)),
        ("number fields", boxes(kind=SPIN)),
        ("three are a date", boxes(3)),
        ("wide ones", boxes(wide=120)),
        ("a card", boxes(4, name="Card number, part {}")),
        ("below each other", [field(rect=[100, 100 + 60 * n, 44, 48]) for n in range(6)]),
        ("too many", boxes(12)),
        ("four of them", boxes(4)),
        ("eight of them", boxes(8)),
        ("one is of another size", [*boxes(3), *[dict(one, rect=[one["rect"][0] + 168, 500, 60, 60]) for one in boxes(3)]]),
        ("three, and then six", [*boxes(3, y=300), *boxes(6, y=500)]),
        ("a wide one in between", [*boxes(2), field("Search", rect=[212, 500, 300, 48]), *[dict(one, rect=[one["rect"][0] + 430, 500, 44, 48]) for one in boxes(4)]]),
    ):  # fmt: skip
        sign("a code in boxes: " + title, [document(GOOD, field("Search"), *more, button("Verify"))], code)
        one("look: a code in boxes, " + title, [document(GOOD, field("Search"), *more, button("Verify"))], "look")
    sign("four digits for four boxes", [document(GOOD, *boxes(4))], dict(code, text="4829"))
    sign("boxes of which one half is in another frame", [document(GOOD, *boxes()[:3], document(GOOD, *boxes()[3:]))], code)
    sign("a number field for a code", [document(GOOD, field("Enter OTP", kind=SPIN))], dict(code, text="4829"))
    sign("boxes, and one of them takes nothing", [document(GOOD, *boxes()[:5], dict(boxes()[5], numb=True))], code)
    alone = page(document(SITE + "/home", text("Welcome")))
    sign("a page that sends the code by itself", [document(GOOD, *boxes())], code, rules=[rule("put #5", dict(page=[11, "there"]))], pages=dict(there=alone))
    sign("a page that sends the code by itself after a moment", [document(GOOD, field("Code"))], code, rules=[rule("put Code", dict(later=[0.5, [dict(page=[11, "there"])]]))], pages=dict(there=alone))
    sign("a page that sends the code by itself, and loads for a while", [document(GOOD, field("Code"))], code, rules=[rule("put Code", dict(visit=SITE + "/home"))], pages=dict(there=alone), more=dict(sites=[dict(url=SITE + "/home", title="Home", page="there", takes=2.5)]))
    sign("the page is gone after the first box", [document(GOOD, *boxes())], code, rules=[rule("put #0", dict(page=[11, "there"]))], pages=dict(there=alone))
    sign("another window comes after the first box", [document(GOOD, *boxes())], code, windows=[edge(), app()], rules=[rule("put #2", dict(front=5))])
    twice = [document(GOOD, hidden("New password"), hidden("Repeat"))]
    sign("another page after the first of two fields", twice, dict(what="new"), rules=[rule("put New password", dict(page=[11, "there"]))], pages=dict(there=page(document(OTHER, hidden("New password"), hidden("Repeat")))))
    sign("the same page has another address after the first of two fields", twice, dict(what="new"), rules=[rule("put New password", dict(address=[11, OTHER]))])

    # ---- programs
    mine = dict(ASHA, place=r"C:\Program Files\App\app.exe", also=[])
    sign("a program gets its own login", [field("User name"), hidden(), button("Log in")], dict(what="user"), fill, dict(what="submit"), windows=[app()], logins=[mine])
    sign("a program gets no other login", [hidden()], fill, windows=[app()], logins=[dict(mine, place=r"C:\Program Files\Other\app.exe")])
    sign("a program in another folder", [hidden()], fill, windows=[app(path=r"C:\Users\Public\app.exe")], logins=[mine])
    sign("a page inside of a program", page(hidden(), outside=[], frames=[dict(url=GOOD, rect=[0, 0, 900, 600], inside=None, rows=[0])]), fill, windows=[app()], logins=[mine])
    sign("a field of another program", [hidden(strange=True)], fill, windows=[app()], logins=[mine])
    sign("a program that others can change", [hidden()], fill, windows=[app(loose=True)], logins=[mine])

    # ---- sending
    home = [document(SITE + "/home", text("Welcome"))]

    def send(title, *inside, text="", then=None, rules=(), pages=None, had="", **more):
        shown = [document(GOOD, *inside)]
        rules = [*([rule("click *", dict(page=[11, "there"]))] if then is not None else []), *rules]
        order = dict(what="submit", **(dict(text=text) if text else {}), **(dict(had=had) if had else {}))
        sign("send: " + title, shown, order, rules=rules, pages=dict(dict(there=page(*then)) if then is not None else {}, **(pages or {})), **more)

    full = hidden(value=SECRET)
    for names in (["Sign in"], ["Sign in with Bank ID", "Log in", "Help"], ["Anmelden"], ["Log-in"], ["Delete account"], ["Sign in", "Continue"], ["Sign in", "Sign in"], ["Se connecter"], ["Weiter", "Hilfe"], [], ["A", "B", "C", "D", "E", "F"], ["Sign in, please", "Log in!"]):
        send("buttons " + ", ".join(names), full, *map(button, names), then=home)
    send("no password in it", field("Email"), hidden(), button("Sign in"), then=home)
    send("the one after the field", button("Sign in"), full, button("Sign in"), then=home)
    send("one before the field", button("Sign in"), full, then=home)
    send("the button that the person names", full, button("Sign in"), button("Continue"), text="Continue", then=home)
    send("a name that is not there", full, button("Sign in"), button("Help"), text="Continue", then=home)
    send("twice the same name", button("Continue"), full, button("Continue"), text="Continue", then=home)
    send("a button of another page", full, document("https://evil.test/", button("Sign in")), then=home)
    send("a button that is off", full, button("Sign in", enabled=False), button("Continue"), then=home)
    send("a login of another place", full, button("Sign in"), then=home, logins=[dict(ASHA, place="https://other.example", also=[])])
    send("no field at all", text("Hello"), then=home)
    send("no field at all, after a code", text("Hello"), had="code")
    send("a code, and no button", field("Code", value="482913"), then=home)
    send("a code, no button, and it goes on by itself", field("Code", value="482913"), more=dict(later=[[0.5, [dict(page=[11, "there"])]]]), pages=dict(there=page(*home)))
    send("a code with a button", field("Code", value="482913"), button("Verify"), button("Send it again"), then=home)
    send("a code in boxes with a button", *boxes(value="4"), button("Bestätigen"), then=home)
    send("a user name", field("Email", value="asha"), button("Next"), then=[document(SITE + "/pw", hidden())])
    many = [button(f"Choice {n}") for n in range(30)]
    send("thirty buttons", full, *many, then=home)
    for title, first, then in (
        ("in", full, home),
        ("in on another part of the site", full, [document("https://app.example.com/home", text("Hello"))]),
        ("in on an added place", full, [document("https://login.example.com/home", text("Hello"))]),
        ("a code", full, [document(SITE + "/code", field("Verification code"))]),
        ("a code in boxes", full, [document(SITE + "/code", *boxes())]),
        ("refused", full, [document(GOOD, hidden())]),
        ("elsewhere", full, [document("https://evil.test/", text("Hello"))]),
        ("still loading", full, [document("about:blank")]),
        ("the second page", field("Email", value="asha"), [document(SITE + "/pw", hidden())]),
        ("the second page on an added place", field("Email", value="asha"), [document("https://login.example.com/pw", hidden())]),
        ("the second page of somebody else", field("Email", value="asha"), [document("https://sso.example.com/pw", hidden())]),
        ("nothing after the name", field("Email", value="asha"), [document(GOOD, field("Email"))]),
        ("after the code", field("Code", value="482913"), home),
        ("after the code a password", field("Code", value="482913"), [document(SITE + "/pw", hidden())]),
        ("a password and a code", full, [document(SITE + "/both", hidden(), field("Code"))]),
    ):  # fmt: skip
        send("comes: " + title, first, button("Continue"), then=then)
    send("it loads for a while", full, button("Sign in"), rules=[rule("click Sign in", dict(visit=SITE + "/home"))], pages=dict(there=page(*home)), more=dict(sites=[dict(url=SITE + "/home", title="Home", page="there", takes=3.0)]))
    send("it takes too long", full, button("Sign in"), rules=[rule("click Sign in", dict(visit=SITE + "/home"))], pages=dict(there=page(*home)), more=dict(sites=[dict(url=SITE + "/home", title="Home", page="there", takes=12.0)]))
    send("another page for a moment", full, button("Sign in"), rules=[rule("click Sign in", dict(page=[11, "away"]), dict(later=[0.7, [dict(page=[11, "there"])]]))], pages=dict(there=page(*home), away=page(document("https://sso.other.test/", text("One moment")))))
    send("they say stop while it waits", full, button("Sign in"), then=[document(GOOD, hidden())], more=dict(later=[[2.0, [dict(voice="stop")]]]))
    send("the window is gone after it", full, button("Sign in"), rules=[rule("click Sign in", dict(gone=11))], windows=[edge(), app()])
    send("the same page once more", full, button("Sign in"), rules=[rule("click Sign in", dict(page=[11, "home"]))])

    # ---- a whole sign-in
    sign("all of it", form, dict(what="user"), fill, dict(what="submit"), code, dict(what="submit"), rules=[rule("click Sign in", dict(page=[11, "code"])), rule("click Verify", dict(page=[11, "in"]))], pages={"code": page(document(SITE + "/code", field("Verification code"), button("Verify"))), "in": page(*home)})
    sign("the code of a login without an authenticator", [document(GOOD, field("Code"))], dict(what="code"))
    sign("the code of an authenticator", [document(GOOD, field("Code"))], dict(what="code"), logins=[dict(ASHA, totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")])
    sign("the code of an authenticator that is about to end", [document(GOOD, field("Code"))], dict(what="code"), logins=[dict(ASHA, totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")], wait=16.3)
    sign("they say stop while it waits for the next code", [document(GOOD, field("Code"))], dict(what="code"), logins=[dict(ASHA, totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")], wait=16.3, more=dict(later=[[17.0, [dict(voice="stop")]]]))
    sign("the secret of an authenticator that is none", [document(GOOD, field("Code"))], dict(what="code"), logins=[dict(ASHA, totp="1!8")])
    sign("a code that was read out goes before the authenticator", [document(GOOD, field("Code"))], code, logins=[dict(ASHA, totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")])

    # ---- the window
    sign("a cursor in the address bar", form, fill, more=BAR)
    sign("a cursor that stays in the address bar", page(*form, holds=True), fill, more=BAR)
    sign("a cursor in the address bar, and a page without an address", dict(page(document(GOOD, hidden())), holds=True), fill, dict(what="submit"), more=BAR)
    sign("they say stop when the cursor leaves the address bar", form, fill, more=dict(later=[[0.0, [dict(bar=11)]], [0.05, [dict(voice="stop")]]]))
    bar = dict(id="", what="code", text="482913", place=SITE)
    sign("no login, but the right place", [document(SITE + "/code", field("Code"))], bar)
    sign("no login, and another place", [document(SITE + "/code", field("Code"))], dict(bar, place="https://other.test"))
    sign("no login, and a button", [document(SITE + "/code", field("Code", value="482913"), button("Verify"))], dict(id="", what="submit", text="Verify", place=SITE), rules=[rule("click Verify", dict(page=[11, "in"]))], pages={"in": page(*home)})
    for title, order in (("everything", dict(what="everything")), ("nobody", dict(what="password", id="ffffffff")), ("no login for a password", dict(what="password", id="", place=SITE)), ("a wrong key", dict(what="password", key="00")), ("a key that is none", dict(what="password", key="xyz")), ("nothing", {})):
        sign("an order for " + title, form, order)
    sign("a passphrase", form, dict(what="password", key="0a" * 32), key="0a" * 32, salt="0b" * 16)
    sign("a passphrase that is missing", form, dict(what="password"), key="0a" * 32, salt="0b" * 16)
    own = win(93, "Freefall", "xenode.exe", pid=990)
    for title, more in (
        ("our own window in front", dict(windows=[own, edge()], more=dict(own=990))),
        ("our own window in front, and the one from before", dict(windows=[own, edge()], more=dict(own=990), focus=11)),
        ("no window", dict(windows=[edge()], more=dict(front=0))),
        ("a program with more rights", dict(windows=[edge(elevated=True)])),
        ("a command line", dict(windows=[win(11, "Terminal", "powershell.exe", page="home")])),
        ("the lock screen", dict(more=dict(later=[[0.0, [dict(shut=True)]]]))),
        ("an app that does not answer", dict(windows=[edge(silent=-1)])),
        ("they have said stop", dict(more=dict(later=[[0.0, [dict(voice="stop")]]]), wait=0.1)),
        ("it cannot be brought to the front", dict(windows=[own, edge(stubborn=True)], more=dict(own=990), focus=11)),
    ):
        sign("window: " + title, form, fill, **more)
        say("window: say, " + title, form, dict(what="password", text=SECRET), **more)
    spoken(say)
    return out


def spoken(say):
    """What the user reads out."""
    form = [document(GOOD, field("Email"), hidden(), button("Sign in"))]
    word = dict(what="password", text="marigold-77")
    digits = dict(what="code", text="482913")
    letters = dict(what="", text="tkm42")
    for title, inside, order, more in (
        ("a password", form, word, {}),
        ("a password, and there is something in it", [document(GOOD, hidden(value="old"))], word, {}),
        ("a password for two new fields", [document(GOOD, hidden("New password"), hidden("Repeat"))], word, {}),
        ("a password for two fields, one is filled", [document(GOOD, hidden("New password", value="x"), hidden("Repeat"))], word, {}),
        ("a password where the cursor is", [document(GOOD, hidden("One"), hidden("Two", focused=True))], word, {}),
        ("a password for three fields", [document(GOOD, hidden("Old"), hidden("New"), hidden("Again"))], word, {}),
        ("a password and no field", [document(GOOD, text("Hello"))], word, {}),
        ("a password for an open field", [document(GOOD, field("Password", focused=True))], word, {}),
        ("a password on a page that is not encrypted", [document("http://example.com/", hidden())], word, dict(windows=[edge("http://example.com/")])),
        ("a password on it all the same", [document("http://example.com/", hidden())], dict(word, sure=True), dict(windows=[edge("http://example.com/")])),
        ("a password for a frame of others", [document(GOOD, document(OTHER, hidden()))], word, {}),
        ("a password under another address", form, word, dict(windows=[edge("https://other.test/")])),
        ("a password for a browser that others can change", form, word, dict(windows=[edge(loose=True)])),
        ("a password in a program that others can change", [hidden()], word, dict(windows=[app(loose=True)])),
        ("a password in a program", [hidden()], word, dict(windows=[app()])),
        ("a password that is cut off", [document(GOOD, hidden(limit=8))], word, {}),
        ("a field whose value cannot be set", [document(GOOD, hidden(stiff=True))], word, {}),
        ("a field that takes nothing at first", [document(GOOD, field("Code", numb=True))], digits, {}),
        ("a field that takes neither", [document(GOOD, hidden(stiff=True, deaf=True))], word, {}),
        ("a code", [document(GOOD, field("Search"), field("Verification code"))], digits, {}),
        ("a code in boxes", [document(GOOD, *boxes())], digits, {}),
        ("a code in boxes that take only keys", [document(GOOD, *boxes(stiff=True))], digits, {}),
        ("too few digits", [document(GOOD, *boxes())], dict(digits, text="4829"), {}),
        ("too many digits", [document(GOOD, *boxes(4))], digits, {}),
        ("a code where there is only a password field", form, digits, {}),
        ("two fields for a code", [document(GOOD, field("Code", value="1"), field("Backup code"))], digits, {}),
        ("a pin", [document(GOOD, hidden("PIN"))], dict(what="pin", text="4711"), {}),
        ("a pin in boxes", [document(GOOD, *boxes(4, sealed=True))], dict(what="pin", text="4711"), {}),
        ("digits that nobody has named, for boxes", [document(GOOD, *boxes())], dict(letters, text="482913"), {}),
        ("digits that nobody has named, where the cursor is", [document(GOOD, field("Verification code"), field("Phone", focused=True))], dict(letters, text="482913"), {}),
        ("digits that nobody has named, with the cursor and boxes", [document(GOOD, *boxes(), field("Phone", focused=True))], dict(letters, text="482913"), {}),
        ("letters where the cursor is", [document(GOOD, field("Name", focused=True), field("City"))], letters, {}),
        ("letters for a field by its name", [document(GOOD, field("Name", focused=True), field("City of birth"))], dict(letters, place="city"), {}),
        ("letters for a name that is not there", [document(GOOD, field("Name"), field("City"))], dict(letters, place="street"), {}),
        ("letters for the only field", [document(GOOD, field("Name"))], letters, {}),
        ("letters for the only password field", form, letters, {}),
        ("letters for nothing", [document(GOOD, field("Name"), field("City"))], letters, {}),
        ("a card number", [document(GOOD, field("Name on card"), field("Card number"), field("Security code"), field("Expiry date"))], dict(what="card", text="4111111111111111"), {}),
        ("a card code", [document(GOOD, field("Card number"), field("Security code"))], dict(what="cvv", text="123"), {}),
        ("when it ends", [document(GOOD, field("Card number"), field("MM / YY"))], dict(what="expiry", text="12/29"), {}),
        ("a phone number", [document(GOOD, field("Email"), field("Handynummer"))], dict(what="phone", text="04221234567"), {}),
        ("a user name", form, dict(what="user", text="asha@example.com"), {}),
        ("a user name, and there is none", [document(GOOD, field("Search"))], dict(what="user", text="asha@example.com"), {}),
        ("a card number on a page that is not encrypted", [document("http://example.com/", field("Card number"))], dict(what="card", text="4111111111111111"), dict(windows=[edge("http://example.com/")])),
        ("a name on a page that is not encrypted", [document("http://example.com/", field("Name"))], letters, dict(windows=[edge("http://example.com/")])),
        ("where the cursor is, whatever that is", [document(GOOD, field("Name", focused=True))], dict(word, blind=True), {}),
        ("into the address bar", form, dict(letters, blind=True), dict(more=BAR)),
        ("a long name of a field", [document(GOOD, field("Please write the answer to your very own secret question into this field here", focused=True))], letters, {}),
        ("signs that are no letters", [document(GOOD, hidden(stiff=True))], dict(what="password", text="kT7#pä€4\U0001f600"), {}),
    ):  # fmt: skip
        say("say: " + title, inside, order, **more)
    # No field is found by its kind, because the page is just building itself anew. The cursor stands in the right one
    bare = page(hidden("Password", focused=True), url=GOOD)
    shut = page(hidden("Password"), url=GOOD)
    say("say: the cursor is in a password field that the page does not list", bare, word)
    say("say: the only password field gets the cursor", shut, word)
    say("say: the only password field does not take it", page(hidden("Password", deaf=True), url=GOOD), word)
    say("say: two of them, and none has the cursor", page(hidden("One"), hidden("Two"), url=GOOD), word)
    say("say: a code where the cursor is, in no list", page(field("Something", focused=True), url=GOOD), digits)
    say("say: a password never goes there", page(field("Something", focused=True), url=GOOD), word)
    say("say: letters do not go there either", page(field("Something", focused=True), url=GOOD), letters)
    say("say: the page was only slow", [document(GOOD)], word, pages=dict(there=page(*form)), more=dict(later=[[0.5, [dict(page=[11, "there"])]]]))
    say("say: the page went on by itself", [document(GOOD, *boxes())], digits, rules=[rule("put #5", dict(page=[11, "there"]))], pages=dict(there=page(document(SITE + "/home", text("Welcome")))))
    say("say: another window comes in between", [document(GOOD, *boxes())], digits, windows=[edge(), app()], rules=[rule("put #2", dict(front=5))])
    say("say: they say stop in between", [document(GOOD, hidden(stiff=True))], word, more=dict(later=[[0.02, [dict(voice="stop")]]]))
    say("say: one after the other", form, dict(what="user", text="asha@example.com"), word)
