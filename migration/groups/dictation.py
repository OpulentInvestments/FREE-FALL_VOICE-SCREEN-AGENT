"""What a phrase means while somebody writes by voice."""

import random
from difflib import get_close_matches

from common import made, phrases, spoiled

WANTED = {"dictation.undecided": 3000, "dictation.said": 1500, "dictation.spelled": 1500, "dictation.wish": 4000}

WORDS = "tea|milk|Meyer|Mr Meyer|good morning|hello|the red car|Asha Rao|“tea”|\"milk\"|it|that|me if I am wrong|the last word|two of them|nine o'clock|a|x|நேரம்|tomorrow, or later|the best of them and tell me which one you would take|all|every|first".split("|")
FRAMES = """replace {a} with {b}|replace all {a} with {b}|replace every {a} by {b}|replace the first {a} with {b}|replace the last {a} by {b}|please replace {a} with {b}|Replace {a} with {b}.
select {a}|Select {a}.|select from {a} to {b}|select from {a} until {b}|Select from {a} till {b}|correct {a}|Correct, {a}.|Correct {a}!|correct, {a}|select, {a}|delete the word {a}|delete the words {a}|Delete the word {a}, please
scratch that|Scratch that.|undo {a}|redo|spell {a}|delete {a}|correct. {a}|select {a}. And {b}|delete the last phrase|take that back|let me spell it|I'll spell it|select everything|select all""".replace("\n", "|").split("|")
SPELLED = "alpha|bravo|mike|echo|romeo|india|capital mike|x-ray|ex ray|seven|7|double four|triple two|dash|underscore|at sign|dot|small a|big B|A as in apple|a|b|z|K|KXBT|something|and|$ sign|four dollars|Fox trot|ம|é".split("|")
TYPED = "“hello there”|\"good morning\"|\"good morning\".|“one” and “two”.|“open settings”.|\"|“|“”|“a|hello|a letter to my landlord|my password|hello and press enter|what I am saying|whatever I say now|in the search box|it|this.|a|a big|a big red|a big red car goes|everything|everything I|here|hello|hello there|the car|the car in front of|as I|while|up|me a poem|out|the code|good morning in the message box".split("|")


def more(notes):
    from ffdesk import dictation
    from ffdrive.mind import bare

    dice = random.Random(11)
    said = [frame.format(a=a, b=dice.choice(WORDS)) for frame in FRAMES for a in WORDS]
    every = [*said, *phrases(), *spoiled(said, 600), *made(dictation)]
    for text in every:
        dictation.wish(text, bare(text))
    for text in [*TYPED, *phrases(), *made(dictation, 6, 7)]:
        dictation.said(text), dictation.undecided(text), dictation.spelled(text)
        words = text.split()
        for n in range(1, min(len(words), 9)):
            dictation.undecided(" ".join(words[:n]))
    for _ in range(900):
        text = dice.choice([" ", ", ", ". ", "-"]).join(dice.sample(SPELLED, dice.randint(1, 6)))
        dictation.spelled(text)
        dictation.said(dice.choice(["", '"', "“", " “"]) + text + dice.choice(["", '"', "”", ".”", "”."]))
    letters = "aeimnrst"
    for _ in range(1500):
        known = ["".join(dice.choices(letters, k=dice.randint(2, 7))) for _ in range(dice.randint(0, 14))]
        word = "".join(dice.choices(letters, k=dice.randint(2, 7)))
        notes.add("dictation.close_ones", [word, known], get_close_matches(word, known, 4, 0.5))
