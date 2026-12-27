"""What the tests of the Python app ask of its functions: every call is noted while they run, with what came of it. Nothing is added to them."""

import random

WANTED = [
    "listed.shortlist", "listed.together", "listed.private", "listed.public", "listed.written", "listed.news", "listed.runs", "listed.unclocked", "listed.only_a_clock", "listed.overtaken", "listed.beside",
    "listed.again", "eyes.told_of", "eyes.pressable", "listed.called", "listed.addressed", "listed.rivals", "listed.recipient", "listed.fits", "listed.heading", "listed._bones", "listed.nth", "listed.misheard",
    "listed.holds", "listed.meant", "listed.named", "listed.numbers", "agent.worded", "agent.proof_of", "agent.looks", "agent.squeezed", "agent.choice", "eyes.wrong_length", "listed.brief", "listed.told",
    "listed.sight", "listed.question", "listed.head_of", "listed.sings", "research.subject", "research.link", "research.tidy", "research.safe", "research.material", "research.digest", "research.address",
    "research.marked", "research.around", "research.notes", "listed.parse", "listed.drawing", "listed.look", "listed.route", "listed.places", "listed.risky_keys", "listed._text", "consent.refusal",
]  # fmt: skip
MOST = 9000


def more(notes):
    """Pages that ask about cookies in every way that the tests know, and with their words mixed."""
    from ffdrive import consent
    import test_consent as T

    dice = random.Random(8)
    names = "Accept all|Reject all|More options|Accept|Decline|Customise|Manage Preferences|Only necessary|Cookie settings|Deny|Customize|Allow all|DISAGREE|AGREE|Continue without accepting|Agree and close|Learn more|Required only|Use necessary cookies only|Reject non-essential cookies|I agree|I do not agree|Refuse|Got it|Reject optional cookies|OK|Yes, I agree|No, thank you|No, thanks.|Manage cookies|Settings|Strictly necessary cookies only|Accept & continue|Refuse all, opens a new window|I’m okay|Close|".split("|")
    abouts = ["We use cookies to make this site better.", "We care about your privacy", "Lunch with the team on Friday", "", "Tracking technologies and personal data", "This is about nothing"]
    for _ in range(4000):
        rows = [*T.PAGE]
        if about := dice.choice(abouts):
            rows.append(T.row(T.TEXT, about, dice.randrange(0, 900), dice.randrange(300, 900), dice.randrange(50, 700), 40))
        for n in range(dice.randint(1, 4)):
            rows.append(T.row(dice.choice([T.BUTTON, T.BUTTON, T.BUTTON, T.LINK, T.GROUP]), dice.choice(names), 200 + dice.randrange(100, 400) * n, dice.choice([800, 800, 800, dice.randrange(600, 900)]), dice.randrange(40, 200), 40, dice.random() > 0.07))
        dice.shuffle(rows)
        consent.refusal(rows)
