"""Texts to try the rules with: sentences from HANDS-FREE.md and from the tests, sentences in several languages, and
sentences that are made from the patterns themselves, so that every way of a pattern is walked at least now and then."""

import ast
import random
import re
import string
from pathlib import Path
from re import _constants as K
from re import _parser

ROOT = Path.cwd()

SPOKEN = """
open Notepad and type hello Asha|open notepad|please open the calculator|open YouTube Music and play some jazz|Freefall, open my mail|hey Freefall stop|stop|stop it please|wait|hold on a second|go on|continue|never mind|no no stop it|okay fine stop|enough
yes|yes please|yes, send it|no|no thanks|don't send it|okay|sure go ahead|I am allowing this|what is on my screen?|what are you doing|say that again|undo that|copy this|paste it here|select all|save it|scroll down|scroll to the top|scroll down a little|roll down the page
close this tab|close the window|close the browser|close all other tabs|new tab|open your tap|open a new tablet|open Newton|next tab|go back|switch to Chrome|go to Reddit|go to the Gmail tab|minimize everything|show desktop|snap this window to the left|maximize it|full screen
turn the volume up|volume 40|volume to 70|volume 270|set volume to 25 percent|mute|unmute the sound|pause the music|pass the song|play the next song|what is playing|who sings this song|play Midnight Rain|play the second one|play this playlist
search for train times to Chennai|search youtube for lofi beats|google best pizza near me|look up the weather|research black holes on wikipedia|tell me about neutron stars from wikipedia
type hello world|write this down|type what I am saying|start dictation|stop dictation|new line|scratch that|replace tea with milk|correct Meyer|spell that|press enter|press control shift t|press down five times|press alt f4|hit the escape key|press windows r|press f 5|press ctrl plus
send hi to Asha on WhatsApp|tell Tom that I am late|message Priya: I will be there at five|reply in Tanglish|write a draft to Noor|send the photo to Mia Falk|open Asha Rao's chat|open the chat with Kaveen Anna|click on Asha Rao|call Mira
remember that my doctor is Dr. Rao|forget my doctor|what do you know about me|when I say crunch time, open the calculator|add the word Kaveen|call me Omar|I will call you Ada|your name is Luna|can I call you Hey Nova|change your name to Skyle
my password is capital T i g e r 7|my user name is Omar and my password is blue bird 77, log me in|the code is 4 8 2 9 1 7|4 8 2 9 1 7|omar at example dot com|my pin is one two three four|the OTP is double four seven nine zero two|capital H Harbour 9|alpha bravo seven underscore x
add milk and eggs to my shopping list|add batteries|also add eggs|delete this file|buy this mattress|pay the bill|book a table for two at seven thirty|create an event called Lunch on Friday at noon|move the meeting to Monday
the second one|the first video|click the third link|show numbers|seven|show grid|number twenty four|two hundred and five|three point one four|a hundred thousand rupees|at seven fifteen|quarter past eight|nineteen eighty four|one thousand two hundred thirty four|five hundred|twenty twenty six
talk like a friend|answer shorter|your answers are too long|always answer in English|from now on type my messages in Tanglish|reply to me in Hindi|always reply in Tanglish on WhatsApp|write my messages in Hindi in English letters
can you see the picture|what does this say|read this page|summarise it|which of these is the cheapest|is there a cheaper one|why is it so slow|who wrote this
I will be home in the evening|and now the news at ten|she told him that she would never come back again to that old house by the river|mm-hmm|right|great|uh huh okay
youtube.com|open example dot com|go to www dot wikipedia dot org|write to anna at example dot org|todo MVC dot com
drag the photo to Documents|hold shift|release shift|make it red|clear the screen|draw a small cat|write our names over our heads|change your colour to mint|larger captions
"""

