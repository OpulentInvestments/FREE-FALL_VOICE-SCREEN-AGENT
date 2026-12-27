"""How much a yes has to say, and what is said once more. After the classes Itself and Answers of test_listening.py and test_hooks.py."""

from . import NOW, over, talk, tell

SAID = (
    "Yes.|Yes, that's right.|Correct.|Yes, it is.|Looks good, send it.|Of course.|No.|No, that's wrong.|Not now.|Don't do that.|Wrong.|Yes, but to Priya.|Yes if it is cheap.|Yes or no?|Hmm, the weather.|"
    "What does it say?|Wait.|Okay.|Yes, send it.|Yes, pay now.|Pay it.|Yes, delete it.|Send it to Priya instead.|Stop.|Pardon?|ஆமா|हाँ"
).split("|")
ASKS = ("Send this to Asha Rao. Message: “I will pay you tomorrow”", "Click “Pay now”", "Empty the Recycle Bin", "Click “Don't save”")


def talks():
    for said in ("Say that again.", "What did you say?", "Pardon?", "Come again?", "What?"):
        talk(f"once more: {said}", ("say", "When is the meeting?"), NOW, *over("done", "The meeting is at nine."), NOW, ("say", said), NOW, ("say", said), NOW, voice=True)
    for what in ASKS:
        for said in SAID:
            talk(f"{what} - {said}", ("say", "Do it for me"), NOW, tell("confirm", id="c1", summary=what), ("wait", 1.5), ("say", said), ("wait", 1.0), *over("done", "It is done."), NOW, voice=True)
