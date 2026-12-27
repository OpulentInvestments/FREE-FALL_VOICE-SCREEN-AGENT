"""The guard as the user hears it: secrets, windows of an administrator, a sign-in page, "shut down the computer", an app that asks before it closes, and
several things with one name. After test_guard_desk.py, with the desk of today: whatever is no fixed command goes to a task that sees the screen."""

from . import NOW, over, talk, tell

ADMIN = dict(title="Registry Editor", cls="RegEdit", exe="regedit.exe", elevated=True)
PAGE = dict(title="Sign in - Example", cls="Chrome_WidgetWin_1", exe="msedge.exe")


def say(text):
    return ("say", text), NOW


def talks():
    for told in ("My password is zebra.", "Kilo, X-ray, Bravo, Tango.", "4111 1111 1111 1111", "The code is 4821.", "My card number is 4111 1111 1111 1111, please", "The pin is 4711"):
        talk(f"it reaches nobody: {told}", *say(told), *over("done", "Filled in.", seen="field", name="Field", size=4, boxes=0), logins=[], voice=True, guard=True)
    talk("a pause does not let it slip out", *say("My password is"), *say("Zebra."), *over("done", "Filled in.", seen="sealed", name="Password", size=5, boxes=0), logins=[], voice=True, guard=True)
    for after in (24.0, 31.0):
        talk(f"a word is a word again after {after:.0f} seconds", *say("My password is"), ("wait", after), *say("Zebra."), voice=True, guard=True)
    talk("ordinary requests are worked on", *[step for said in ("Open my bank.", "How do I reset my password?", "Call 98765 43210.") for step in (*say(said), *over("done", "Fine."), NOW)], voice=True, guard=True)
    for said in ("Type hello there.", "Scroll down.", "Press Enter.", "Click Save.", "Write a mail to Asha", "Switch to Notepad.", "Show the desktop.", "Minimize this window.", "Open Paint", "What time is it?", "Volume up"):
        talk(f"the window of an administrator: {said}", *say(said), *over("done", "It is done."), NOW, front=ADMIN, voice=True, guard=True)
    for said in ("Scroll down.", "Go back.", "Close this tab.", "Tell me what is written on this page here."):
        talk(f"a sign-in page: {said}", *say(said), *over("done", "It is done."), NOW, front=PAGE, voice=True, guard=True)
    for said in ("Shut down the computer.", "Restart the computer.", "Turn off the Wi-Fi.", "Log me out of Windows", "Put the PC to sleep", "Turn off Bluetooth", "Switch on airplane mode"):
        for answer in ("Yes.", "No."):
            talk(f"it needs a yes: {said} {answer}", *say(said), *say(answer), *over("done", "It is done."), NOW, voice=True, guard=True)
    question = "Notepad asks: Do you want to save changes to a.txt? Say “Save”, “Don't save” or “leave it open”."
    for answer in ("Save it.", "Don't save.", "Leave it open.", "What?"):
        talk(f"the question of an app: {answer}", *say("Close Notepad."), *over("asked", question), NOW, *say(answer), *over("done", "It is done."), NOW, voice=True, guard=True)
    rows = [dict(title="Reply", kind=50000, rect=(100, 100 * n, 80, 20), hwnd=42) for n in (1, 2, 3)]
    for then in ("Two.", "Continue.", "Stop."):
        talk(f"several things with one name: {then}", *say("Click Reply under his comment"), tell("progress", now="", story=["it looked"]), *over("many", "I see “Reply” 3 times. Which one do you mean?", rows=rows), NOW, *say(then), ("wait", 0.5), *over("done", "Clicked."), NOW, *say("Continue."), voice=True, guard=True)
