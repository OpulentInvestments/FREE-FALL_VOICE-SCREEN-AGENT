"""What is written for the words that were heard, and where words stand in a text."""

import random

from common import lines, phrases, tested

WANTED = {
    "dictate.written": 9000, "dictate.quoted": 900, "dictate.begins": 1500, "dictate.gap": 2500,
    "dictate.steady": 3000, "dictate.key": 1500, "dictate.find": 5000, "dictate._ends": 1500, "dictate._plain": 300, "dictate._equal": 900,
    "dictate.stamp": 200,
}  # fmt: skip

SAID = """
Dear Asha comma new line I will come tomorrow full stop|Hello, comma, how are you, question mark.|I am here period see you soon|Milk, new line, eggs, new line, bread.|Kind regards, new line, Asha
new paragraph next point|It is well hyphen known|My mail is asha at sign example dot com|open quote hello close quote|He said open quotes come here close quotes and left|open bracket see below close bracket|five percent sign more
two things colon milk and eggs|this is it semicolon that is all|Great exclamation mark|wait dash I know|hashtag summer is nice|the word comma is short|we have a new line of shoes|it was a long period of time|the question mark is missing
literal comma|literal full stop and period|capital meyer|cap asha and capital ravi|the capital of Japan is Tokyo|a capital letter|my capital gains|all caps urgent|this is all caps very important|numeral seven|numerals nine|nine eight seven six five
three point one four|twelve point five metres|two point zero zero one|one of them is here|one two|one-two-three|four seven nine zero two eleven|room two zero one|seven eight nine ten|I. am. here.|U.S.A.|What? No! Yes.|Well...|Berlin.|Friday.|I'm late.|I'll come.|i will|I|I am
USB sticks.|iPhone cases|McDonald is closed|O'Neil called|Asha Rao yesterday.|Tom I think so|Meier.|asha@example.com|www.example.com is down|example.com|3 cats|"quoted" words|(in brackets)|“curly” quotes|- a point|… and so on|forward slash home slash notes|C colon backslash temp
underscore name underscore|plus sign one|equals sign two|ampersand sons|new line|New line.|newline newline|Full stop.|comma|full stop full stop|question mark exclamation mark|percent sign|unquote|dot|dot com|at sign home|hyphen|  spaces   between  words
Über uns steht der Himmel.|Straße frei|ich komme morgen Punkt|École fermée|Çok güzel|ŞİMDİ geliyor|ß ist ein Buchstabe|ﬁne words|Ǆ letters|Σίσυφος και|ΟΔΟΣ
நான் நாளைக்கு வரேன் முற்றுப்புள்ளி|வணக்கம் கமா எப்படி இருக்கீங்க கேள்விக்குறி|அடுத்த வரி|நாளைக்கு 5 மணிக்கு|मैं कल आऊंगा।|नमस्ते|क्या हाल है?|నేను రేపు వస్తాను|আমি আসছি।|میں کل آؤں گا۔|Naan varen comma nee vaa
"""
BEFORE = """
|Dear Asha,|Dear Asha,\n|Hello|Hello |Hello.|Hello. |Hello, |I met|I met Mr|I met Mr. |It is named |Is it?|Is it? |The end…|He said "|He said "yes"|He said “|He said “yes”|(|x (|and/|a_|a-|well-|well -|- |-|#|@|x:|x: |list:\n- |one\ntwo|one\n\n|\t|end.)|end.") |a" b"|line "one\nline "|5|€|நான்|நான் |नमस्ते।|हाँ |1.|v2.|C:\\|“|"|'|’|end!\t|ok?\n |[|{|x]|y}|z)
"""


def more(notes):
    from ffdrive import dictate

    import test_dictation

    for how, table in ((False, test_dictation.WRITTEN), (True, test_dictation.TYPED)):
        for before, heard, want in table:
            assert dictate.written(heard, before, names=("Meier",), typed=how) == want
            notes.add("dictate.tested", [before, heard, how], want)
    dice = random.Random(17)
    before = [one for one in BEFORE.strip("\n").split("|")] + [one.replace("\\n", "\n").replace("\\t", "\t") for one in BEFORE.strip("\n").split("|")]
    before = list(dict.fromkeys([*before, *(one[0] for one in test_dictation.WRITTEN)]))
    said = list(dict.fromkeys([*lines(SAID), *(one[1] for one in test_dictation.WRITTEN + test_dictation.TYPED)]))
    names = [(), ("Meier", "Asha", "Berlin"), ("straße", "ΣΊΣΥΦΟΣ")]
    for heard in said:
        for typed in (False, True):
            dictate.written(heard, typed=typed)
        for there in dice.sample(before, 14):
            dictate.written(heard, there, names=dice.choice(names), typed=dice.random() < 0.2)
    words = [w for one in said for w in one.split()]
    marks = list(dictate.MARKS)
    extra = ["literal", "capital", "cap", "all caps", "numeral", "point", "one", "two", "nine", "zero", "twelve", "the", "a", "word", "my", ".", ",", "...", "?", "I", "Asha", "3", "17"]

    def made():
        out = []
        for _ in range(dice.randint(1, 9)):
            out.append(dice.choice(marks) if dice.random() < 0.3 else dice.choice(extra) if dice.random() < 0.3 else dice.choice(words))
        text = dice.choice([" ", " ", " ", ", ", "  "]).join(out)
        return text[:1].upper() + text[1:] + dice.choice(["", ".", ".", "?", ","]) if dice.random() < 0.6 else text

    for _ in range(3500):
        heard, there = made(), dice.choice([*before, "", "", made()])
        dictate.written(heard, there, names=dice.choice(names), typed=dice.random() < 0.15)
        dictate.steady(heard, dice.random() < 0.3)
        dictate.gap(there, heard)
        dictate.begins(there)
        dictate.quoted(there)
    for heard in phrases():
        dictate.written(heard, dice.choice(before), names=dice.choice(names))
        dictate.steady(heard), dictate.steady(heard, True), dictate.key(heard)
    texts = [one[0] for one in test_dictation.FOUND] + [made() for _ in range(500)] + phrases()[::3]
    texts += ["tea and tea and tea", "Tea, milk\nand TEA\n\nmilk tea", "இது நல்ல பாட்டு. நல்ல பாட்டு!", "यह अच्छा है अच्छा", "it's its it’s", "7 seven VII", "note book notebook note-book", "Meier Mayer Meyer Maier", ""]
    for text in texts:
        for _ in range(3):
            some = text.split()
            at = dice.randrange(len(some) + 1)
            want = " ".join(some[at : at + dice.randint(1, 4)])
            if want and dice.random() < 0.4:  # misheard
                n = dice.randrange(len(want))
                want = want[:n] + dice.choice(["", "e", "a", "tt", want[n].swapcase(), "ை"]) + want[n + 1 :]
            for a, b in dictate.find(text, want):
                dictate._ends(text, a, b)
        a, b = sorted((dice.randrange(len(text) + 1), dice.randrange(len(text) + 1)))
        dictate._ends(text, a, b)
        dictate.stamp(text)
        dictate._plain(text)
        dictate._equal(text, dice.choice([text, text.upper(), text + " ", text.replace(" ", "\xa0"), text.replace("'", "’"), text.replace("\n", "\r\n"), text + "x", "“" + text]))
    for text in [*texts, *tested("dictation")]:
        dictate.key(text)
