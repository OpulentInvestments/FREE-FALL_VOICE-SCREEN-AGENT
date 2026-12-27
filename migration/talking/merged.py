"""All listeners together while somebody signs in: a task that waits, asks or is paused, numbers, questions, and the hand of the user in between. The class `SignIn` of
test_merged.py by meaning, for what private.py does not have yet."""

from . import OUT, over, talk
from .private import CODE, FILLED, IN, MINE, PRESSED, SECRET, page, say

SIGN_IN = "This page wants you to sign in. Say “log me in”, or do it and say “continue”."
MILK = say("Order the milk on that page.")


def one(title, *steps, **more):
    talk(title, *steps, **{"voice": True, "logins": [MINE], "secrets": [SECRET], "set": dict(voice_replies=True), **more})


def talks():
    del OUT[:]
    one("a paused task does not work on a half-filled page", page(), *MILK, *say("Wait."), *say("Log me in."), *over("stopped", "Stopped."), *IN, ("wait", 1.0), *say("Continue."))
    one("what is said during a sign-in waits", page(), *say("Log me in."), *MILK, ("wait", 1.0), *FILLED, *FILLED, *PRESSED("in"), ("wait", 2.0))
    one("the task goes on where it was", page(), *MILK, *over("asked", SIGN_IN), *say("Log me in."), *IN, *say("Continue."), *over("done", "The milk is ordered."))
    one("the sign-in fails while the task waits", page(), *MILK, *over("asked", SIGN_IN), *say("Log me in."), *FILLED, *FILLED, *PRESSED("still"), *say("Continue."))
    one("stop while the task waits and somebody signs in", page(), *MILK, *over("asked", SIGN_IN), *say("Log me in."), *FILLED, *say("Stop."), *over("stopped", "Stopped."), *say("Continue."))
    for phrases in (["I have a code.", "48 29 13."], ["Log me in."]):
        inside = page() if len(phrases) == 1 else CODE
        one(f"whoever takes the mouse is heard afterwards: {phrases[0]}", inside, *[step for text in phrases for step in say(text)], *over("stopped", "Stopped: you took over the mouse."), *say("Open Paint."), *say("Stop."), secrets=[SECRET, "482913", "48 29 13"])
    one("what did you hear never reads a secret", *say("My password is zebra tango nine."), *say("What did you hear?"), *say("My password is"), *say("zebra crossing"), *say("What did you hear?"), logins=[], secrets=["zebra"])
    one("the same in view mode", *say("My password is zebra tango nine."), *say("What did you hear?"), logins=[], secrets=["zebra"], set=dict(mode="view", voice_replies=True))
    one("another request ends a strong question", ("asks", "Shut down the computer. Shall I?", "deaf"), ("wait", 0.0), *say("Turn up the volume."), *say("Yes."))
    one("skipping is told", *MILK, *say("Skip that."), *over("stopped", "Stopped."))
    for text in ("What do you know about US politics?", "What do you know about my next meeting?", "What do you know about our solar system?"):
        one(f"a question about the world: {text}", *say(text), logins=[])
    for state in ("Save a login.", "Start dictation.", "Go to sleep.", "View mode.", "Log me in."):
        one(f"the emergency stop works after: {state}", page(), *say(state), *say("Emergency stop!"), *say("Open Paint."))
    for phrase in ("sign me in", "lock my logins", "export my logins", "I have a code", "bigger captions", "slower voice", "hands free mode"):
        one(f"an own command cannot take: {phrase}", *say(f"When I say {phrase}, open Notepad."), logins=[])
    return list(OUT)
