"""Regression tests for Issue #2997: confirmed `press return` repeat guard.

When a confirmation prompt or pre-action screen update changes the screen before
an action executes, `_repeat_check()` used to compare against the turn-start
`ring.changes` count and reset `_repeat_streak` on every turn, blinding the
3-turn repeat guard so `press return` repeated and asked endlessly.

All tests run offline with synthetic frames and fake backends.
"""

from __future__ import annotations

import asyncio

from freefall.decide.fake import FakeDecider
from freefall.safety.gate import SafetyGate
from freefall.types import Frame
from test_brain import DISPLAY, _live

NO_OPINION = FakeDecider({"risk": 0})


def _push_change(brain, tag: bytes = b"ui") -> None:
    brain.ring.push(
        Frame(b"\xff\xd8" + tag + bytes([brain.ring.seq & 0xFF]), 1280, 831, brain.clock.now(), display=DISPLAY)
    )


def _returns(backend) -> int:
    return sum(e.kind == "key_down" and e.key == "return" for e in backend.posted)


def _clicks(backend) -> int:
    return sum(e.kind == "mouse_down" for e in backend.posted)


def test_repeated_confirmed_press_return_stops_as_stuck_when_prompt_changes_screen():
    brain, provider, backend, _ = _live("press return\n", decider=NO_OPINION, max_turns=8)
    confirm_reasons: list[str] = []

    async def confirm(cmd, verdict):
        confirm_reasons.append(verdict.reason)
        # Confirmation prompt/pill updates the screen before the key is sent.
        _push_change(brain, b"prompt")
        return True

    brain.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm)
    result = asyncio.run(brain.run("calculate 100+300"))

    assert result.status == "stuck"
    assert result.turns == 3
    assert len(confirm_reasons) == 2
    assert all("the focused element is unknown" in r for r in confirm_reasons)
    assert _returns(backend) == 2
    assert "No visible screen change after press return" in provider.calls[1]["messages"][1].content
    assert "exactly the same actions as last turn: press return" in provider.calls[2]["messages"][1].content


def test_pre_action_streaming_change_does_not_reset_repeat_guard():
    brain, provider, backend, _ = _live("press return\n", decider=NO_OPINION, max_turns=8)
    brain.gate.confirmations = False
    orig_stream = provider.stream

    async def stream_with_change(*args, **kwargs):
        _push_change(brain, b"stream")
        async for chunk in orig_stream(*args, **kwargs):
            yield chunk

    provider.stream = stream_with_change
    result = asyncio.run(brain.run("calculate 100+300"))

    assert result.status == "stuck"
    assert result.turns == 3
    assert _returns(backend) == 2
    assert "exactly the same actions as last turn: press return" in provider.calls[2]["messages"][1].content


def test_confirmed_press_return_that_actually_changes_screen_keeps_running():
    brain, _, backend, _ = _live("press return\n", decider=NO_OPINION, max_turns=5)
    confirms = 0

    async def confirm(cmd, verdict):
        nonlocal confirms
        confirms += 1
        _push_change(brain, b"prompt")
        return True

    brain.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm)
    orig_exec = brain.executor.execute

    async def exec_and_change(cmd, frame):
        res = await orig_exec(cmd, frame)
        _push_change(brain, b"post")
        return res

    brain.executor.execute = exec_and_change
    result = asyncio.run(brain.run("step through dialog"))

    assert result.status == "max_turns"
    assert result.turns == 5
    assert confirms == 5
    assert _returns(backend) == 5


def test_confirmed_press_return_with_done_and_prompt_change_stops_as_stuck():
    brain, provider, backend, _ = _live(
        ["press return\n", 'press return\ndone "400"\n', 'press return\ndone "400"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.1}),
        early_done_threshold=None,
        max_turns=8,
    )
    confirms = 0

    async def confirm(cmd, verdict):
        nonlocal confirms
        confirms += 1
        _push_change(brain, b"prompt")
        return True

    brain.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm)
    result = asyncio.run(brain.run("calculate 100+300"))

    assert result.status == "stuck"
    assert result.turns == 3
    assert confirms == 2
    assert _returns(backend) == 2
    assert "exactly the same actions as last turn: press return" in provider.calls[2]["messages"][1].content


def test_late_pre_input_frame_does_not_reset_repeat_guard():
    brain, provider, backend, _ = _live("press return\n", decider=NO_OPINION, max_turns=8)
    brain.gate.confirmations = False
    orig_exec = brain.executor.execute

    async def exec_with_late_pre_input_frame(cmd, frame):
        res = await orig_exec(cmd, frame)
        arrived = brain.clock.now()
        # Captured before the input was posted (1.4 < 1.5), but arrives during execution.
        brain.ring.push(Frame(b"\xff\xd8stale", 1280, 831, arrived, display=DISPLAY, meta={"captured": 1.4}))
        res.posted_client_t = 1.5
        res.posted_t = arrived + 0.05
        return res

    brain.executor.execute = exec_with_late_pre_input_frame
    result = asyncio.run(brain.run("calculate 100+300"))

    assert result.status == "stuck"
    assert result.turns == 3
    assert _returns(backend) == 2
    assert "No visible screen change after press return" in provider.calls[1]["messages"][1].content


def test_multi_action_turn_second_action_confirm_prompt_change():
    # Case 1: click changes nothing, press return's confirmation prompt changes screen -> stuck at turn 3.
    brain, _, backend, _ = _live("click 400 300\npress return\n", decider=NO_OPINION, max_turns=8)

    async def confirm(cmd, verdict):
        _push_change(brain, b"prompt")
        return True

    brain.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm)
    result = asyncio.run(brain.run("submit field"))
    assert result.status == "stuck"
    assert result.turns == 3
    assert _clicks(backend) == 2
    assert _returns(backend) == 2

    # Case 2: click DOES change screen before press return's confirmation -> keeps running.
    brain2, _, backend2, _ = _live("click 400 300\npress return\n", decider=NO_OPINION, max_turns=5)

    async def confirm2(cmd, verdict):
        _push_change(brain2, b"prompt")
        return True

    brain2.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm2)
    orig_exec2 = brain2.executor.execute

    async def exec_click_changes(cmd, frame):
        res = await orig_exec2(cmd, frame)
        if cmd.verb == "click":
            _push_change(brain2, b"click")
        return res

    brain2.executor.execute = exec_click_changes
    result2 = asyncio.run(brain2.run("submit wizard step"))
    assert result2.status == "max_turns"
    assert result2.turns == 5
    assert _clicks(backend2) == 5
    assert _returns(backend2) == 5


def test_say_before_confirmed_press_return_still_ignores_prompt_change():
    brain, _, backend, _ = _live('say "calculating"\npress return\n', decider=NO_OPINION, max_turns=8)
    confirms = 0

    async def confirm(cmd, verdict):
        nonlocal confirms
        confirms += 1
        _push_change(brain, b"prompt")
        return True

    brain.gate = SafetyGate(NO_OPINION, live=True, confirmations=True, confirm=confirm)
    result = asyncio.run(brain.run("calculate 100+300"))

    assert result.status == "stuck"
    assert result.turns == 3
    assert confirms == 2
    assert _returns(backend) == 2