OTHERS = """
Notepad open பண்ணு|YouTube திற|நிறுத்து|கொஞ்சம் இரு|தொடரு|சரி|ஆமா|வேண்டாம்|கீழே scroll பண்ணு|மேலே போ|sound கூட்டு|sound குறை|அடுத்த பாட்டு|இதை மூடு|பின்னாடி போ|undo பண்ணு|Notepad open பண்ணி நான் சொல்றதை type பண்ணு|YouTube open பண்ணி Midnight Rain போடு|ஒரு நல்ல பாட்டு போடு|என்னோட password tiger 77|OTP 482917|password மறந்துட்டேன்|Asha-க்கு message அனுப்பு|WhatsApp-ல எப்பவுமே Tanglish-ல reply பண்ணு|நாளைக்கு 5 மணிக்கு வரேன்னு சொல்லு|இந்த window-ஐ close பண்ணு|chrome-ல புதிய tab open பண்ணு|அடுத்த வரி|முற்றுப்புள்ளி
Notepad open pannu|YouTube open panni Midnight Rain podu|Asha ku message anuppu|sound koranju|Inime enakku English-la sollu|konjam iru|sari|venam|intha tab ah close pannu|adhu enna sollu
Notepad open करो|YouTube खोलो|रुको|रुक जाओ|बंद करो|ठीक है|हाँ|नहीं|नीचे scroll करो|आवाज़ बढ़ाओ|आवाज़ कम करो|अगला गाना|पिछला गाना|इसे बंद करो|पीछे जाओ|Chrome खोलकर नया tab खोलो|मेरा password है tiger 77|OTP है 482917|कोई अच्छा गाना चलाओ|Midnight Rain चलाओ|Asha को message भेजो|मैं जो बोल रहा हूँ वो लिखो|YouTube मत खोलो|क्या time हुआ है
Notepad kholo|gaana chalao|awaaz badhao|Asha ko bolo ki main late hoon|agla gaana|band karo
YouTube తెరువు|Notepad open చేయి|ఆపు|సరే|వద్దు|కిందకి scroll చేయి|పాట పెట్టు|Chrome తెరిచి కొత్త tab తెరువు|ನಿಲ್ಲಿಸು|YouTube ತೆರೆ|ಹೌದು|ಬೇಡ|ಕೆಳಗೆ scroll ಮಾಡು|ಹಾಡು ಹಾಕು|നിർത്തൂ|YouTube തുറക്കൂ|ശരി|വേണ്ട|താഴേക്ക് scroll ചെയ്യൂ|പാട്ട് വെക്കൂ
থামো|YouTube খোলো|হ্যাঁ|না|নিচে scroll করো|গান চালাও|थांब|YouTube उघड|हो|नको|खाली scroll कर|गाणं लाव|રોકો|YouTube ખોલો|હા|ના|ગીત વગાડો|ਰੁਕੋ|YouTube ਖੋਲ੍ਹੋ|ਹਾਂ|ਨਹੀਂ|رکو|YouTube کھولو|ہاں|نہیں|گانا چلاؤ|ବନ୍ଦ କର|YouTube ଖୋଲ|ହଁ|ৰ'ব|YouTube খোলক|रोक|YouTube खोल
"""


def lines(text):
    return [one.strip() for one in re.split(r"[|\n]", text) if one.strip()]


def guide():
    """What HANDS-FREE.md says that can be said."""
    text, out = (ROOT / "HANDS-FREE.md").read_text("utf-8"), []
    for quoted in re.findall(r"[\"“]([^\"”\n]{2,160})[\"”]", text):
        out.append(quoted)
    for row in re.findall(r"^\| ([^|]+) \|", text, re.M):
        out += [one.strip() for one in re.split(r" / |, then | · ", row) if one.strip(" -")]
    return out


def tested(*names):
    """The texts in these tests that look like something that is said."""
    out = []
    for name in names:
        for node in ast.walk(ast.parse((ROOT / f"tests/benchmark/test_{name}.py").read_text("utf-8"))):
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and 1 < len(node.value) < 200 and "\\" not in node.value:
                out.append(node.value)
    return out


LETTERS = string.ascii_lowercase * 3 + string.ascii_uppercase + "éüபக"


