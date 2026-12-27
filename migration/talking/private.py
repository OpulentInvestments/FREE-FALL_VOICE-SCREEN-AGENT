"""Signing in by voice: logins, new passwords, codes, a passphrase, the file for other programs, and characters that are read out for a field. The
page only says what it wants, and the task process only what came of a step. `secrets`: what may be found nowhere afterwards. `shown`: what stands on
the screen, as in Python, but nowhere else."""

from . import ASK, END, NOW, over, talk, tell

SITE, SECRET = "https://example.com", "s3cret-Marker"
FORM = dict(place=SITE, why="", passwords=1, user=True, code=False, digits=0, filled=False, buttons=["Sign in"])
MINE = dict(place=SITE, user="asha", password=SECRET, id="aaaa0001")
WORDS = "kilo papa romeo delta echo mike"
FILLED, PRESSED = over("done", "Filled in."), lambda seen, **more: over("done", "Sent.", seen=seen, **more)
IN = (*FILLED, *FILLED, *PRESSED("in"))


def say(text):
    return ("say", text), NOW


def page(**more):
    return "page", {**FORM, **more}


CODE = page(passwords=0, user=False, code=True, buttons=["Verify"])
NEW = page(passwords=2, buttons=["Create account"])
CHANGE = page(passwords=3, user=False, buttons=["Save changes"])


