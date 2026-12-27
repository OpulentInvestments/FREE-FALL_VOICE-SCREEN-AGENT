"""What is said aloud, and what of a phrase was only the echo of it. (Not ffdrive/spoken.py: that is in `words`.)"""

import random

WANTED = {"spoken.short": 1500, "spoken.aloud": 1500, "spoken.words": 600, "spoken.without_echo": 2500, "spoken.interrupts": 2500}


def more(notes):
    from common import phrases

    from ffdesk import spoken

    dice = random.Random(5)
    said = [
        "Your browser opens a page. Sign in there. When it shows the code ABCD-2345, say “click connect this PC”.",
        "I speak slower now. Do you still understand me? Then say “keep it”. Without that I change it back.",
        "The mail is open. It is from Asha, about the invoice! Shall I read it? It has 3 pages.",
        "Do you mean Notepad?",
        "See https://example.com/a?b=c for more. The rest is there too, and it goes on and on without any end in sight",
        "Volume 40 percent.",
        "Your code is 482913. The card 4111 1111 1111 1111 is not accepted. The zip code 60439 is right. PIN: 4 8 2 9.",
        "482913 is your password",
        "Das Passwort ist 1234-5678",
    ]
    every = [*said, *dice.sample(phrases(), 400)]
    for text in every:
        spoken.aloud(text), spoken.words(text)
        for limit in (20, 60, 160, 300):
            spoken.short(text, limit)
    for _ in range(3000):
        a, b = dice.choice(every), dice.choice(every)
        words, own = a.split(), b.split()
        cut = dice.randint(0, len(words))
        kind = dice.randint(0, 5)
        if kind == 0:
            heard = " ".join(own[dice.randint(0, max(0, len(own) - 1)):] + words[:cut])
        elif kind == 1:
            heard = " ".join(words[:cut] + own[: dice.randint(1, 8)])
        elif kind == 2:
            some = own[: dice.randint(1, 12)]
            if some:
                some[dice.randrange(len(some))] = dice.choice(["stop", "yes", "no", "wait", "umm"])
            heard = " ".join(some)
        elif kind == 3:
            heard = dice.choice(["stop", "no", "yes please", "notepad", "wait a moment", "cancel", ""])
        else:
            heard = a
        spoken.without_echo(heard, b), spoken.interrupts(heard, b)