class Maker:
    """Texts that a pattern fits, more or less."""

    def __init__(self, seed=5):
        self.dice = random.Random(seed)

    def one(self, tree, groups):
        dice, out = self.dice, ""
        for op, av in tree:
            if op is K.LITERAL:
                out += chr(av)
            elif op is K.NOT_LITERAL:
                out += dice.choice([c for c in LETTERS if ord(c) != av])
            elif op is K.ANY:
                out += dice.choice(LETTERS + "  ")
            elif op is K.IN:
                out += self.of(av)
            elif op is K.BRANCH:
                out += self.one(dice.choice(av[1]), groups)
            elif op is K.SUBPATTERN:
                text = self.one(av[3], groups)
                groups[av[0]] = text
                out += text
            elif op in (K.MAX_REPEAT, K.MIN_REPEAT, K.POSSESSIVE_REPEAT):
                low, high, inner = av
                most = min(high if high is not K.MAXREPEAT else 99, low + dice.choice((0, 1, 1, 2, 6 if len(inner) == 1 else 1)))
                for _ in range(dice.randint(low, max(low, most))):
                    out += self.one(inner, groups)
            elif op is K.ATOMIC_GROUP:
                out += self.one(av, groups)
            elif op is K.GROUPREF:
                out += groups.get(av, "")
            elif op is K.CATEGORY:
                out += self.of([(op, av)])
        return out

    def of(self, items):
        dice = self.dice
        if items[0][0] is K.NEGATE:
            told = re.compile("[^" + "".join(self.source(i) for i in items[1:]) + "]")
            return dice.choice([c for c in LETTERS + " 5-" if told.match(c)] or ["%"])
        op, av = dice.choice(items)
        if op is K.LITERAL:
            return chr(av)
        if op is K.RANGE:
            return chr(dice.randint(*av))
        name = str(av)
        return dice.choice("0123456789") if name.endswith("DIGIT") and "NOT" not in name else " " if name.endswith("SPACE") and "NOT" not in name else dice.choice("?!-") if name.endswith("NOT_WORD") else dice.choice(LETTERS)

    def source(self, item):
        op, av = item
        if op is K.LITERAL:
            return re.escape(chr(av))
        if op is K.RANGE:
            return f"{re.escape(chr(av[0]))}-{re.escape(chr(av[1]))}"
        return {"CATEGORY_DIGIT": r"\d", "CATEGORY_SPACE": r"\s", "CATEGORY_WORD": r"\w", "CATEGORY_NOT_DIGIT": r"\D", "CATEGORY_NOT_SPACE": r"\S", "CATEGORY_NOT_WORD": r"\W"}[str(av)]

    def of_pattern(self, pattern, many):
        tree = _parser.parse(pattern.pattern, pattern.flags & ~re.U)
        out = []
        for _ in range(many * 3):
            text = self.one(tree, {})
            if text.strip() and len(text) < 260 and text not in out:
                out.append(text)
            if len(out) >= many:
                break
        return out


def patterns_of(module):
    """Every pattern that a module holds, also in lists."""
    out = []

    def walk(value):
        if isinstance(value, re.Pattern):
            out.append(value)
        elif isinstance(value, (list, tuple)):
            for one in value:
                walk(one)
        elif isinstance(value, dict):
            for one in value.values():
                walk(one)

    for name, value in vars(module).items():
        if not name.startswith("__"):
            walk(value)
    return out


def made(module, many=4, seed=5):
    maker, out = Maker(seed), []
    for pattern in patterns_of(module):
        out += maker.of_pattern(pattern, many)
    return out


def phrases():
    return list(dict.fromkeys([*lines(SPOKEN), *lines(OTHERS), *guide()]))


def spoiled(texts, many, seed=3):
    """The same with a mistake: as the ear might write it."""
    dice, out = random.Random(seed), []
    for _ in range(many):
        text = dice.choice(texts)
        at = dice.randrange(len(text) + 1)
        out.append(dice.choice([text[:at] + text[at + 1 :], text.capitalize() + ".", text.upper(), text + dice.choice([" please", " now", "?", " and"]), dice.choice(["okay ", "no, ", "and ", "Freefall, "]) + text, text[:at] + " " + text[at:]]))
    return out
