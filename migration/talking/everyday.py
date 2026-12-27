"""Everything that HANDS-FREE.md tells the user to say: to a desk that waits, while a task is at work, after a task has asked something, and typed. The
phrases lie in hands-free.txt, taken out of that file by a script."""

from pathlib import Path

from . import NOW, over, talk, tell

OPENS = {"set up hands-free"}  # the welcome: crates/desk/tests/setup.rs
SAID = [one for one in (Path(__file__).parent / "hands-free.txt").read_text("utf-8").splitlines() if one not in OPENS]


def talks():
    for said in SAID:
        talk(f"a desk that waits: {said}", ("say", said), NOW, ("wait", 1.0), voice=True)
        talk(f"a task is at work: {said}", ("say", "Fill the office list for me"), NOW, tell("progress", now="I look", story=["it looked"]), ("say", said), ("wait", 1.0), voice=True)
        talk(f"typed: {said}", ("type", said), NOW, ("wait", 1.0))
        talk(f"a question stands: {said}", ("say", "Write to Asha"), NOW, *over("asked", "What shall I write?"), NOW, ("say", said), ("wait", 1.0), voice=True)
