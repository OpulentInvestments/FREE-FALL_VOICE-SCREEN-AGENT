"""A stop word typed in the ask box ends the running task, like the same word spoken."""

import pytest
from brain_host import as_brain_host
from test_voice_e2e import FIRST, RECORDED, finished, local, offline, paused, whisper, wire  # noqa: F401

SCRIPT_LINES = [FIRST, 'type "hello"', 'say "I typed hello"', 'done "typed hello"']


def queued(e):
    return e["type"] == "task.updated" and "queued" in str(e)


def run(send, check, whisper, monkeypatch):  # noqa: F811
    as_brain_host(monkeypatch, "macos")
    whisper.text = RECORDED["en_open_type"]

    async def body(c, created, planner):
        c.hold.clear()  # the first command is out and not confirmed yet
        await c.speak("en_open_type")
        await c.wait(lambda e: e["type"] == "computer.commands")
        mark = len(c.events)
        await send(c)
        await c.wait(lambda e: paused(e) or queued(e) or e["type"] == "error", start=mark)
        c.hold.set()
        await c.wait(finished, 10, mark)
        await c.settle()
        check(c)

    wire(local("en"), body, monkeypatch)


@pytest.mark.parametrize("text", ["stop", "Stop.", "cancel", "arrête", "para"])
def test_typed_stop_ends_the_running_task(text, offline, whisper, monkeypatch):  # noqa: F811
    def check(c):
        assert c.lines == [FIRST]
        assert c.of("task.updated")[-1]["state"] == "stopped"
        assert c.of("error") == []

    run(lambda c: c.send("input.text.append", text=text), check, whisper, monkeypatch)


@pytest.mark.parametrize("data", [{"text": "stop the timer"}, {"text": "stop", "replay": True}])
def test_a_typed_request_or_a_replay_does_not_stop_it(data, offline, whisper, monkeypatch):  # noqa: F811
    def check(c):
        assert c.lines[:4] == SCRIPT_LINES

    run(lambda c: c.send("input.text.append", **data), check, whisper, monkeypatch)
