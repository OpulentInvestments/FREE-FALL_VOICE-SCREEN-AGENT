"""Tasks that follow each other: what the next one is told about the last one, about what was found in it, and for how long that counts."""

from . import NOW, over, talk, tell

SEEN = ["Rovers v United, 21 Jan 1:30 AM, cup", "Ticket 1,240 rupees"]


def do(said, answer, facts=(), found="", how="done", **more):
    steps = [("say", said), NOW]
    if facts or found:
        steps.append(tell("progress", now="", story=["it read the page"], facts=list(facts), found=found))
    return *steps, *over(how, answer, **more), NOW


def talks():
    first = "When do the Rovers play?"
    for wait in (0.0, 60.0, 880.0, 905.0, 4000.0):
        talk(f"a question about the last answer after {wait:.0f} s", *do(first, "On 21 January at 1:30 AM.", SEEN, "Fixtures of the cup"), ("wait", wait), *do("And how much was it?", "1,240 rupees."), *do("Put that into my calendar", "It is there."), voice=True)
    for how in ("failed", "blocked", "stopped", "stuck", "error", "asked"):
        talk(f"the last one ended with {how}", *do(first, "I could not read it.", SEEN[:1], how=how), *do("Try the other page", "Here it is.", SEEN[1:]), *do("Which one was cheaper?", "The first."), voice=True)
    talk("only a page and no facts", *do("Open the page of the cup", "It is open.", found="Fixtures of the cup"), *do("What does it say about Friday?", "Nothing."), voice=True)
    talk("only facts", *do("Read this page", "I read it.", SEEN), *do("Say that again shorter", "On 21 January."), voice=True)
    talk("long facts are cut", *do("Read all of it", "Done. " * 200, ["x" * 900, "y" * 1500, "z" * 1500], "w" * 700), *do("What was the last word?", "z"), voice=True)
    talk("facts of two tasks", *do("Read the first page", "A.", ["the first fact"]), *do("Read the second page", "B.", ["the second fact"]), *do("Compare them", "C."), ("wait", 895.0), *do("Compare them once more", "D."), voice=True)
    talk("many answers are told short, the last one whole", *[one for n in range(7) for one in do(f"Question {n}", f"Answer {n}: " + "it is as it is. " * 20)], *do("And now?", "Fine."), voice=True)
    talk("a stop forgets nothing that was found", *do(first, "On 21 January.", SEEN), ("say", "Look up the next one"), NOW, ("say", "Stop."), ("end", 0), NOW, *do("How much was the ticket?", "1,240 rupees."), voice=True)
    talk("a fixed command in between", *do(first, "On 21 January.", SEEN), ("say", "Volume up"), NOW, *do("How much was the ticket?", "1,240 rupees."), voice=True)
    talk("typed after said", *do(first, "On 21 January.", SEEN), ("type", "How much was the ticket?"), NOW, *over("done", "1,240 rupees."), NOW)
    talk("words that come in the middle", ("say", first), NOW, tell("progress", now="I look", story=["it looked"], facts=SEEN[:1], found="a page"), ("say", "Only those in January"), tell("heeded", ok=True), NOW, *over("done", "On 21 January."), NOW, *do("And in February?", "None."), voice=True)
    talk("the proof was refused", *do(first, "I can't find a time there.", how="failed", facts=[], found=""), *do("Look at the other site", "At 1:30 AM.", SEEN[:1]), *do("Are you sure?", "Yes."), voice=True)
