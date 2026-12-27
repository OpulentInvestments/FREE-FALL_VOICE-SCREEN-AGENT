"""What is remembered, refused, found again and forgotten. Each case begins with what lies in the files, and ends with it."""

import json
import random

WANTED = {"memory.secret": 1500, "memory.meaning": 900, "memory.content": 900, "habits.private": 300}


def more(notes):
    from common import phrases

    from ffdrive import habits, memory

    dice = random.Random(12)
    facts = ["Their name is Asha", "Links open in a new tab", "My doctor's office is on 5th Street", "Works at the bank of the river", "Likes tea without sugar", "The dentist's name is Doctor Rao", "Has two cats", "Sends invoices on Fridays", "Reads the news in Tamil", "Their brother is called Omar", "Uses Example Films for films", "Meets the team every Monday at ten"]
    learned = ["Watches films on Example Films", "Prefers window seats", "They prefer replies in Tanglish", "Orders from Example Shop", "Their desk is at the window"]
    commands = {"good night": "Mute and lock", "start work": "Open my mail and my calendar", "movie time": "Open Example Films"}
    own = ["Coimbatore", "Asha", "Xenode", "Rao Clinic"]
    asked = ["Asha", "doctor", "my doctor's office", "the word Asha", "the command good night", "when I say good night", "the phrase movie time", "everything", "films", "cats", "nothing like this", "the name Rao Clinic", "tea", "Their name is Asha", "the word coimbatore", "Omar", "office", ""]
    values = [
        *facts, *learned, "The user prefers messages in English", "i want my replies in Tamil", "They like chats in Hindi letters, not English", "I want tea", "They want English books",
        "my password is tiger77", "the pin is 4 8 2 9", "the door code is one two three four", "x" * 201, "...", "", "  spaces   everywhere . ", "Their card number is 4111 1111 1111 1111", "Call me at eight", "their name is asha", "HAS TWO CATS!",
    ]
    texts = [*phrases(), *values, *asked, "the combination is seven seven one", "one two three four five six", "login 12 34 56"]
    for text in dict.fromkeys(texts):
        memory.secret(text), memory.meaning(text), memory.content(text)
    for code in ("type('hello there')", 'type("my password is tiger77")', "password = 'x'", "pin: 4", "press('enter')", "type(f'4111 1111 1111 1111')", "type('abc')", "type('sk-abcdefghijklmnop1234')", "spin = 3", "type(name)", "for n in range(5):\n    type('482917')"):
        habits.private(code)

    def begin(data, words):
        memory._write(memory.FILE, json.dumps(data))
        memory._write(memory.WORDS, "\n".join(words))

    def now():
        return [memory.load(), memory.words()]

    def case(name, call, *args):
        data = dict(facts=dice.sample(facts, dice.randint(0, len(facts))), commands=dict(dice.sample(list(commands.items()), dice.randint(0, 3))), learned=dice.sample(learned, dice.randint(0, len(learned))))
        words = dice.sample(own, dice.randint(0, 4))
        begin(data, words)
        result = call(*args)
        notes.add(name, [data, words, *args], [result, now()])

    for _ in range(3):
        for value in values:
            case("memory.add", memory.add, "fact", value)
            case("memory.add", memory.add, "learned", value)
            case("memory.add", memory.add, "word", value)
    for phrase, request in (("good night", "Mute and lock"), ("stop", "x"), ("yes", "open mail"), ("scroll down", "x"), ("a", "open mail"), ("tidy up", "good night"), ("tidy up", "tidy up"), ("tidy up", "yes"), ("tidy up", "stop"), ("tidy up", "no"), ("one two three four five six seven", "x"), ("Tidy up!", "Close all windows."), ("my code", "type 4 8 2 9 1 7"), ("start work", "Open Example Films")):
        for _ in range(4):
            case("memory.add", memory.add, "command", phrase, request)
    for one in asked:
        for _ in range(12):
            case("memory.matches", memory.matches, one)
            case("memory.drop", memory.drop, one)
            case("memory.lines", memory.lines, one)
            case("memory.known", memory.known, one, dice.choice([2, 4, 60]), dice.choice([60, 200, 4000]))
    for _ in range(25):
        case("memory.tidy", memory.tidy)
