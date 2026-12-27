"""The microphone, what means “stop”, what is made of the words of the speech model, and the rules for the recogniser of Windows. Nothing is
heard: the ways to the microphone, the model and the apps of the Start menu are invented."""

import array
import hashlib
import os
import random
import struct
import subprocess
import tempfile
from pathlib import Path

WANTED = {"speech.stop_phrase": 900, "indic_ear.written": 2200}
APPS = {"paint": "paint-id", "snipping tool": "snip-id", "obs studio": "obs-id", "visual studio code": "code-id", "microsoft to do": "todo-id", "calculator": "calc-id", "Zed": "zed-id"}
AFTER = {"launcher": lambda module: setattr(module, "_start_apps", {})}  # nobody asks the PC


def noise(size, level, seed):
    """So many bytes of sound that everybody can make again."""
    out, x = array.array("h"), seed
    for _ in range(size // 2):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out.append((x >> 12) % (2 * level + 1) - level)
    return out.tobytes() + bytes(size % 2)


def microphone(notes):
    """Pieces of sound of any size on both ways, while something plays or not."""
    from ffdesk import microphone as M

    class Way:
        def __init__(self, category):
            self.coming = b""
            ways[category] = self

        def read(self):
            out, self.coming = self.coming, b""
            return out

        def muted(self):
            return now["off"]

        def close(self):
            pass

    ways, now, real = {}, {}, M.time
    M.time = type("Time", (), dict(monotonic=staticmethod(lambda: now["at"])))
    dice = random.Random(11)
    for _ in range(60):
        begins = dice.choice([100.0, 5000.5])
        now.update(at=begins, off=False, plays=False)
        mic = M.Microphone(streams=Way, loud=lambda: now["plays"])
        steps, out, share = [], [], dice.choice([1.0, 1.0, 0.98, 0.3, 2.5, 6.0, 0.05])
        voice = dice.choice([700, 4000, 20000])
        stops = dice.random() < 0.2  # the cleaned way falls silent
        for n in range(dice.randint(3, 25)):
            if dice.random() < 0.15:
                now["plays"] = not now["plays"]
            if dice.random() < 0.05:
                now["off"] = not now["off"]
            step = dict(
                after=dice.choice([0.04, 0.04, 0.1, 0.26, 0.6, 1.1, 2.0]), plays=now["plays"], off=now["off"], clean=dice.random() > 0.1,
                usual=[dice.choice([0, 640, 3200, 3200, 6400, 9601]), dice.choice([0, 50, 320, voice, voice]), dice.randrange(1 << 30)],
            )  # fmt: skip
            size, level, seed = step["usual"]
            step["cleaned"] = [0 if stops and n > 4 else size + dice.choice([0, 0, 0, -640, 640, 2]) * bool(size), min(32000, int(level * share)), dice.randrange(1 << 30)]
            now["at"] += step["after"]
            ways[M.ORDINARY].coming, ways[M.SPEECH].coming = noise(*step["usual"]), noise(*step["cleaned"])
            mic.clean = step["clean"]
            sound = bytes(mic.read())
            steps.append(step)
            out.append([len(sound), hashlib.sha256(sound).hexdigest()[:16], mic.silent, mic.cleaning, len(mic.sound), len(mic.better), mic.share])
        notes.add("microphone.run", [steps, begins], out)
    M.time = real


def garbled(dice, name):
    """A name as it may be heard."""
    for _ in range(dice.randint(0, 2)):
        at = dice.randrange(len(name))
        name = dice.choice(
            [name[:at] + name[at + 1 :], name[:at] + name[at] + name[at:], name[:at] + dice.choice("aeiou") + name[at + 1 :], name.replace("c", "k"), name.replace("i", "ee"), name.replace(" ", ""), name.replace("ph", "f"), name.lower()]
        )
    return name


def heard(notes):
    from common import phrases, spoiled, tested

    from ffdesk import speech
    from ffdrive import indic_ear as I
    from ffdrive import launcher

    dice, pool = random.Random(7), [*phrases(), *tested("tamil", "likeness")]
    for text in [*pool, *(one.upper() for one in pool[:150]), "Stop!", " stop now. ", "FREEFALL, STOP", "Stop_it", "never-mind", "Ｓｔｏｐ", "wait…", "stop ı", "nevermind?"]:
        speech.stop_phrase(text)
    torn = "let s go|that s it|he s here|don t do it|won t|can t you see|I m late|i m late|i ll come|they re gone|we ve got it|i|and i|i.|i, robot|vitamin i|i-pad|x/i|a.i|i'd say|i’ll|what is it|is anybody there|do you know|has he|okay so what|when is it|when i came|which one|how to do it|ok, and where|where s asha|who are you|have you seen it|a@b.example|see example.com|see example.com now|42|42 times|great!|…|a b c|ß is a letter|éclair|(maybe)|“yes”|நான் i"
    for text in [*pool, *torn.split("|"), *spoiled([*torn.split("|"), *pool], 700)]:
        for all_of_it in (False, True):
            I.written(text, all_of_it)

    screen = ["Settings", "Asha Rao", "Meera Shah", "Kaveen Anna", "Copper Moon", "Silver Lines", "Mani", "Marc", "Tim Hill", "Mira", "Add to cart", "Ian", "Tu Mil Jaaye", "Omar Vey", "Library", "New message", "Leo", "Noor", "Weekly plan 2026", "Zoë Falk", "நிலா", "Todo MVC"]
    sites = [*launcher.APPS, *launcher.SITES, *APPS, "spotify", "notepad", "whatsapp"]
    ways = ["open {}", "Open {}.", "{}", "play {}", "please open {} and read it", "send hi to {}", "{} open பண்ணு", "{} -க்கு message அனுப்பு", "click {} please", "what does {} say", "search for {}", "go to {} now", "{} ಗೆ ಹೋಗು", "open the chat with {}", "how many {} are there", "Open {} and {}", "close {}?", "start {} {}"]
    for n in range(2600):
        names = dice.sample(screen, dice.randint(0, 12))
        text = dice.choice(ways)
        while "{}" in text:
            text = text.replace("{}", garbled(dice, dice.choice(sites if dice.random() < 0.4 else names or screen)), 1)
        apps = APPS if n % 3 else {}
        launcher._start_apps = apps
        notes.add("indic.named", [text, names, list(apps)], I.named(text, names))
    for text in pool[::3]:
        launcher._start_apps = APPS
        notes.add("indic.named", [text, screen, list(APPS)], I.named(text, screen))

    said = [*dice.sample(pool, 200), "ம்", "ஹ்ம்.", "", "ம் ம்", "Hmm.", "REDACTED", "[REDACTED].", "my name is REDACTED", "[REDACTED] kal aana", "100%", "10000", "100% sure", "Okay", "Okay.", "yes", "free fall, stop", "ஃப்ரீ ஃபால் நிறுத்து", "फ्री फॉल रुको", "என் கடவுச்சொல் tiger77", "मेरा पासवर्ड है tiger 77", "ఓటీపీ 482917", "எஸ் டி ஆர்", "எஸ் ஒன் டூ", "open Spatify", "Spatify open பண்ணு", "omar at example dot com", "அ\u0bc6\u0bbe", "Cafe\u0301 open பண்ணு", "one two three four"]
    latin = ["S D R", "s one two", "tiger seven seven", "ம்", "", "hmm", "omar at example dot com", "எஸ்"]
    file = Path(tempfile.mkdtemp()) / "words.txt"
    for n in range(700):
        language = dice.choice(["ta", "ta", "en", "en", "hi", "gu", "kn", "ks", "te"])
        long = n % 35 == 0
        sound = [[dice.randint(1, 60) * 1600 + dice.choice([0, 0, 2, 1]), dice.choice([0, 3, 60, 900, 9000]), dice.randrange(1 << 30)] for _ in range(dice.randint(6, 12) if long else 1)]
        if long:
            sound = [[32000 * dice.randint(2, 6), level, seed] for _, level, seed in sound]
        words = dice.sample(["Kaveen", "Asha Rao", "Spotify", "  Zed  ", "", "Meera Shah"], dice.randint(0, 3))
        file.write_text("\n".join(words), "utf-8")
        names, apps, asked = dice.sample(screen, dice.randint(0, 5)), dice.choice([{}, APPS]), dice.random() < 0.35
        launcher._start_apps = apps
        one, asks = object.__new__(I.Indic), []
        one.words, one.language, one.asked = str(file) if n % 4 else "", language, lambda: asked

        def ask(sound, to=""):
            answer = dice.choice(latin if to == "en" else said)
            asks.append([len(sound), list(one.span), to or language, answer])
            return answer

        one.ask = ask
        found = one.read(b"".join(noise(*some) for some in sound), names)
        notes.add("indic.read", [language, sound, names, words if n % 4 else [], list(apps), asked, asks], [*found, one.latin])


def rules(notes):
    """What System.Speech makes of the rules: the bytes that go to the recogniser."""
    from ffdrive import called, windows_ear

    folder = Path(tempfile.mkdtemp())
    names = ["", "Leo", "Mister Fox", "Zoë", "Free Fall", "Hey Nova"]
    for n, name in enumerate(names):
        called.use(name)
        for kind, all in windows_ear.rules().items():
            for k, rule in enumerate(all):
                text = f'<grammar version="1.0" xml:lang="en-US" root="r" xmlns="http://www.w3.org/2001/06/grammar"><rule id="r" scope="public">{rule}</rule></grammar>'
                (folder / f"{n}-{kind}-{k}.grxml").write_text(text, "utf-8")
    called.use("")
    script = folder / "compile.ps1"
    script.write_text(
        "Add-Type -AssemblyName System.Speech\n"
        "Get-ChildItem \"$PSScriptRoot\\*.grxml\" | ForEach-Object { $out = [IO.File]::Create($_.FullName + '.cfg'); $in = [Xml.XmlReader]::Create($_.FullName); [Speech.Recognition.SrgsGrammar.SrgsGrammarCompiler]::Compile($in, $out); $in.Close(); $out.Close() }",
        "utf-8",
    )
    subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script)], check=True, env=dict(os.environ))
    for n, name in enumerate(names):
        out = {}
        for kind in ("call", "spell"):
            out[kind] = []
            for file in sorted(folder.glob(f"{n}-{kind}-*.cfg")):
                data = bytearray(file.read_bytes())
                data[20:36] = bytes(16)  # its own number, another one each time
                many, at, _, rules = struct.unpack_from("<4I", data, 56)
                data[at + 2 * many : rules] = bytes(rules - at - 2 * many)  # nobody has written anything there
                out[kind].append(data.hex())
        notes.add("windows.rules", [name], out)


def more(notes):
    microphone(notes)
    heard(notes)
    rules(notes)
