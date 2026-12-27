"""The languages, the name of Freefall, numbers, spelling and what is read out."""

from common import lines, made, phrases, spoiled, tested

WANTED = {
    "tongues.code": 60, "tongues.called": 300, "tongues.tidy": 900, "tongues.plain": 2500, "tongues.secret": 1200,
    "called.letters": 1500, "called._key": 900, "called.alike": 900, "called.wish": 900, "called.problem": 500,
    "numerals.numerals": 3000, "numerals.addresses": 1200, "spelling.characters": 2500, "spelling.digits": 500,
    "tamil.tidy": 600, "tamil.plain": 1500, "tamil.secret": 800, "tamil.signs": 300,
}  # fmt: skip


def more(notes):
    from ffdrive import called, numerals, spelling, tamil, tongues

    pool = list(dict.fromkeys([*phrases(), *made(tongues, 14), *made(tamil, 14)]))
    pool += spoiled([t for t in pool if tongues.OTHER.search(t)], 500)
    for text in pool:
        for module in (tamil, tongues):
            module.tidy(text), module.plain(text), module.secret(text)
        tamil.signs(text)
        notes.add("tongues.WANTS", [text], bool(tongues.WANTS.search(text)))
        notes.add("tongues.GOES_ON", [text], bool(tongues.GOES_ON.search(text)))
    for code, names in tongues.LANGUAGES.items():
        for word in (*names, names[0].lower(), names[0].upper(), names[1] + "."):
            tongues.called(word)
        tongues.code(code)
    for word in ("english", "tamil", "", "xx", "Tanglish", "hindi please"):
        tongues.code(word), tongues.called(word)

    names = ["Ada", "Skyle", "Luna", "Leo", "Nova", "Iris", "Mr Fox", "லூனா", "Zoë"]
    heard = "Ada|Eida|Aida|Eta|Skye|Skyle|Skyler|Sky|Luna|Lunar|Loona|लूना|லூனா|ಲೂನಾ|Leo|Lio|Leon|Nova|Nowa|Hanova|Himayath|Iris|Irish|Mr. Fox|Mister Fox|Zoe|the moon|Adda|आडा|ஆடா|Lena|Lima".split("|")
    for name in names:
        for word in heard:
            called.alike(word, name)
    rests = ["", "open my mail", "called me yesterday", "is a nice name", "what is this?", "YouTube open பண்ணு", "stop", "and Tom came"]
    calls = [f"{hey}{word}{sign}{rest}" for hey in ("", "Hey ", "ok ", "hello hey ") for word in heard for sign, rest in ((" ", rests[1]), (", ", rests[2]), (", ", ""), (" ", rests[2]), (" ", rests[4]), (" ", rests[5]))]
    for name in ("", *names):
        called.use(name)
        for text in [*calls[:: 1 if name in ("Ada", "Luna") else 5], *phrases()[::4], f"close {name}", f"please close {name.lower()} now", f"tell {name}s mother"]:
            for function in ("call", "plain", "by_name", "there"):
                notes.add("called." + function, [name, text], getattr(called, function)(text))
        notes.add("called.told", [name], called.told())
        notes.add("called.now", [name], called.now())
    called.use("")
    for new in [*names, *heard, "", "Freefall", "free fall", "X", "Ok", "open", "enough", "Bob 7", "a very long name here", "Annamalaiyar Subramaniam", "Grr", "O'Neil", "two words", "three more words", "Max!", "நிலா"]:
        called.problem(new), called._key(new)
        for way in ("I want to call you {}", "call you {}", "your name is {} now", "change your name to {}", "listen to the name {}", "I will call you {} from now on", "you are called {}"):
            called.wish(way.format(new))
    for text in made(called, 60):
        called.wish(text), called.letters(text)
    for text in pool:
        called.letters(text)
    # numbers
    words = [*numerals.UNITS, *numerals.TEENS, *numerals.TENS, *numerals.SCALES, "hundred", "and", "point", "zero", "oh", "double", "triple", "a hundred"]
    dice = __import__("random").Random(4)
    around = ["it costs {} rupees", "at {}", "at {} in the morning", "call {}", "{}", "from {} to noon", "the {}th", "about {} percent", "{} times two", "no {} left", "wake me at {} pm", "the code is {}", "{} plus {}", "page {}, please"]
    for _ in range(1700):
        run = " ".join(dice.choice(words) for _ in range(dice.randint(1, 5)))
        run = run.replace(" ", "-", dice.randint(0, 1))
        numerals.numerals(dice.choice(around).replace("{}", run))
    for text in [*pool[:: 3], *phrases()]:
        numerals.numerals(text), numerals.addresses(text)
    ends = [*numerals._ENDS, *numerals._ENDS_TOO, "xyz"]
    for _ in range(700):
        name = " ".join(dice.choice(["open", "go to", "the", "example", "todo MVC", "my site", "www", "blue", "Asha", "foo-bar", "mail", "visit"]) for _ in range(dice.randint(1, 3)))
        who = dice.choice(["", "", "", "anna at ", "tom underscore hill at ", "my email is omar dot b at ", "write to noor at "])
        numerals.addresses(f"{who}{name} dot {dice.choice(['', 'co dot ', 'shop dot '])}{dice.choice(ends)}{dice.choice(['', ' please', ' and search', '.', ' is good', '?'])}")
    # spelling
    letters = [*spelling.WORDS, *spelling.DIGITS, *spelling.NAMES, *spelling.SYMBOLS, *"abcxyz0189", "capital", "upper case", "small", "double", "triple", "letter", "A as in apple", "B for Bob", "KXBT", "$", "@", "hello", "x-ray", "fox trot", "ப", "é", "o'clock"]
    for _ in range(2000):
        text = dice.choice([" ", ", ", " "]).join(dice.choice(letters) for _ in range(dice.randint(1, 7)))
        spelling.characters(text)
    for _ in range(300):
        spelling.digits(" ".join(dice.choice([*spelling.DIGITS, *"0123456789", "double", "48"]) for _ in range(dice.randint(2, 7))), dice.choice([4, 6]))
    for text in phrases():
        spelling.characters(text), spelling.digits(text)
