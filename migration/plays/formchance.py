"""Pages for signing in, made at random: fields and buttons with every kind of name, frames of the same site and of others, fields that take only a part or nothing, pages that
change in between, and every order of the desk. They look for differences that nobody has thought of.

    CHANCE=FROM:MANY bash play.sh formchance

Without `CHANCE` only the first sixty.
"""

import os
import random

from plays import COMBO, EDIT, SPIN, browser, piece, rule, win
from plays.forms import ASHA, SITE, boxes, button, do_look, do_secret, do_sign, do_typed, document, field, hidden, page, text  # noqa: F401

FIRST, _, MANY = os.environ.get("CHANCE", "0:60").partition(":")
PLACES = [SITE + "/in"] * 8 + ["https://login.example.com/x", "https://example.com.evil.test/in", "http://example.com/in", "https://www.example.com/", "http://127.0.0.1:8000/", "", "about:srcdoc", "https://evil.test/", SITE + ":8443/"]
FIELDS = "Email|User name|E-Mail oder Telefon|Search|Phone number|Card number|Name|City|Verification code|One-time password|6-digit code|PIN|Promo code|Postcode|Security code|Expiry date||Comment|Benutzername|Login".split("|")
SEALED = "Password|Current password|New password|Repeat|Repeat it|Old password|Passwort|Aktuelles Passwort|PIN||CVV|Mot de passe actuel".split("|")
BUTTONS = "Sign in|Log in|Log-in|Continue|Next|Submit|Verify|Create account|Save|Change password|Help|Sign in with Example ID|Forgot password?|Weiter|Anmelden|Confirm|Search|Accept all|S’inscrire".split("|")
SAID = [("password", "password", "marigold-77"), ("user", "email", "asha@example.com"), ("code", "code", "482913"), ("code", "code", "4829"), ("", "city", "tkm42"), ("", "", "tkm42"), ("pin", "pin", "4711"), ("card", "card number", "4111111111111111"), ("phone", "phone", "5550100"), ("", "name", "A"), ("password", "new password", "kT7#pä€4")]


class Maker:
    def __init__(self, seed):
        self.d = random.Random(seed * 104729 + 7)

    def often(self, share):
        return self.d.random() < share

    def ways(self):
        d, more = self.d, {}
        if self.often(0.1):
            more["limit"] = d.choice([1, 4, 6, 12])
        for name, share in dict(stiff=0.07, numb=0.05, away=0.05, strange=0.05).items():
            if self.often(share):
                more[name] = True
        if self.often(0.06):
            more["enabled"] = False
        if self.often(0.1):
            more["focused"] = True
        return more

    def inside(self, depth=0):
        d, out = self.d, []
        for _ in range(d.randint(0, 3)):
            kind = d.choice([EDIT, EDIT, EDIT, EDIT, COMBO, SPIN])
            out.append(field(d.choice(FIELDS), kind, value=d.choice(["", "", "", "asha", "  asha@example.com ", "Monday"]), **self.ways()))
        for _ in range(d.choice([0, 1, 1, 1, 1, 2, 2, 3, 4])):
            out.append(hidden(d.choice(SEALED), value=d.choice(["", "", "", "", "x", "s3cret-Marker"]), **self.ways()))
        if self.often(0.2):
            out += boxes(d.choice([4, 6, 6, 8]), d.choice(["", "Digit {}", "Code {}"]), gap=d.choice([4, 12, 40]), half=d.choice([0, 0, 24]), y=d.choice([500, 560]), kind=d.choice([EDIT, EDIT, SPIN]))
        for _ in range(d.choice([0, 1, 1, 2, 3, 5])):
            out.append(button(d.choice(BUTTONS), **{name: one for name, one in self.ways().items() if name in ("enabled", "numb", "away")}))
        if self.often(0.3):
            out.append(text(d.choice(["Wrong password", "We have sent you a code", "Hello", "Your code is 482 913"])))
        if self.often(0.75):
            d.shuffle(out)
        if depth < 2 and self.often(0.2):
            rect = d.choice([[200, 200, 400, 300], [0, 84, 1000, 616], [0, 0, 10, 10]])
            out.insert(d.randint(0, len(out)), document(d.choice(PLACES), *self.inside(depth + 1), rect=rect))
        return out

    def piece(self):
        d = self.d
        address = d.choice(PLACES)
        program = self.often(0.12)
        make = lambda: page(*self.inside(2)) if program else page(document(d.choice([address, address, address, d.choice(PLACES)]), *self.inside()))
        pages = dict(home=page(*self.inside(2)) if program else page(document(address, *self.inside())), then=make(), last=make())
        shown = address if self.often(0.8) else d.choice(["example.com", "www.example.com/in", "other.test", "Search or enter address", SITE])
        one = win(11, "App", d.choice(["app.exe", "applicationframehost.exe", "keepass.exe"]), page="home") if program else browser(11, ("Example", shown, "home"))
        if self.often(0.04):
            one["loose"] = True
        windows = [one]
        if self.often(0.1):
            windows.insert(0, win(93, "Freefall", "xenode.exe", pid=990))
        rules = [rule(f"click {name}", *d.choice([[dict(page=[11, "then"])], [dict(later=[d.choice([0.3, 1.2, 4.0]), [dict(page=[11, "last"])]])], [], [dict(front=93)]])) for name in d.sample(BUTTONS, 9)]
        later = [[round(d.uniform(0, 3), 2), [d.choice([dict(page=[11, "then"]), dict(page=[11, "home"]), dict(bar=11), dict(voice="stop"), dict(silent=[11, 0.5]), dict(front=93), dict(shut=True)])]] for _ in range(d.choice([0, 0, 0, 1, 1, 2]))]
        there = piece(windows, front=windows[0]["hwnd"], pages=pages, rules=rules, later=sorted(later, key=lambda one: one[0]), own=990)
        what = d.choice(["look", "typed", "sign", "sign", "sign", "sign", "secret", "secret"])
        focus = 11 if len(windows) > 1 else 0
        if what in ("look", "typed"):
            return there, what, {}
        if what == "sign":
            orders = [self.order() for _ in range(d.choice([1, 1, 2, 3]))]
            mine = dict(ASHA, **d.choice([{}, {}, {}, dict(user=""), dict(old=""), dict(totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"), dict(place="C:\\Program Files\\App\\app.exe")]))
            return there, "sign", dict(orders=orders, logins=[mine], focus=focus)
        orders = []
        for _ in range(d.choice([1, 1, 2])):
            kind, place, said = d.choice(SAID)
            orders.append(dict(what=kind, place=d.choice([place, place, ""]), text=said, sure=self.often(0.3), blind=self.often(0.1)))
        return there, "secret", dict(orders=orders, focus=focus)

    def order(self):
        d = self.d
        what = d.choice(["user", "password", "password", "password", "old", "new", "code", "submit", "submit"])
        more = dict(id="0000000a", what=what)
        if what == "code" and self.often(0.8):
            more["text"] = d.choice(["482913", "4829", "48291376"])
        if what == "submit":
            more.update(had=d.choice(["", "", "code"]), text=d.choice(["", "", "", *BUTTONS]))
        if what in ("code", "submit") and self.often(0.3):
            more.update(id="", place=d.choice(["https://example.com", "https://login.example.com"]))
        return more


def all():
    for seed in range(int(FIRST), int(FIRST) + int(MANY)):
        yield f"by chance {seed}", *Maker(seed).piece()
