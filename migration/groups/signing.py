"""What is said while somebody signs in: requests, numbers, codes, user names, and how places and signs are said. Needs the desk's Python."""

import random

WANTED = dict.fromkeys(("private.request", "private.numbers", "private.code", "private.code_in", "private.many", "private.spoken_place", "private.user_name", "private.spoken_user", "private.spoken_character", "private.card", "private.alike"), 0)
MOST = 1500


def more(notes):
    from common import phrases

    from ffdesk import private as p
    from ffdrive import spelling
    from ffdrive.mind import bare

    dice = random.Random(3)
    said = phrases()
    asks = "log me in|Freefall, please sign me in.|sign me in again|log me in here|log me in for this page|can you log me in|i want to log me in|take the code from this message|read the login code in that email|use the code out of the text message|read in the code|enter my new code|I have a code|i have the code|fill in the sms code|save my windows password|remember my pin|keep the credit card number|store a card|save this login|save a new login|add another password here|remember the password for this website|make a new password|make me a strong safe password here|create another account password with twelve characters|generate a password with forty-eight letters|make a password with twenty four characters|make a password with six letters|make a password with १२ characters|change my password|update the password for this site|also use it here|also use my login here|use this login here too|use it here too|delete the export|delete my exported file|export my logins|export all passwords|export login|lock my logins|lock the password|set a passphrase|change my new passphrase|make passphrase|add an authenticator|add the authenticator key|save my authenticator code|delete my login|delete my login here|forget my password for example dot com|Delete my login for My dash Shop dot co dot uk!|remove the password for this page|delete the login for this one|delete my login for github.com.|remove my login for|log me in to the discussion about cats|click sign in|change my mind|check my sign-in|open the log|save the file".split("|")
    for text in [*asks, *(a.capitalize() + "." for a in asks), *(f"{a} please" for a in asks), *said]:
        p.request(text)
    tens, small = list(p.TENS), p.NUMBERS
    for n in range(100):
        for mid in (" ", "-"):
            p.numbers((small[n] if n < 20 else tens[n // 10 - 2] + (mid + small[n % 10] if n % 10 else "")))
    words = [*small, *tens, "oh", "o", "a", "hundred", "48", "4", "29", "comma", "double", "triple", "Forty-Eight", "TWENTY", "seven,", "nine.", "code", "the", "is", "my", "it's", "and", "x"]
    for _ in range(900):
        text = dice.choice(["", "The code is ", "it's ", "My code: ", "Code ", "its "]) + dice.choice([" ", ", ", "-"]).join(dice.choice(words) for _ in range(dice.randrange(1, 9)))
        p.numbers(text), p.code(text)
    for _ in range(500):
        some = "".join(str(dice.randrange(10)) for _ in range(dice.choice([3, 4, 6, 6, 7, 8, 12])))
        cut = dice.choice([1, 2, 3, 4])
        text = dice.choice(["", "the code is ", "it is "]) + dice.choice([" ", ", ", "-", ". "]).join(some[n : n + cut] for n in range(0, len(some), cut)) + dice.choice(["", ".", "!"])
        p.numbers(text), p.code(text)
        frame = dice.choice(["Your code is {}.", "{} is your verification code", "From: Example Accounts\nYour verification code is {}. It ends in 10 minutes. Order 773-111.", "password reset {}", "From : Ravi  Rao <r@example.com>\r\nThe PIN for you: {}", "Code of conduct attached. {}", "Lunch at 12? {}", "code\n\n{}", "Use {} as your one-time code", " * From: A\nx {} y"])
        p.code_in(frame.format(text))
    for n in range(40):
        for thing in ("character", "digit"):
            p.many(n, thing)
    places = "https://example.com|https://www.example.com|https://login.example.com:8443|https://my-shop.co.uk|http://localhost:8000|http://[::1]:5000|C:\\Program Files\\App\\app.exe|C:\\Tools\\My App.v2.exe|app.exe|https://a--b.example|https://www.www.example.com|https://accounts.example.com|https://example-login.com|https://examp1e.com|https://weather.test|https://example.org|https://exemple.com|https://shop.example.com.au|https://example.co|https://co.uk|https://asha.github.io|https://ravi.github.io".split("|")
    for one in places:
        p.spoken_place(one)
        for other in places:
            p.alike(one, other)
    names = "asha at example dot com|asha@example.com|Asha Rao|asha underscore rao at my dash shop dot co dot uk|a s h a|alpha sierra hotel alpha|ravi dot k plus news at example dot com|Usher@example.com.|asha minus one|asha hyphen rao!|asha dash rao|asha 7 7|a|AT|at dot|omar  at  example dot  org ?|capital a s h a|".split("|")
    for text in [*names, *said[:300]]:
        p.user_name(text)
        for letters in (False, True):
            p.spoken_user(p.user_name(text), letters)
    for char in [chr(n) for n in range(33, 127)] + list("äßÉ€த£½²٣ñ’–"):
        p.spoken_character(char)
    for text in "4111111111111111|378282246310005|5555555555554444|4111111111111112|411111111111|41111111111111111111|4111 1111 1111 1111|0000000000000|".split("|") + ["".join(str(dice.randrange(10)) for _ in range(dice.randrange(12, 21))) for _ in range(300)]:
        p.card(text)
    # ---- patterns that have no function of their own in Python
    groups = "Kilo, papa. Done.|done|Done!|I'm done.|im done|that's it|K 7, finished|delete the last group|Mike. Delete the last group.|remove the last group|start over|okay start again|how many|How many?|last two|say the last two|the last two.|kilo papa|kilo\npapa done\n|undone|done done|start overs|".split("|")
    for text in [*groups, *(f"{dice.choice(groups)} {dice.choice(groups)}" for _ in range(200)), *said[:200]]:
        found = p.COMMAND.fullmatch(text)
        notes.add("group", [text], [found[1], bare(found[2])] if found else [text, ""])
    keys = "none|there is none|theres nothing|i have no user name|no username|skip|skip it|it has nothing|nobody|there is one|show me|show it|read that back|show me what you heard|what did you write|what did you understand|show that to me|read me again|delete the last|delete last|remove the last one|take back the last two|erase the last 3 letters|undo last four digits|undo the last 0 ones|delete the last ten|one letter back|a digit back|two letters back|start over|begin anew|thats wrong|it was not right|clear it|erase everything|say it again from the beginning|wrong|not wrong".split("|")
    for key in [*keys, *(bare(text) for text in said[:400])]:
        notes.add("nobody", [key], bool(p.NOBODY.fullmatch(key)))
        notes.add("shows", [key], bool(p.SHOW.fullmatch(key)))
        cut = p.SHORTER.fullmatch(key)
        notes.add("shorter", [key], {"two": 2, "three": 3, "four": 4}.get(cut[1] or "", int(cut[1]) if (cut[1] or "").isdigit() else 1) if cut else None)
        notes.add("anew", [key], bool(p.ANEW.fullmatch(key)))
    assert spelling.NATO
