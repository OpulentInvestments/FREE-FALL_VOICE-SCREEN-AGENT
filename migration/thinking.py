"""Scenes for migration/think.py: questions as a task process has them, and what the pretended AI answers. All of it invented."""

import base64

JPEG = base64.b64encode(b"\xff\xd8 no real picture \xff\xd9").decode()
SKILL = """---
name: tea
description: "How the user likes their tea,   and when"
---
Always two spoons. Never milk.
"""


def see(n, said="", first=False, words=(), context="", did="", screen="list", effort="low", image=None, **more):
    text = "\n".join(part for part in (said, context, did, screen) if part)
    parts = dict(first=first, said=said, words=list(words), context=context, did=did, screen=screen)
    return dict(ev="ask", id=f"q{n}", use="see", effort=effort, text=text, parts=parts, **(dict(image=image) if image else {}), **more)


def other(n, use, text, effort=""):
    return dict(ev="ask", id=f"q{n}", use=use, effort=effort, text=text)


def ask(*asks, apart=0.0):
    return dict(asks=list(asks), apart=apart)


def scenes():
    begin = see(1, 'The user says: "play a song"', first=True, context="Time: Friday, 10:00")
    done = dict(over=dict(status="done", summary="It plays.", last=["click \"Play\": it plays"]))
    way = [ask(begin), ask(see(2, did='Your lines did this:\n- click "Play": it plays', screen="new list")), done]
    out = [
        dict(title="a task of two answers", steps=way, answers=["click Play #1", "done: It plays."]),
        dict(
            title="two tasks in one conversation",
            steps=[*way, ask(see(3, 'The user says: "louder"', first=True, context="Time: Friday, 10:05")), ask(see(4, did="- volume: 60", screen="last list")), dict(over=dict(status="unverified", summary="I did the steps.", last=[]))],
            answers=["click Play #1", "done: It plays.", "volume: up", "done: It is louder."],
        ),
        dict(
            title="with pictures",
            steps=[ask(see(1, 'The user says: "the red one"', first=True, image=JPEG)), ask(see(2, did="- click at 5,5", image=JPEG)), dict(over=dict(status="failed", summary="It did not work.", last=["a", "b"]))],
            answers=["click at 5,5", "stuck: no"],
        ),
        dict(
            title="the user speaks while it works",
            steps=[ask(begin), ask(see(2, words=["no, the blue one", "and quickly"])), ask(see(3, did="- it is there")), dict(over=dict(status="stopped", summary="Stopped."))],
            answers=["click Red #1", "click Blue #2", "done: ok"],
        ),
        dict(
            title="the user speaks into the question",
            steps=[ask(see(1, 'The user says: "red"', first=True), see(2, 'The user says: "red"\nThen the user said: "no, blue"', words=["no, blue"]), apart=0.7), dict(over=dict(status="done", summary="ok"))],
            answers=[dict(text="click Red #1", after=1.6), "click Blue #2"],
        ),
        dict(
            title="a task that is broken off, and the next one",
            steps=[ask(begin), dict(over=dict(status="stopped", summary="Stopped.")), ask(see(2, 'The user says: "open the mail"', first=True, screen="mail list")), dict(over=dict(status="asked", summary="Which one?"))],
            answers=["click Play #1", "ask: Which one?"],
        ),
        dict(
            title="the task goes on without a new sentence",
            steps=[ask(begin), dict(over=dict(status="stopped", summary="Stopped.")), ask(see(2, did="- it went on", screen="list 2")), ask(see(3, screen="list 3"))],
            answers=["click Play #1", "press down", "done: ok"],
        ),
        dict(title="the server is busy for a moment", steps=[ask(begin)], answers=[dict(status=429, text="slow down"), "click Play #1"]),
        dict(title="the server says no", steps=[ask(begin), ask(see(2, 'The user says: "again"', first=True))], answers=[dict(status=403, text="no"), "click Play #1"]),
        dict(title="the server falls over twice", steps=[ask(begin)], answers=[dict(status=500, text="x"), dict(status=500, text="x")]),
        dict(title="an empty answer", steps=[ask(begin)], answers=["", "click Play #1"]),
        dict(title="more thought", steps=[ask(dict(begin, effort="medium")), ask(see(2, did="- x", effort="high"))], answers=["click Play #1", "done: ok"]),
        dict(
            title="other questions beside the conversation",
            steps=[ask(begin), ask(other(2, "check", "Is it there?", "low")), ask(other(3, "wish", "Did they want that?")), ask(other(4, "proof", "A form")), ask(other(5, "scope", "A window")), ask(other(6, "explain", "Why")), ask(other(7, "page", "A long page. " * 200)), ask(other(8, "read", "A text", "low")), ask(other(9, "what", "Something else")), ask(see(10, did="- x"))],
            answers=["click Play #1", "yes", "no", "ok", "yes", "It did not work.", "It is about a town.", "A summary", "click Save #1", "done: ok"],
        ),
        dict(
            title="a skill",
            skill=True,
            steps=[ask(see(1, 'The user says: "make tea"', first=True)), ask(see(2, did="- kettle: on")), dict(over=dict(status="done", summary="Tea."))],
            answers=["skill: tea", "click Kettle #1", "done: Tea."],
        ),
        dict(title="a skill that is not there", skill=True, steps=[ask(see(1, 'The user says: "make coffee"', first=True))], answers=["now: I look\nskill: coffee", "click Cup #1"]),
        dict(title="programs at the speed of the screen", quick=True, steps=[ask(begin), ask(other(2, "check", "Is it there?"))], answers=["click Play #1", "yes"]),
        dict(
            title="a conversation that gets too long",
            steps=[step for n in range(1, 6) for step in (ask(see(n, f'The user says: "part {n}"', first=True, did="long words " * 1500, screen=f"list {n}")), dict(over=dict(status="done", summary=f"Part {n}.")))],
            answers=[f"done: Part {n}." for n in range(1, 6)],
        ),
        dict(
            title="another model in between",
            steps=[*way, dict(set=dict(cloud_models=dict(local="model-2"))), ask(see(3, 'The user says: "louder"', first=True))],
            answers=["click Play #1", "done: It plays.", "volume: up"],
        ),
        dict(
            title="without Codex",
            set=dict(agent="own"),
            steps=[ask(dict(begin, image=JPEG)), ask(see(2, did="- it plays", screen="new list")), done],
            answers=["click Play #1", "done: It plays."],
        ),
        dict(title="without Codex, and the server says no", set=dict(agent="own"), steps=[ask(begin)], answers=[dict(status=400, text="no")]),
    ]
    return out
