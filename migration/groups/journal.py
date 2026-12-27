"""What of a line may stand in the log."""

import random

WANTED = {"journal.cover": 2500, "journal.safe": 1500, "journal.front": 60}


def more(notes):
    from common import phrases

    from ffdesk import journal

    dice = random.Random(9)
    said = [
        "my password is tiger77",
        "மேலே என் password வந்து tiger77",
        "मेरा password है tiger77",
        "the code is 482913",
        "S0mmer!tiger77",
        "K, X, B, T, seven, seven",
        "sk-tiger77tiger77tiger77tiger77",
        "type Password #4: tiger77",
        "type PIN #5: 4821",
        "type Message #6: see you at 5",
        "type Search #2: S0mmer!tiger77",
        "type Mail #2: asha.example@example.com",
        "type Address #2: https://example.com/a$b",
        'new: text "Your verification code is 482913"',
        "In front: Blender, window \"Unsaved\"",
        "press shift+a: pressed",
        "The invoice of 12 May 2026 is 1,250.00 rupees",
        "One-time password: 77 12 90, valid for 10 minutes",
        "The key is under the mat 3",
        "Security update KB5043 is there",
        "add it to the cart: 2 x 14.99",
        "உங்கள் OTP 482913",
    ]
    every = [*said, *phrases()]
    for text in every:
        journal.cover(text)
    for _ in range(1600):
        some = "\n".join(dice.choice(every) for _ in range(dice.randint(0, 5)))
        journal.safe(some)
        journal.safe(some, dice.choice([20, 140, 1600]))
        journal.cover(f"{dice.choice(['type ', 'add ', 'pick ', 'here ', 'say: ', 'click ', ''])}{dice.choice(['Password', 'Name #2', 'PIN', 'Search', ''])}: {dice.choice(every)}")
    journal.safe("x" * 9000), journal.safe(None), journal.safe("")
    for text in ('The user says: "add a cube"\nIn front: Blender, window "Unsaved"\nmore', "nothing", "In front: Mail, window \"Your code is 482913\".", "In front: " + "long " * 60, ""):
        journal.front(text)
