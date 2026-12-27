"""How loud it is at the microphone, and what stops something when there is no plan."""

import random
from array import array

WANTED = {"continuous.loudness": 260, "speech.stop_phrase": 500}


def more(notes):
    from common import phrases

    from ffdesk import continuous, speech
    from ffdrive.mind import STOP

    dice = random.Random(6)
    for n in range(260):
        loud = dice.choice((0, 3, 60, 90, 91, 400, 2000, 2490, 2500, 9000, 32767))
        sound = array("h", (dice.randint(-loud, loud) for _ in range(dice.choice((0, 1, 15, 16, 17, 160, 700)))))
        if n % 9 == 0 and sound:
            sound[dice.randrange(len(sound))] = -32768
        continuous.loudness(sound.tobytes() + b"\1" * (n % 2))
    for text in [*sorted(STOP), "Cancel task", "Never mind!", "Free fall, stop.", "Stop Freefall", "WAIT…", "stop  it", "don't stop", "", " ", "அது வேண்டாம்", "STOP IT!!"]:
        for one in (text, text.capitalize() + ".", f" {text}, "):
            speech.stop_phrase(one)
    for text in dice.sample(phrases(), 200):
        speech.stop_phrase(text)