def talks():
    both = lambda title, *steps, **more: [talk(f"{title}{' without a voice' if not on else ''}", *steps, voice=on, set=dict(voice_replies=on), **{"logins": [], **more}) for on in (True, False)]  # fmt: skip
    one = lambda title, *steps, **more: talk(title, *steps, **{"voice": True, "logins": [], "set": dict(voice_replies=True), **more})

    # ---- signing in
    both("log me in", page(), *say("Log me in."), *IN, ("wait", 3.0), logins=[MINE], secrets=[SECRET, "asha"])
    one("a page that asks for the name first", page(passwords=0), *say("Sign me in again."), *FILLED, *PRESSED("password"), *FILLED, *PRESSED("in"), logins=[MINE], secrets=[SECRET, "asha"])
    one("a wrong password, and once more", page(), *say("Log me in."), *FILLED, *FILLED, *PRESSED("still"), *say("Try again."), *IN, logins=[MINE], secrets=[SECRET, "asha"])
    one("nothing is done in view mode", page(), *say("Log me in."), *say("Make a new password."), *say("Read in the code."), *say("Change my password."), *say("Lock my logins."), logins=[MINE], set=dict(mode="view", voice_replies=True))
    for answer in ("Yes.", "No.", "Open Paint."):
        one(f"the old password is offered: {answer}", page(), *say("Log me in."), *FILLED, *FILLED, *PRESSED("still"), *say(answer), logins=[dict(MINE, password="newer-one", old=SECRET)], secrets=[SECRET, "newer-one", "asha"])
    one("no login for this page", page(place="https://my-shop.co.uk:8443"), *say("Log me in."), logins=[MINE])
    one("a login of the same service", page(place="https://login.example.com"), *say("Log me in."), *say("Also use it here."), *say("Also use it here."), *say("Log me in."), *IN, logins=[MINE], secrets=[SECRET])
    one("a page that looks like it", page(place="https://example-login.com"), *say("Log me in."), *say("Use my login here too."), logins=[MINE], secrets=[SECRET])
    one("another page altogether", page(place="https://weather.test"), *say("Log me in."), logins=[MINE])
    one("the browser knows it already", page(filled=True), *say("Log me in."), *PRESSED("in"))
    one("no form", page(passwords=0, user=False), *say("Log me in."), logins=[MINE])
    one("a name is wanted, and there is none", page(passwords=0), *say("Log me in."), logins=[dict(MINE, user="")])
    one("a page that may get nothing", page(place="", why="This page isn't encrypted. I won't fill in a password here."), *say("Log me in."), logins=[MINE])
    one("a page that cannot be read", ("page", None), *say("Log me in."), logins=[MINE])
    one("a program", page(place="C:\\Program Files\\App\\My App.exe", user=False, buttons=["OK"]), *say("Log me in."), *FILLED, *PRESSED("in"), logins=[dict(MINE, place="C:\\Program Files\\App\\My App.exe")])
    two = [dict(MINE, name="work", password="wrong-Marker"), dict(MINE, name="home", user="asha2", id="aaaa0002")]
    one("two logins", page(), *say("Log me in."), *say("What?"), *say("The other one."), *say("Home, please."), *IN, logins=two, secrets=[SECRET, "asha2", "wrong-Marker"])
    one("three logins without names", page(), *say("Log me in."), *say("Number two."), *IN, logins=[MINE, dict(MINE, user="b", id="aaaa0002"), dict(MINE, name="work", user="c", id="aaaa0003")])
    several = over("blocked", "I filled it in. Which button should I press?", seen="button", names=["Continue", "Sign in", "Sign in with a key"])
    one("several buttons", page(), *say("Log me in."), *FILLED, *FILLED, *several, *say("Hm, the red one."), *say("The sign in one."), *PRESSED("in"), logins=[MINE], secrets=[SECRET])
    one("one other button", page(), *say("Log me in."), *FILLED, *FILLED, *over("blocked", "I filled it in. Which button should I press?", seen="button", names=["Go!"]), *say("Go"), *PRESSED("in"), logins=[MINE])
    one("a step that does not work", page(), *say("Log me in."), *over("blocked", "This is not the page the login was saved for."), logins=[MINE])
    one("a step without a word", page(), *say("Log me in."), *FILLED, *over("failed", ""), logins=[MINE])
    one("a step that dies", page(), *say("Log me in."), END, NOW, logins=[MINE])
    one("the page went elsewhere", page(), *say("Log me in."), *FILLED, *FILLED, *PRESSED("elsewhere", at="https://example-login.com"), logins=[MINE])
    one("only whole phrases", *say("Log me in to the discussion about cats"), logins=[MINE])

    # ---- while a task goes on
    one("the task waits meanwhile", page(), *say("Order the milk on that page."), tell("progress", now="I look", story=["one"], facts=[]), *say("Log me in."), *over("stopped", "Stopped."), *IN, *say("Continue."), logins=[MINE], secrets=[SECRET])
    one("a task that wants somebody to sign in", page(), *say("Order the milk on that page."), *over("asked", "This page wants you to sign in. Say “log me in”, or do it and say “continue”."), *say("Log me in."), *IN, *say("Continue."), logins=[MINE], secrets=[SECRET])
    one("a question from before is asked again", page(), *say("Order the milk on that page."), *over("asked", "Which milk do you want?"), *say("Log me in."), *IN, logins=[MINE])
    one("no question of the task while a secret is said", page(), *say("Order the milk on that page."), *over("asked", "Which milk do you want?"), *say("Save a login."), ("wait", 40.0), logins=[MINE])

    # ---- codes
    both("a code is read out in pairs", page(), *say("Log me in."), *FILLED, *FILLED, *PRESSED("code", digits=0), *say("48, 29, 1."), *say("What?"), *say("Forty-eight, twenty-nine, thirteen."), *FILLED, *PRESSED("in"), logins=[MINE], secrets=["482913", "48, 29", "48 29", "forty-eight", "48291", SECRET])
    one("a code for boxes", page(passwords=0, user=False, code=True, digits=4), *say("Read in the code."), *say("48, 29, 13."), *say("48, 29."), *over("done", "Filled in.", seen="in"), secrets=["482913", "4829", "48, 29"])
    one("a code of another length", CODE, *say("I have a code."), *say("48, 29, 13, 57."), *say("48, 29, 13, 57."), *FILLED, *PRESSED("still"), secrets=["48291357", "48, 29"])
    one("a code that nobody understands", CODE, *say("I have a code."), *say("blue table"), *say("one two three four five six"), *over("blocked", "There are 4 boxes for the code, and it has 6 digits. I didn't fill in anything.", seen="size"), secrets=["123456"])
    one("a code that finds no field", CODE, *say("I have a code."), *say("one two three four five six"), *over("blocked", "I don't see the field for it here. I didn't fill in anything.", seen="none"), secrets=["123456"])
    one("no field for a code", page(), *say("Read in the code."), logins=[MINE])
    one("an authenticator answers itself", page(), *say("Log me in."), *FILLED, *FILLED, *PRESSED("code", digits=6), *FILLED, *PRESSED("in"), logins=[dict(MINE, totp="GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ")], secrets=["GEZDGNBV", SECRET])
    mail = "From: Example Accounts\nYour verification code is 482 913. It ends in 10 minutes. Order 7731."
    both("the code of a message", CODE, ("message", mail), *say("Take the code from this message."), *say("Yes."), *say("Read in the code."), *FILLED, *PRESSED("in"), secrets=["482913", "482 913"])
    one("the code of a message is kept for a while", CODE, ("message", "482913 is your code"), *say("Take the code from this message."), *say("Yes."), ("wait", 610.0), *say("Read in the code."), secrets=["482913"])
    one("no code in the message", ("message", "Lunch at 12? Code of conduct attached. 123456"), *say("Take the code from this mail."), ("message", None), *say("Take the code from this mail."))

    # ---- saving a login that the person has
    spelled = "K7#pQ2-b"
    both(
        "save a login", page(), *say("Save a login."), *say("asha at example dot com."), *say("Yes."), *say("Capital Kilo, seven, hash, papa."), *say("Capital Quebec, two, dash, bravo."), *say("Done."), *say("Yes."), *IN,
        secrets=[spelled, "K7#p", "Q2-b", "quebec", "bravo", "asha@example"],
    )  # fmt: skip
    one("the user name is corrected", page(), *say("Save a login."), *say("Usher at example dot com."), *say("No, asha at example dot com."), *say("Yes."), *say("Kilo, kilo."), *say("Done."), *say("No."), secrets=["usher@", "kilo, kilo"])
    one("an address as it is written", page(), *say("Save a login."), *say("Usher@example.com."), *say("No, asha@example.com."), *say("No."), *say("alpha sierra hotel"), *say("Okay."), secrets=["usher@"])
    one("help and wait are no user names", page(), *say("Save a login."), *say("Help."), *say("Wait."), *say("One moment."), *say("What did you say?"))
    one("it is not read out when asked", page(), *say("Save a login."), *say("Don't read it out."), *say("asha at example dot com."), secrets=["asha"])
    one(
        "corrections while spelling", page(passwords=0, user=False), *say("Save a login."), *say("There is none."), *say("Done."), *say("Kilo, papa."), *say("Kilo, November 3rd, table."), *say("How many?"), *say("Romeo, two."), *say("Delete the last group."), *say("Start over."), *say("Last two."),
        *say("Capital alpha, five."), *say("Mike. Delete the last group."), *say("Done."), secrets=["papa", "capital alpha", "november"],
    )  # fmt: skip
    one("a group and done in one breath", page(), *say("Save a login."), *say("There is none."), *say("Kilo, papa. Done."), *say("Stop."))
    both("the last two only when nobody listens", page(), *say("Save a login."), *say("Skip it."), *say("Kilo, papa, capital romeo, two."), *say("Last two."), *say("Yes."), *say("Say the last two."), *say("Maybe."), *say("No."), *say("Say that again"), ("wait", 12.0), ("wait", 55.0))
    one("cancel keeps nothing", page(), *say("Save a login."), *say("Nothing."), *say("Kilo, papa, romeo, two."), *say("Cancel."), *say("Open Paint."), secrets=["kilo, papa", "kpr2"])
    one("silence keeps nothing", page(), *say("Save a login."), *say("Nothing."), *say("Kilo, papa, romeo, two."), ("wait", 11.0), ("talks", True), ("wait", 30.0), ("talks", False), ("wait", 9.0), ("wait", 61.0), secrets=["kilo, papa", "kpr2"])
    one("the lock screen ends it", page(), *say("Save a login."), *say("Nothing."), *say("Kilo, papa, romeo, two."), ("locks", True), ("wait", 1.5), ("locks", False), ("wait", 1.0), secrets=["kilo, papa", "kpr2"])
    one("going to sleep works in the middle", page(), *say("Save a login."), *say("Nothing."), *say("Stop listening."))
    one("the emergency stop works in the middle", page(), *say("Save a login."), *say("Emergency stop!"))
    one("what is never kept", page(), *say("Save my Windows password."), *say("Remember my pin"), *say("Save a login."), *say("There is none."), *say("4 1 1 1 1 1 1 1"), *say("1 1 1 1 1 1 1 1"), *say("Done."), secrets=["4111", "4 1 1 1"])
    one("typed answers go the same way", page(), *say("Save a login."), ("type", "There is none."), NOW, ("type", "Kilo, papa, romeo, two."), NOW, *say("Done."), secrets=["kilo, papa", "kpr2"])
    one(
        "a second login gets a name, and the same user a new password", page(passwords=0, user=False), *say("Save a login."), *say("ravi at example dot com."), *say("Yes."), *say("Kilo, papa."), *say("Done."), *say("My very own private home login"), *say("Home."), *say("Home."), *say("Work."),
        *say("Save a login."), *say("Asha at example dot com."), *say("Yes."), *say("Romeo, romeo."), *say("Done."), logins=[dict(MINE, user="asha@example.com", password="first-Marker")], secrets=["first-Marker", "ravi@", "romeo"],
    )  # fmt: skip
    one("a file that cannot be written", page(), *say("Save a login."), *say("There is none."), *say("Kilo, papa."), ("file", "something else entirely"), *say("Log me in."), *say("Save a login."), *say("Lock my logins."))
    one("an authenticator key", page(), *say("Add an authenticator key."), *say("Golf echo zulu delta"), *say("Golf november bravo victor"), *say("Golf yankee three tango"), *say("Quebec oscar juliet quebec"), *say("Done."), *say("Add an authenticator key."), *say("One, one, one, one."), *say("Done."), logins=[MINE], secrets=["gezd", "golf", "juliet"])
    one("an authenticator key for a page without a login", page(), *say("Add an authenticator key."))

    # ---- a new password that nobody says
    both("make a new password", NEW, ("typed", "asha@example.com"), *say("Make a new password."), *say("Yes."), *FILLED, *say("Yes."), *PRESSED("in"), secrets=["asha@"])
    one("nothing happens without a yes", NEW, ("typed", "asha"), *say("Make a new password."), *say("No."), secrets=["asha"])
    one("a page that takes only short ones", NEW, ("typed", "asha"), *say("Make a new password."), *say("Yes."), *over("failed", "The page did not take all of it.", seen="length"), *say("Yes."), *over("failed", "The page did not take all of it.", seen="length"), *say("Make a password with twelve characters."), *say("Yes."), *FILLED, *say("No."))
    one("signs are wanted after all", NEW, ("typed", "asha"), *say("Make a new password."), *say("Yes."), *over("failed", "The page did not take all of it.", seen="length"), *say("No."))
    one("how long it may be", NEW, *say("Make a password with five characters."), *say("Make a password with a hundred letters."), *say("Make a password with sixty-five letters."), *say("Make a safe password here with sixty-four characters."))
    one("the name is asked for", page(buttons=["Next", "Sign up"]), ("typed", ""), *say("Make a new password."), *say("Yes."), *say("What?"), *say("asha at example dot com"), *say("Yes."), *over("blocked", "I can't tell which field is the right one. I didn't fill in anything."), secrets=["asha@"])
    one("the name cannot be read", page(buttons=["Next", "Sign up"]), *say("Make a new password."), *say("Yes."), *say("There is none."), *FILLED)
    one("no field for a password", page(passwords=0), *say("Make a new password."), *say("Change my password here."), logins=[MINE])
    one("the new account wants a code", NEW, ("typed", "asha"), *say("Make a new password."), *say("Yes."), *FILLED, *say("Yes."), *PRESSED("code", digits=6), *say("one two three four five six"), *FILLED, *PRESSED("in"), secrets=["123456"])
    one("the form is still there", NEW, ("typed", "asha"), *say("Make a new password."), *say("Yes."), *FILLED, *say("Yes."), *PRESSED("still"))
    for answer in ("Yes.", "No.", "Stop.", "Hm, wait", "What a day"):
        one(f"change a password: {answer}", CHANGE, *say("Change my password here."), *say("Yes."), *FILLED, *FILLED, *say("Yes."), *PRESSED("in"), *say(answer), logins=[MINE], secrets=[SECRET])
    one("a change that was never sent is taken back", page(), *say("Change my password."), *say("Yes."), *over("blocked", "I can't tell which field is the right one. I didn't fill in anything."), logins=[MINE], secrets=[SECRET])
    one("the old one could not be filled in", CHANGE, *say("Change my password."), *say("Yes."), *FILLED, *over("blocked", ""), logins=[MINE], secrets=[SECRET])
    one("a page with several buttons", page(passwords=3, buttons=["Save", "Cancel it"]), *say("Change my password."), *say("Yes."), *FILLED, *FILLED, *say("Yes, it did."), *say("Yes."), logins=[MINE], secrets=[SECRET])
    one("a change that wants a code", CHANGE, *say("Change my password."), *say("Yes."), *FILLED, *FILLED, *say("Yes."), *PRESSED("code", digits=6), *say("one two three four five six"), *FILLED, *PRESSED("in"), *say("Yes."), logins=[MINE], secrets=[SECRET, "123456"])

    # ---- care
    others = [MINE, dict(place="https://my-shop.co.uk", password="other-Marker", id="aaaa0002")]
    one("deleting names the act", *say("Delete my login for example dot com."), *say("Okay."), *say("Yes, delete it."), *say("Delete my login for something dash new dot org."), logins=others, secrets=[SECRET, "other-Marker"])
    one("delete the one of this page", page(), *say("Forget my password."), *say("No."), *say("Delete my login here."), *say("Delete it."), *say("Delete my login."), logins=others)
    one("one of two is deleted", page(), *say("Delete my login."), *say("Work"), *say("Yes, delete it."), logins=two)
    one("a login is deleted by its name", *say("Delete my login for my dash shop."), *say("Delete it."), *say("Delete my login for example."), *say("Delete it."), logins=others)
    both("exporting names the act", *say("Export my logins."), *say("Yes."), *say("Yes, export them."), *say("Delete the export."), *say("Delete my export."), logins=[MINE], secrets=[SECRET, "asha"])
    one("a file of the person is not overwritten", ("document", "logins.csv", "my own list"), *say("Export all my passwords."), *say("Export them."), *say("Delete the export."), logins=[MINE, dict(MINE, id="aaaa0002", totp="ABCD")], documents="OneDrive - Asha/Documents", secrets=[SECRET])
    one("nothing to export", *say("Export my logins."))
    both("set a passphrase", page(), ("phrase", WORDS), *say("Set a passphrase."), *say("Kilo papa."), *say("Kilo, papa, romeo, delta, echo, mike."), *say("Kilo, papa, romeo, delta, echo, golf."), *say("Kilo, papa, romeo, delta, echo, mike."), *say("Kilo papa romeo delta echo mike."), *say("Log me in."), *IN, *say("Lock my logins."), logins=[MINE], secrets=["kilo", "golf", SECRET])
    one("the passphrase is asked for", page(), *say("Log me in."), *say("Kilo papa romeo delta echo golf."), *say("What?"), *say("Kilo papa romeo, delta echo Mike."), *IN, *say("Export my logins."), *say("Cancel."), logins=[MINE], passphrase=WORDS, secrets=["kilo", SECRET])
    one("three wrong ones are enough", page(), *say("Log me in."), *say("Kilo."), *say("Kilo."), *say("Kilo."), *say("Lock my logins."), logins=[MINE], passphrase=WORDS)
    one("the lock screen forgets the passphrase", page(), *say("Log me in."), *say("Kilo papa romeo delta echo mike"), *IN, ("locks", True), ("wait", 1.5), ("locks", False), *say("Log me in."), logins=[MINE], passphrase=WORDS)
    one("a code without the passphrase", CODE, *say("Read in the code."), *say("one two three four five six"), *FILLED, *PRESSED("in"), logins=[MINE], passphrase=WORDS, secrets=["123456"])
    one("no passphrase yet", *say("Lock my logins."), logins=[MINE])

    # ---- characters that are read out without any conversation
    sealed = lambda name="Password": over("done", "Filled in.", seen="sealed", name=name, size=8, boxes=0)
    plain = lambda name="Code": over("done", "Filled in.", seen="field", name=name, size=6, boxes=0)
    none = over("blocked", "I see no field for that here.", seen="none")
    both("my password is", *say("My password is tiger 77."), *sealed(), *say("What did you hear?"), *say("Say that again"), secrets=["tiger"])
    one("my password is, and a breath", *say("My password is"), *say("open sesame 77"), *sealed(), *say("Show me what you wrote."), secrets=["sesame"], shown=["opensesame77", "o p e n s e s a m e 7 7"])
    one("a breath that is too long", *say("My password is"), ("wait", 26.0), *say("open my mail"))
    one("a breath, and no", *say("My password is"), *say("Never mind."), *say("The code is"), *say("open the door"))
    both("a code", *say("The code is 48 29 13."), *plain(), *say("Read it to me."), *say("Delete the last two."), *plain(), *say("One digit back."), *plain(), *say("That's wrong."), *say("Four seven one one nine two."), *plain(), secrets=["48 29 13", "482913"], shown=["482913", "4 8 2 9 1 3"])
    one("letters one by one, and more of them", *say("K, X, B, T"), *plain("Name"), *say("four four two"), *plain("Name"), ("wait", 61.0), *say("a, b"))
    one("a user name and a password", *say("My user name is omar and my password is tiger 77, log me in"), *plain("Email"), *sealed(), logins=[MINE], secrets=["tiger"])
    one("log me in goes on afterwards", *say("My password is tiger 77, log me in"), *sealed(), secrets=["tiger"])
    one("the code, and press enter", *say("Enter the code 482913 and press enter"), *plain(), secrets=["482913"], shown=["4 8 2 9 1 3"])
    for answer in ("Yes.", "No."):
        one(f"where the cursor is: {answer}", *say("My password is tiger 77"), *none, *say(answer), secrets=["tiger"])
        careful = over("blocked", "This page isn't encrypted, so others in the network could read it", seen="careful")
        one(f"a page that is not safe: {answer}", *say("My password is tiger 77"), *careful, *say(answer), secrets=["tiger"])
        one(f"the ai needs it: {answer}", *say("Search for my password is tiger 77 on the page and tell me what it says"), *say(answer))
    one("some boxes are still empty", *say("The code is 48 29"), *over("blocked", "There are 6 boxes, and that were 4 characters.", seen="more", want=6, have=4), *say("one three"), *over("blocked", "There are 6 boxes, and that were 7 characters.", seen="many", want=6, have=7), *say("48 29 13"), *plain(), secrets=["482913", "48 29"], shown=["4 8 2 9 1 3"])
    one("the page moved away", *say("My pin is 4711"), *over("blocked", "The page changed, so I stopped.", seen="moved"), *say("My pin is 4711"), *over("failed", ""), secrets=["4711"])
    one("while a task is at work", *say("Order the milk on that page."), *say("My password is tiger 77"), tell("secret", status="done", seen="sealed", name="Password"), *say("And my pin is 4711"), tell("secret", status="blocked", seen="none", summary="I see no field for that here."), *say("Yes"), secrets=["tiger", "4711"])
    ask = over("asked", "Please say your password.")
    both("the task asks for a password", *say("Log in to the shop"), *ask, *say("Tiger 77"), *sealed(), ("wait", 2.0), secrets=["tiger"])
    one("the task asks, and it is said another way", *say("Log in to the shop"), *ask, *say("T, at the rate, I, G, E, R, 7, 7, B, C"), *sealed(), secrets=["t@iger", "at the rate, I"])
    one("the task asks, and nobody can type that", *say("Log in to the shop"), *ask, *say("டி அட் தி ரேட் ஐ"), *say("Tiger 77"), *none, *say("No."), *say("tiger 78"), *sealed(), secrets=["tiger", "ரேட்"])
    one("the task asks, and something else is wanted", *say("Log in to the shop"), *ask, *say("Sign in with Google"))
    one("the task asks for a code in digits", *say("Log in to the shop"), *over("asked", "Please read out the code."), *say("four eight blue nine"), *say("four eight two nine one three"), *plain(), secrets=["482913", "blue nine"], shown=["4 8 2 9 1 3"])
    one("the task asks for both", *say("Log in to the shop"), *over("asked", "Please say your Example email address and password."), *say("omar at example dot com, Tiger 77"), *plain("Email"), *sealed(), secrets=["tiger", "omar at"], shown=["o m a r @ e x a m p l e . c o m"])
    one("the task asks for something else", *say("Find it"), *over("asked", "Which name shall I look for?"), *say("K, X, B, T"))
    one("nothing of it in view mode", *say("My password is tiger 77."), *say("What did you hear?"), set=dict(mode="view", voice_replies=True), secrets=["tiger"])
    assert ASK
