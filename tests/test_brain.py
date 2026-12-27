import asyncio
from unittest.mock import patch

import pytest

from freefall.act.ax import AXElement
from freefall.act.executor import Executor
from freefall.act.quartz import DryRunBackend
from freefall.brain import Brain, BrainConfig, timing_table
from freefall.capture.ring import FrameRing
from freefall.clock import SessionClock
from freefall.decide.fake import FakeDecider
from freefall.elements import ElementStore
from freefall.providers.fake import FakeProvider
from freefall.safety.gate import SafetyGate
from freefall.safety.killswitch import KillSwitch
from freefall.types import DisplayGeometry, Frame

DISPLAY = DisplayGeometry(1, 0, 0, 1512, 982, 2.0)


def make(script, decider=None, delay=0.0, **cfg):
    clock = SessionClock()
    ring = FrameRing()
    ring.push(Frame(b"\xff\xd8jpeg", 1280, 831, clock.now(), display=DISPLAY))
    backend = DryRunBackend()
    ks = KillSwitch()
    provider = FakeProvider(script=script, chunk=5, delay_s=delay)
    decider = decider or FakeDecider({"risk": 0, "step_done": 0.9})
    brain = Brain(
        provider=provider,
        decider=decider,
        ring=ring,
        executor=Executor(backend, clock, ks),
        gate=SafetyGate(decider, platform=cfg.get("platform")),  # the brain's platform, if the test names one
        clock=clock,
        killswitch=ks,
        config=BrainConfig(**{"max_turns": 3, **cfg}),
        printer=lambda msg: None,
    )
    return brain, provider, backend, decider


def test_lines_after_a_rejected_line_never_run():
    # The type is over the length limit, so it is rejected; the Return after
    # it would submit whatever the field already held (public #1503).
    long = "x" * 2001
    brain, provider, backend, _ = make([f'click 10 10\ntype "{long}"\npress return\n', 'done "ok"\n'])
    result = asyncio.run(brain.run("test"))
    assert result.status == "done"
    assert [t.command for t in result.timings] == ["click 10 10", 'done "ok"']
    assert [e.kind for e in backend.posted].count("mouse_down") == 1
    assert not [e for e in backend.posted if e.kind not in ("mouse_move", "mouse_down", "mouse_up")]
    # The next turn names the rejected line and the one skipped after it.
    told = "\n".join(str(m.content) for m in provider.calls[1]["messages"])
    assert "type text longer than 2000 chars" in told
    assert "The 1 line(s) after the rejected line did not run: 'press return'" in told
    assert "no valid command lines" not in told


def test_a_rejected_line_stops_the_rest_of_its_reply_but_not_the_run():
    # Off screen, then a type that would go into whichever field has focus,
    # then a done that would end the task on a step that never ran.
    brain, provider, backend, _ = make(['click 99999 10\ntype "hello"\ndone "ok"\n', 'done "ok"\n'])
    result = asyncio.run(brain.run("test"))
    assert result.status == "done" and len(provider.calls) == 2
    assert [t.command for t in result.timings] == ['done "ok"']
    assert not backend.posted
    told = "\n".join(str(m.content) for m in provider.calls[1]["messages"])
    assert "The 2 line(s) after the rejected line did not run: 'type \"hello\"'; 'done \"ok\"'" in told


def test_target_decider_sees_the_newest_frame():
    brain, _, _, decider = make('done "ok"\n', verify_done=False)
    brain.cursor = lambda: (50, 30)
    brain.ax_chain = lambda x, y: [AXElement("AXButton", "Save"), AXElement("AXWindow", "Editor")]
    brain.transcript.append("What does this do?")
    newest = brain.ring.push(Frame(b"new screen", 1280, 831, brain.clock.now(), display=DISPLAY))

    with patch.object(decider, "decide", wraps=decider.decide) as decide:
        asyncio.run(brain.run("Explain the control"))

    decide.assert_awaited_once()
    assert decider.calls[0]["questions"] == ["target"]
    assert decide.await_args.kwargs["images"] == [newest]


TYPED_LIMIT = 15  # words: brain/loop.py GROUND_MAX_WORDS


def _grounding_run(task, typed, spoken=None):
    """Run one task with a Continue button under the pointer; return whether
    the target decider was asked and whether a pointer hint reached the model."""
    brain, provider, _, decider = make('done "ok"\n', verify_done=False)
    brain.cursor = lambda: (50, 30)
    brain.ax_chain = lambda x, y: [AXElement("AXButton", "Continue"), AXElement("AXWindow", "Apply")]
    brain.typed_task = typed
    if spoken is not None:
        brain.transcript.append(spoken)
    brain.ring.push(Frame(b"form", 1280, 831, brain.clock.now(), display=DISPLAY))
    asyncio.run(brain.run(task))
    told = "\n".join(str(m.content) for m in provider.calls[0]["messages"])
    return bool(decider.calls), "User most likely means" in told or "Element under the cursor" in told


def _words(n):
    """A request of exactly n words that says "this"."""
    words = ("fill out this job application using my resume below " + "Python SQL AWS " * 10).split()
    return " ".join(words[:n])


def test_a_long_typed_task_is_not_grounded_to_the_element_under_the_pointer():
    # A typed task with a pasted resume: "this" is the page, not Continue.
    task = "Fill out this job application using my resume below.\n\nRESUME\n" + "Python SQL AWS " * 20
    assert _grounding_run(task, typed=True) == (False, False)


@pytest.mark.parametrize("task", ["click this", "Click this.", "press that button"])
def test_a_short_typed_this_task_is_still_grounded(task):
    # The cutoff is for long typed tasks only: a short typed "click this"
    # still means the element under the pointer, and its hint reaches the model.
    assert _grounding_run(task, typed=True) == (True, True)


@pytest.mark.parametrize(("words", "grounded"), [(TYPED_LIMIT, True), (TYPED_LIMIT + 1, False)])
def test_the_typed_cutoff_boundary(words, grounded):
    asked, _ = _grounding_run(_words(words), typed=True)
    assert asked is grounded


def test_a_long_spoken_request_is_still_grounded():
    # Speech is grounded at any length: here the pointer really is the target.
    spoken = "okay so on this page I keep missing it can you please click this button right here under my mouse for me now thanks"
    assert len(spoken.split()) > TYPED_LIMIT
    asked, _ = _grounding_run(spoken, typed=False, spoken=spoken)
    assert asked


def test_a_long_request_from_the_app_microphone_is_grounded():
    # The app's push to talk starts the task from its text, with no transcript.
    asked, _ = _grounding_run(_words(TYPED_LIMIT + 5), typed=False)
    assert asked


def test_commands_dispatch_while_model_is_still_streaming():
    script = "click 10 10\n" + "x" * 200 + '\ndone "ok"\n'
    brain, provider, backend, _ = make(script, delay=0.005)
    result = asyncio.run(brain.run("test"))
    assert result.status == "done"
    first = result.timings[0]
    # The click was dispatched long before the provider finished streaming.
    assert first.dispatched_t is not None
    assert provider.timing.done_at is not None
    assert brain.clock.from_mono(provider.timing.done_at) - first.dispatched_t > 0.1
    assert [e.kind for e in backend.posted][:3] == ["mouse_move", "mouse_down", "mouse_up"]


def test_lines_after_done_never_run():
    brain, provider, backend, _ = make('click 10 10\ndone "ok"\nclick 20 20\ntype "late"\n')
    result = asyncio.run(brain.run("test"))
    assert result.status == "done" and result.commands == 2
    assert [t.command for t in result.timings] == ["click 10 10", 'done "ok"']
    assert [e.kind for e in backend.posted].count("mouse_down") == 1
    assert not any(e.kind == "unicode" for e in backend.posted)


def test_cancelled_run_releases_held_input():
    brain, provider, backend, _ = make("hold shift\n" + "x" * 2000 + "\n", delay=0.01)

    async def go():
        task = asyncio.create_task(brain.run("t"))
        for _ in range(200):
            await asyncio.sleep(0.01)
            if brain.executor.held.keys:
                break
        assert brain.executor.held.keys == ["shift"]
        task.cancel()
        await asyncio.gather(task, return_exceptions=True)

    asyncio.run(go())
    assert brain.executor.held.keys == []
    assert [(e.kind, e.key) for e in backend.posted][-1] == ("key_up", "shift")


def test_context_carries_held_modifiers_and_confirmed_commands():
    scripts = ["hold shift\nclick 5 5\n", 'release shift\ndone "ok"\n']
    brain, provider, backend, _ = make(scripts)
    result = asyncio.run(brain.run("select things"))
    assert result.status == "done" and result.turns == 2
    second_ctx = provider.calls[1]["messages"][1].content
    assert "Held modifiers: shift" in second_ctx
    # Held keys no longer need a confirmation: only sends, deletes, payments, credentials do.
    assert "click 5 5 (ok, simulated" in second_ctx and "would ask user" not in second_ctx
    assert "Mode: dry-run" in second_ctx
    assert brain.executor.held.describe() == "none"


def test_rejected_lines_feed_back_and_risky_commands_are_flagged():
    scripts = ["click 99999 1\n", 'type "pay now"\ndone "x"\n']
    decider = FakeDecider({"risk": 4})
    brain, provider, backend, _ = make(scripts, decider=decider)
    result = asyncio.run(brain.run("t"))
    ctx2 = provider.calls[1]["messages"][1].content
    assert "rejected 'click 99999 1'" in ctx2
    typed = [t for t in result.timings if t.command.startswith("type")][0]
    assert typed.extra["verdict"] == "confirm" and typed.extra["risk"] == 1.0
    assert "risk" in decider.calls[0]["questions"]


def test_live_mode_denies_unconfirmed_risky_action():
    brain, provider, backend, _ = make(['type "delete everything"\ndone "x"\n'], decider=FakeDecider({"risk": 4}))
    brain.cfg.dry_run = False
    brain.gate.live = True  # no confirm callback -> deny
    result = asyncio.run(brain.run("t"))
    assert backend.posted == []
    assert result.timings[0].extra["verdict"] == "deny"


def test_kill_switch_stops_run():
    brain, provider, backend, _ = make(["click 11 11\n" * 50], delay=0.01)

    async def go():
        async def kill():
            # Fire once the first click has landed, not after a wall-clock delay. On
            # Windows the event loop's clock ticks about every 15 ms and it runs any
            # timer due within one tick straight away, so the provider's 10 ms sleeps
            # never wait and the whole script streams out well before 0.05 s.
            while not backend.posted:
                await asyncio.sleep(0)
            brain.killswitch.trigger("test")

        asyncio.create_task(kill())
        return await brain.run("t")

    result = asyncio.run(go())
    assert result.status == "stopped"
    assert len(result.timings) < 50


def test_step_done_verification_and_timing_table():
    brain, provider, backend, decider = make(['done "finished"\n'])
    result = asyncio.run(brain.run("t"))
    assert result.summary == "finished"
    assert any("step_done" in c["questions"] for c in decider.calls)
    table = timing_table(result.timings)
    assert "obs" in table and "done" in table


def test_no_commands_produces_feedback():
    brain, provider, backend, _ = make(["I think I should click.\n", 'done "ok"\n'])
    asyncio.run(brain.run("t"))
    assert "no valid command lines" in provider.calls[1]["messages"][1].content


def test_note_and_task_commands_update_store():
    brain, provider, backend, _ = make(['note "the button is blue"\ntask add "second job"\ndone "ok"\n'])
    asyncio.run(brain.run("first job"))
    titles = [t.title for t in brain.tasks.list()]
    assert titles == ["first job", "second job"]
    assert brain.tasks.notes() == ["the button is blue"]


def test_done_with_low_step_done_is_unverified_in_dry_run():
    brain, provider, backend, _ = make(['done "searched"\n'], decider=FakeDecider({"risk": 0, "step_done": 0.0}))
    result = asyncio.run(brain.run("t"))
    assert result.status == "unverified" and result.verified_p == 0.0
    assert "step_done p=0.00" in result.error and "dry-run" in result.error
    assert len(provider.calls) == 1


def clicks(backend):
    return [e for e in backend.posted if e.kind == "mouse_down"]


def test_early_step_done_ends_task_before_the_next_turn_acts():
    # The model would click again; step_done already sees the task complete.
    scripts = ["click 10 10\n", 'click 20 20\ndone "x"\n']
    decider = FakeDecider({"risk": 0, "step_done": 0.9}, delay_s=0.05)
    brain, provider, backend, _ = make(scripts, decider=decider, app_response_timeout_s=0.05)
    brain.cfg.dry_run = False
    _screen_moves_after_each_action(brain)  # the click worked (public #1297: done needs a change)
    result = asyncio.run(brain.run("t"))
    assert result.status == "done" and result.verified_p == 0.9 and result.turns == 1
    assert "step_done" in result.summary
    # The second turn streamed (overlapped) but its click was held, then dropped.
    assert len(provider.calls) == 2
    assert len(clicks(backend)) == 1
    assert [t.command for t in result.timings] == ["click 10 10"]


def test_early_step_done_below_threshold_lets_the_turn_act():
    scripts = ["click 10 10\n", 'click 20 20\ndone "x"\n']
    decider = FakeDecider({"risk": 0, "step_done": 0.6}, delay_s=0.05)
    brain, provider, backend, _ = make(scripts, decider=decider, app_response_timeout_s=0.05)
    brain.cfg.dry_run = False
    _screen_moves_after_each_action(brain)  # a click that changes nothing is not done (public #624)
    result = asyncio.run(brain.run("t"))
    assert result.status == "done" and result.turns == 2 and result.summary == "x"
    assert len(clicks(backend)) == 2


def test_early_step_done_is_off_in_dry_run_and_when_disabled():
    scripts = ["click 10 10\n", 'done "x"\n']
    for dry, thr in ((True, 0.8), (False, None)):
        brain, provider, backend, decider = make(scripts, app_response_timeout_s=0.05, early_done_threshold=thr)
        brain.cfg.dry_run = dry
        _screen_moves_after_each_action(brain)
        result = asyncio.run(brain.run("t"))
        assert result.turns == 2 and result.summary == "x"


def test_small_changes_never_trigger_needs_replan():
    brain, *_ = make(['done "x"\n'])
    f = Frame(b"", 1000, 500, 0.0)
    f.meta["changed_rect"] = []
    assert brain._small_change(f)
    f.meta["changed_rect"] = [0, 0, 50, 50]
    assert brain._small_change(f)
    f.meta["changed_rect"] = [0, 0, 400, 300]
    assert not brain._small_change(f)
    del f.meta["changed_rect"]
    assert not brain._small_change(f)


def test_a_new_window_is_never_a_small_change():
    brain, *_ = make(['done "x"\n'])
    base = Frame(b"", 1000, 500, 0.0)
    base.meta["windows"] = 1
    f = Frame(b"", 1000, 500, 1.0)
    f.meta.update(changed_rect=[10, 10, 40, 20], windows=1)
    assert brain._small_change(f, base)
    f.meta["windows"] = 2  # a small dialog opened
    assert not brain._small_change(f, base)
    g = Frame(b"", 1000, 560, 1.0)  # the captured area grew
    g.meta.update(changed_rect=[10, 10, 40, 20], windows=1)
    assert not brain._small_change(g, base)


TARGET_WINDOW = [0, 100, 800, 600]  # the target app's window, frame px (1280 x 831)
NOTIFICATION = [900, 0, 380, 120]  # a banner top right: not a small change, not the target
IN_TARGET = [100, 200, 400, 300]  # a dialog inside the target window


class TargetBrain(Brain):
    """A brain whose client reports the target app's window and which app is in front."""

    windows: list | None = None
    front: str | None = "TextEdit"

    async def target_windows(self, frame):
        return self.windows

    def frontmost_app(self):
        return self.front


def replan_run(rect, *, windows=(TARGET_WINDOW,), front_after=None, front0="TextEdit", later=None):
    """One planner turn (two clicks and done, after a 0.6 s prefill) while
    another task keeps pushing changed frames whose changed rect is `rect`.
    `later`: from frame `i` on, `(i, rect, windows)` (an alert or prompt
    opens). The decider says the plan is stale whenever it is asked."""
    clock = SessionClock()
    ring = FrameRing()
    ring.push(Frame(b"\xff\xd8jpeg", 1280, 831, clock.now(), display=DISPLAY))
    backend = DryRunBackend()
    ks = KillSwitch()
    provider = FakeProvider(script='click 10 10\nclick 20 20\ndone "ok"\n', chunk=5, first_token_s=0.6)
    decider = FakeDecider({"risk": 0, "step_done": 0.9, "needs_replan": 0.95})
    brain = TargetBrain(
        provider=provider,
        decider=decider,
        ring=ring,
        executor=Executor(backend, clock, ks),
        gate=SafetyGate(decider),
        clock=clock,
        killswitch=ks,
        config=BrainConfig(max_turns=1, replan_check=True),
        printer=lambda msg: None,
    )
    brain.windows = list(windows) if windows is not None else None
    brain.front = front0

    async def go():
        async def churn():
            changed = rect
            for i in range(40):  # the clock, a notification, another app: a new changed frame every 50 ms
                await asyncio.sleep(0.05)
                if front_after is not None and i == 3:
                    brain.front = front_after
                if later is not None and i == later[0]:
                    changed, brain.windows = later[1], list(later[2])
                f = Frame(b"\xff\xd8jpeg", 1280, 831, clock.now(), display=DISPLAY)
                f.meta["changed_rect"] = list(changed)
                ring.push(f)

        pusher = asyncio.create_task(churn())
        try:
            return await brain.run("type a note")
        finally:
            pusher.cancel()

    result = asyncio.run(go())
    asked = sum("needs_replan" in c["questions"] for c in decider.calls)
    return result, backend, decider, asked


def test_changes_outside_the_target_window_never_stop_the_turn():
    result, backend, decider, asked = replan_run(NOTIFICATION)
    assert asked == 0
    assert result.status == "done" and result.commands == 3
    assert len(clicks(backend)) == 2


def test_a_change_inside_the_target_window_still_replans():
    result, backend, decider, asked = replan_run(IN_TARGET)
    assert asked >= 1
    assert result.status != "done" and len(clicks(backend)) == 0
    text = next(c["text"] for c in decider.calls if "needs_replan" in c["questions"])
    assert '"TextEdit"' in text and "notifications" in text
    assert "a dialog, alert or permission prompt over this app still counts" in text
    assert "other apps' windows" not in text


ALERT = [900, 300, 300, 160]  # an app-modal alert beside the main window, outside it
PROMPT = [820, 620, 440, 200]  # a system permission or password prompt (another process), outside the main window


def test_an_alert_outside_the_main_window_replans():
    # The alert's own window is reported only once it is open: the windows differ from the turn start.
    result, backend, decider, asked = replan_run(NOTIFICATION, later=(2, ALERT, [TARGET_WINDOW, ALERT]))
    assert asked >= 1 and len(clicks(backend)) == 0 and result.status != "done"


def test_a_system_prompt_replans():
    # A permission prompt drawn over the screen by another process: in the client's covers.
    result, backend, decider, asked = replan_run(NOTIFICATION, later=(2, PROMPT, [TARGET_WINDOW, PROMPT]))
    assert asked >= 1 and len(clicks(backend)) == 0


def test_a_dialog_right_after_a_notification_replans():
    # Notification frames are skipped, then a dialog opens well within 2 s: the
    # windows are asked for again, never taken from an earlier answer.
    result, backend, decider, asked = replan_run(NOTIFICATION, later=(5, ALERT, [TARGET_WINDOW, ALERT]))
    assert asked >= 1 and len(clicks(backend)) == 0


def test_a_change_inside_a_prompt_open_from_the_start_replans():
    result, backend, decider, asked = replan_run(PROMPT, windows=(TARGET_WINDOW, PROMPT))
    assert asked >= 1 and len(clicks(backend)) == 0


def test_an_app_switch_counts_when_the_front_app_was_unknown_at_the_start():
    result, backend, decider, asked = replan_run(NOTIFICATION, front0=None, front_after="Mail")
    assert asked >= 1 and len(clicks(backend)) == 0


def test_unknown_target_windows_keep_the_old_replan_check():
    # An older client without window rects: any large change is still asked about.
    result, backend, decider, asked = replan_run(NOTIFICATION, windows=None)
    assert asked >= 1 and len(clicks(backend)) == 0


def test_another_app_in_front_still_replans_in_drive_mode():
    result, backend, decider, asked = replan_run(NOTIFICATION, front_after="Mail")
    assert asked >= 1 and len(clicks(backend)) == 0
    text = next(c["text"] for c in decider.calls if "needs_replan" in c["questions"])
    assert "ignore other apps" not in text


def test_outside_target_needs_a_known_rect_and_the_same_windows():
    base = Frame(b"", 1280, 831, 0.0)
    base.meta["windows"] = 1
    f = Frame(b"", 1280, 831, 1.0)
    f.meta.update(changed_rect=NOTIFICATION, windows=1)
    assert Brain._outside_target(f, base, [TARGET_WINDOW])
    assert not Brain._outside_target(f, base, None)
    assert not Brain._outside_target(f, base, [])
    f.meta["changed_rect"] = [700, 50, 300, 100]  # overlaps the window's corner
    assert not Brain._outside_target(f, base, [TARGET_WINDOW])
    f.meta["changed_rect"] = NOTIFICATION
    f.meta["windows"] = 2  # the target app opened a window
    assert not Brain._outside_target(f, base, [TARGET_WINDOW])
    f.meta["windows"] = 1
    del f.meta["changed_rect"]
    assert not Brain._outside_target(f, base, [TARGET_WINDOW])


def test_done_with_low_step_done_keeps_going_in_live_mode():
    scripts = ['done "too early"\n', 'done "really done"\n']
    brain, provider, backend, _ = make(scripts, decider=FakeDecider({"risk": 0, "step_done": 0.1}), max_turns=2)
    brain.cfg.dry_run = False
    result = asyncio.run(brain.run("t"))
    assert len(provider.calls) == 2
    assert "not done yet" in provider.calls[1]["messages"][1].content
    assert result.status == "unverified" and "no turns left" in result.error


def test_step_done_timeout_does_not_report_success_or_repeat_an_action():
    class TimeoutDecider(FakeDecider):
        async def decide(self, questions, **kwargs):
            if questions[0].name == "step_done":
                raise TimeoutError("offline test")
            return await super().decide(questions, **kwargs)

    brain, provider, backend, _ = make(
        'click 10 10\ndone "selected"\n',
        decider=TimeoutDecider({"risk": 0}),
        dry_run=False,
        app_response_timeout_s=0.01,
    )
    _screen_moves_after_each_action(brain)  # the click selected the row
    result = asyncio.run(brain.run("select the row"))
    assert result.status == "unverified" and result.verified_p is None
    # The claim is kept aside; the summary says why it is not finished.
    assert result.claim == "selected" and "step_done" in result.error
    assert result.summary == "Not finished: the done check gave no answer"
    assert len(provider.calls) == 1 and len(clicks(backend)) == 1


def test_missing_step_done_probability_is_unverified():
    from freefall.decide.base import Answer

    class NoProbability(FakeDecider):
        async def decide(self, questions, **kwargs):
            return [Answer("step_done", "predicate")]

    brain, *_ = make('done "ready"\n', decider=NoProbability(), dry_run=False)
    result = asyncio.run(brain.run("check the label"))
    assert result.status == "unverified" and result.verified_p is None


def test_missing_verifier_preserves_dry_run_and_explicit_opt_out():
    for options in ({"dry_run": True}, {"dry_run": False, "verify_done": False}):
        brain, *_ = make('done "ready"\n', **options)
        brain.decider = None
        result = asyncio.run(brain.run("check the label"))
        assert result.status == "done" and result.verified_p is None


def test_a_question_to_the_user_ends_the_run_instead_of_asking_again():
    """#94: the prompt says "If you need the user, use say". A turn that only
    asks must hand over to the user, not start another turn on the same
    screen and ask the same question again until max_turns."""
    question = 'say "Should I search YouTube or Google?"\n'
    brain, provider, backend, _ = make(question, max_turns=6, dry_run=False, app_response_timeout_s=0.01)
    result = asyncio.run(brain.run("search for news"))
    assert result.status == "asked" and result.turns == 1
    assert result.summary == "Should I search YouTube or Google?"
    assert len(provider.calls) == 1


def test_saying_while_acting_or_waiting_is_not_a_question():
    # Narration with an action, or with a wait for the page, keeps the run going.
    for turn in ('say "Opening Chrome"\npress cmd+space\n', 'say "Waiting for the page"\nwait 100\n'):
        brain, provider, _, _ = make(
            [turn, 'done "ok"\n'], dry_run=False, app_response_timeout_s=0.01, early_done_threshold=None
        )
        result = asyncio.run(brain.run("open chrome"))
        assert result.status == "done" and result.turns == 2, turn


def test_saying_while_drawing_is_not_a_question():
    # A say with a drawing shows the user something; the run keeps going.
    brain, provider, _, _ = make(
        ['circle 40 18 12\nsay "This is the button"\n', 'done "ok"\n'],
        dry_run=False,
        app_response_timeout_s=0.01,
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("show me the button"))
    assert result.status == "done" and result.turns == 2


def test_a_question_after_some_work_still_hands_over():
    scripts = ["click 10 10\n", 'note "two results"\nsay "Which of the two results do you want?"\n']
    brain, provider, _, _ = make(
        scripts,
        decider=FakeDecider({"risk": 0, "step_done": 0.1}),
        max_turns=6,
        dry_run=False,
        app_response_timeout_s=0.01,
    )
    result = asyncio.run(brain.run("open the result"))
    assert result.status == "asked" and result.turns == 2 and len(provider.calls) == 2


def _live(script, decider=None, **cfg):
    return make(
        script,
        decider=decider or FakeDecider({"risk": 0, "step_done": 0.1}),
        dry_run=False,
        app_response_timeout_s=0.01,
        **{"max_turns": 6, **cfg},
    )


def _clicks(backend):
    return sum(e.kind == "mouse_down" for e in backend.posted)


def test_the_same_actions_three_turns_running_stop_the_run():
    """#95: a click that does nothing used to be posted every turn until max_turns."""
    brain, provider, backend, _ = _live("click 746 519\n")
    result = asyncio.run(brain.run("open the video"))
    assert result.status == "stuck" and result.turns == 3
    assert len(provider.calls) == 3 and _clicks(backend) == 2  # the third copy never ran
    assert "click 746 519" in result.error
    # The model was told before its third turn.
    assert "exactly the same actions as last turn: click 746 519" in provider.calls[2]["messages"][1].content


def test_doing_something_different_after_the_warning_continues():
    scripts = ["click 746 519\n", "click 746 519\n", "click 100 200\n", 'done "opened"\n']
    brain, provider, backend, _ = _live(
        scripts, decider=FakeDecider({"risk": 0, "step_done": 0.9}), early_done_threshold=None
    )
    _screen_moves_after_each_action(brain, only={"click 100 200"})  # the different click worked
    result = asyncio.run(brain.run("open the video"))
    assert result.status == "done" and result.turns == 4 and _clicks(backend) == 3


def test_a_repeated_line_is_skipped_but_the_rest_of_the_turn_runs():
    scripts = ["click 746 519\n", "click 746 519\n", 'click 746 519\ntype "cats"\n', 'done "searched"\n']
    brain, provider, backend, _ = _live(
        scripts, decider=FakeDecider({"risk": 0, "step_done": 0.9}), early_done_threshold=None
    )
    _screen_moves_after_each_action(brain, only={'type "cats"'})  # the typing showed up
    result = asyncio.run(brain.run("search cats"))
    assert result.status == "done" and _clicks(backend) == 2
    assert any(e.kind == "unicode" for e in backend.posted)
    assert "click 746 519 (skipped: the same action already ran" in provider.calls[3]["messages"][1].content


def _screen_moves_after_each_action(brain, only=None, verbs=None):
    """Every action (or only the lines in `only` or the verbs in `verbs`)
    changes the screen. Returns the commands run."""
    calls = []
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        calls.append(cmd.raw)
        if (only is not None and cmd.raw not in only) or (verbs is not None and cmd.verb not in verbs):
            return res
        # The screen moved: a new, changed frame arrives after each action. It
        # reuses the last frame's time, as a coarse clock (Windows) can: the
        # guard must not depend on timestamps to see the change.
        brain.ring.push(
            Frame(b"\xff\xd8moved" + bytes([brain.ring.seq]), 1280, 831, brain.ring.newest().t, display=DISPLAY)
        )
        return res

    brain.executor.execute = execute
    return calls


def test_scrolling_that_moves_the_screen_is_not_stuck():
    brain, provider, backend, _ = _live("scroll 640 400 0 500\n", max_turns=5)
    _screen_moves_after_each_action(brain)
    result = asyncio.run(brain.run("find the pricing table"))
    assert result.status == "max_turns" and result.turns == 5


def test_the_same_click_that_keeps_changing_the_screen_is_not_stuck():
    """A wizard's Next button sits in the same place on every page: clicking it
    again is progress as long as each click changes the screen."""
    brain, provider, backend, _ = _live("click 900 700\n", max_turns=5)
    _screen_moves_after_each_action(brain)
    result = asyncio.run(brain.run("finish the setup wizard"))
    assert result.status == "max_turns" and result.turns == 5 and _clicks(backend) == 5
    assert not any("exactly the same actions" in c["messages"][1].content for c in provider.calls)


def test_the_same_click_stops_once_the_screen_stops_changing():
    """The wizard's last page: Next no longer changes anything, so the
    following repeats count and the run ends as stuck."""
    brain, provider, backend, _ = _live("click 900 700\n", max_turns=8)
    run = brain.executor.execute
    pages = iter(range(2))  # the first two clicks turn a page, later ones do nothing

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        if next(pages, None) is not None:
            brain.ring.push(
                Frame(b"\xff\xd8page" + bytes([brain.ring.seq]), 1280, 831, brain.ring.newest().t, display=DISPLAY)
            )
        return res

    brain.executor.execute = execute
    result = asyncio.run(brain.run("finish the setup wizard"))
    # Clicks 1-2 turn pages, click 3 changes nothing (warned), the 4th copy is skipped.
    assert result.status == "stuck" and result.turns == 4 and _clicks(backend) == 3
    assert "exactly the same actions as last turn: click 900 700" in provider.calls[3]["messages"][1].content
    assert not any("exactly the same actions" in c["messages"][1].content for c in provider.calls[:3])


def test_scrolling_that_changes_nothing_is_stuck():
    brain, provider, backend, _ = _live("scroll 640 400 0 500\n")
    result = asyncio.run(brain.run("find the pricing table"))
    assert result.status == "stuck" and result.turns == 3


def test_press_return_with_no_screen_change_gives_actionable_feedback():
    brain, provider, _, _ = make(
        ["press return\n", 'done "clicked submit"\n'],
        dry_run=False,
        app_response_timeout_s=0.01,
        early_done_threshold=None,
    )
    brain.gate.confirmations = False
    result = asyncio.run(brain.run("submit the search form"))
    # Nothing changed after the Return, so done alone never passes (public #1297).
    assert result.status == "no_effect" and len(provider.calls) == 3
    assert "press return changed nothing on screen" in result.error
    assert "No visible screen change after press return" in provider.calls[1]["messages"][1].content
    assert "Submit button" in provider.calls[1]["messages"][1].content


def test_no_change_feedback_sends_no_extra_frames():
    """Public #624: the no-change note is text only; each turn still sends the
    model one screenshot, as on a turn whose action changed the screen."""
    brain, provider, _, decider = _live(
        ["click 746 519\n", "click 100 200\n", 'done "opened"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    seq0 = brain.ring.newest().seq
    result = asyncio.run(brain.run("open the video"))
    # Neither click changed the screen: done is refused twice, not taken (public #1297).
    assert result.status == "no_effect" and len(provider.calls) == 4
    assert "No visible screen change after click 746 519" in provider.calls[1]["messages"][1].content
    assert "No visible screen change after click 100 200" in provider.calls[2]["messages"][1].content
    assert [c["images"] for c in provider.calls] == [1, 1, 1, 1]
    assert brain.ring.newest().seq == seq0  # nothing captured or synthesized beyond the one frame


def test_an_action_that_changes_nothing_does_not_finish_the_run():
    """Public #624: `click; done` in one turn where the click changed nothing
    is not done. The model is told and gets another turn. Public #1297: a
    done with no action after it is refused too while the screen has not
    changed since, even with a verifier that says done, and the second
    refusal ends the task as not done, with the line that changed nothing."""
    brain, provider, backend, _ = _live(
        ['click 746 519\ndone "submitted"\n', 'done "already submitted"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("submit the form"))
    assert len(provider.calls) == 2, result
    assert "No visible screen change after click 746 519" in provider.calls[1]["messages"][1].content
    assert result.status == "no_effect" and result.claim == "already submitted"
    assert result.summary.startswith("Not finished: click 746 519 changed nothing on screen")
    assert "click 746 519 changed nothing on screen" in result.error


def test_an_action_that_changes_nothing_does_not_finish_an_unverified_run():
    brain, provider, _, _ = _live(
        ['click 746 519\ndone "submitted"\n', "click 100 200\n"],
        early_done_threshold=None,
        verify_done=False,
        max_turns=2,
    )
    result = asyncio.run(brain.run("submit the form"))
    assert result.status != "done", result
    assert len(provider.calls) == 2


def test_a_change_stamped_with_the_dispatch_time_still_counts_as_a_change():
    """A coarse clock (Windows) can give the frame that shows the click's effect
    the same time as the click: that is a change, not a no-op."""
    brain, provider, _, _ = _live(
        ['click 746 519\ndone "submitted"\n'], decider=FakeDecider({"risk": 0, "step_done": 0.9})
    )
    _screen_moves_after_each_action(brain)
    result = asyncio.run(brain.run("submit the form"))
    assert result.status == "done" and result.turns == 1 and len(provider.calls) == 1


def test_an_unconfirmed_type_is_not_retyped_blindly():
    """#259: a client that cannot tell whether `type "msg\\n"` sent (an empty
    chat box before and after) reports it unconfirmed. The line is neither ok
    nor failed: the next turn sees it as unconfirmed with the instruction not
    to repeat it, the run is not stopped, and nothing is typed again unless
    the model decides it clearly did not go through."""
    brain, provider, backend, _ = _live(['type "msg\\n"\n', 'done "sent"\n'])
    execute = brain.executor.execute

    async def unconfirmed(cmd, frame):
        res = await execute(cmd, frame)
        if cmd.verb == "type":
            res.unconfirmed = True
        return res

    brain.executor.execute = unconfirmed
    result = asyncio.run(brain.run("send msg"))
    typed = result.timings[0]
    assert typed.command == 'type "msg\\n"' and not typed.extra.get("error")
    second_ctx = provider.calls[1]["messages"][1].content
    assert 'type "msg\\n" (unconfirmed: it may already have gone through; do not repeat it' in second_ctx
    assert 'type "msg\\n" (ok)' not in second_ctx
    assert [t.command for t in result.timings].count('type "msg\\n"') == 1


def test_session_brain_target_windows_come_from_a_fresh_ax_query():
    from types import SimpleNamespace

    from freefall.server.dispatch import SessionBrain

    def brain_with(caps, reply):
        s = SimpleNamespace(capabilities=caps, queries=0)

        async def window_query():
            s.queries += 1
            return reply

        s.window_query = window_query
        return SimpleNamespace(executor=SimpleNamespace(s=s)), s

    frame = Frame(b"", 1280, 831, 0.0)
    full = {"windows": [TARGET_WINDOW], "covers": [TARGET_WINDOW, ALERT, [0, 0, 0, 5], "x"], "frame": [1280, 831]}
    b, s = brain_with({"ax.query"}, full)
    assert asyncio.run(SessionBrain.target_windows(b, frame)) == [TARGET_WINDOW, ALERT]
    assert asyncio.run(SessionBrain.target_windows(b, frame)) == [TARGET_WINDOW, ALERT]
    assert s.queries == 2  # asked again, never cached
    b, s = brain_with(set(), full)  # a client without ax.query is never asked
    assert asyncio.run(SessionBrain.target_windows(b, frame)) is None and s.queries == 0
    b, s = brain_with({"ax.query"}, None)  # no reply
    assert asyncio.run(SessionBrain.target_windows(b, frame)) is None
    # Only normal-layer windows (an older client): alerts and prompts are missing, so unknown.
    b, s = brain_with({"ax.query"}, {"windows": [TARGET_WINDOW], "frame": [1280, 831]})
    assert asyncio.run(SessionBrain.target_windows(b, frame)) is None
    b, s = brain_with({"ax.query"}, {**full, "frame": [1000, 600]})  # rects for another frame size
    assert asyncio.run(SessionBrain.target_windows(b, frame)) is None


def test_window_query_asks_for_windows_only_with_a_short_timeout():
    from freefall.server.session import Session

    sent = []

    class S:
        ax_windows: list = []
        ax_frame = None
        frame_guard = None

        async def request(self, key, kind, timeout, **data):
            sent.append((kind, timeout, data))
            return {"query_id": key, "windows": [TARGET_WINDOW], "covers": [TARGET_WINDOW], "frame": [1280, 831]}

    s = S()
    reply = asyncio.run(Session.window_query(s))
    assert reply["covers"] == [TARGET_WINDOW] and s.ax_windows == [TARGET_WINDOW] and s.ax_frame == [1280, 831]
    kind, timeout, data = sent[0]
    assert kind == "ax.query" and data["windows_only"] is True and timeout <= 0.5


def test_paging_keys_with_no_screen_change_give_actionable_feedback():
    """#1663: a bare Page Up/Down/Home/End that did not move the page is told
    so on the next turn, including key aliases normalized by the parser."""
    for key in ("pageup", "pagedown", "home", "end", "pgup"):
        brain, provider, _, _ = _live(
            [f"press {key}\n", 'done "stopped"\n'],
            decider=FakeDecider({"risk": 0, "step_done": 0.9}),
            early_done_threshold=None,
        )
        result = asyncio.run(brain.run("page the current tab"))
        # Nothing changed and done alone never passes (public #1297).
        assert result.status == "no_effect" and len(provider.calls) == 3, key
        assert f"press {key} changed nothing on screen" in result.error, key
        told = provider.calls[1]["messages"][1].content
        assert f"No visible screen change after press {key}" in told, key
        assert "focusing the pane first, or stop and tell the user" in told, key


def test_paging_key_and_done_with_no_change_does_not_finish_the_run():
    """#1663: `press pageup; done` where nothing moved is not done, the model
    is told, and a second done with no change ends the task as not done
    (public #1297)."""
    brain, provider, _, _ = _live(
        ['press pageup\ndone "paged up"\n', 'done "already at the top"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("page up in the current tab"))
    assert len(provider.calls) == 2, result
    told = provider.calls[1]["messages"][1].content
    assert "No visible screen change after press pageup" in told
    assert "You wrote done, but press pageup changed nothing on screen" in told
    assert result.status == "no_effect" and result.claim == "already at the top"
    assert result.summary.startswith("Not finished: press pageup changed nothing on screen")
    assert "press pageup changed nothing on screen" in result.error


def test_paging_key_that_moves_the_screen_can_finish_on_the_same_turn():
    brain, provider, _, _ = _live(
        ['press pageup\ndone "paged up"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    calls = _screen_moves_after_each_action(brain, verbs={"press"})
    result = asyncio.run(brain.run("page up in the current tab"))
    assert result.status == "done" and result.turns == 1 and len(provider.calls) == 1
    assert result.summary == "paged up"
    assert calls == ["press pageup", 'done "paged up"']


def test_scroll_with_no_screen_change_gives_actionable_feedback():
    brain, provider, _, _ = _live(
        ["scroll 640 400 0 500\n", 'done "stopped"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("scroll to the pricing table"))
    # Nothing changed and done alone never passes (public #1297).
    assert result.status == "no_effect" and len(provider.calls) == 3
    assert "scroll 640 400 0 500 changed nothing on screen" in result.error
    told = provider.calls[1]["messages"][1].content
    assert "No visible screen change after scroll 640 400 0 500" in told
    assert "pointer may not be over the scrollable area" in told


def test_scroll_and_done_with_no_screen_change_does_not_finish_the_run():
    """#1663: `scroll; done` where nothing moved is refused like a click."""
    brain, provider, _, _ = _live(
        ['scroll 640 400 0 500\ndone "scrolled down"\n', 'done "already at the bottom"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("scroll down to the pricing table"))
    assert len(provider.calls) == 2, result
    told = provider.calls[1]["messages"][1].content
    assert "No visible screen change after scroll 640 400 0 500" in told
    assert "You wrote done, but scroll 640 400 0 500 changed nothing on screen" in told
    assert result.status == "no_effect" and result.claim == "already at the bottom"
    assert result.summary.startswith("Not finished: scroll 640 400 0 500 changed nothing on screen")
    assert "scroll 640 400 0 500 changed nothing on screen" in result.error


def test_scroll_that_moves_the_screen_can_finish_on_the_same_turn():
    brain, provider, _, _ = _live(
        ['scroll 640 400 0 500\ndone "scrolled"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    calls = _screen_moves_after_each_action(brain, verbs={"scroll"})
    result = asyncio.run(brain.run("scroll to the pricing table"))
    assert result.status == "done" and result.turns == 1 and len(provider.calls) == 1
    assert result.summary == "scrolled"
    assert not any("No visible screen change" in f for f in brain.feedback)
    assert calls == ["scroll 640 400 0 500", 'done "scrolled"']


def test_paging_then_a_screen_moving_action_has_no_paging_note():
    """#1663: only the last action of the turn is judged; a paging key before
    another action that moves the screen is not reported as a no-op."""
    brain, provider, _, _ = _live(
        ['press pageup\nclick 100 200\ndone "opened"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    calls = _screen_moves_after_each_action(brain, verbs={"click"})
    result = asyncio.run(brain.run("page up then open the result"))
    assert result.status == "done" and result.turns == 1 and len(provider.calls) == 1
    assert result.summary == "opened"
    assert not any("No visible screen change" in f for f in brain.feedback)
    assert calls == ["press pageup", "click 100 200", 'done "opened"']


def test_paging_after_a_screen_moving_action_is_reported_as_no_change():
    """#1663: _last_mutating_cmd tracks the LAST action of the turn: a click
    that moved the screen does not excuse a following still paging key."""
    brain, provider, _, _ = _live(
        ['click 200 200\npress pageup\ndone "opened"\n', 'done "already at the top"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    calls = _screen_moves_after_each_action(brain, verbs={"click"})
    result = asyncio.run(brain.run("open the result at the top"))
    assert calls == ["click 200 200", "press pageup", 'done "opened"', 'done "already at the top"']
    assert len(provider.calls) == 2, result
    told = provider.calls[1]["messages"][1].content
    assert "No visible screen change after press pageup" in told
    assert "You wrote done, but press pageup changed nothing on screen" in told
    assert result.status == "no_effect" and result.claim == "already at the top"
    assert result.summary.startswith("Not finished: press pageup changed nothing on screen")
    assert "press pageup changed nothing on screen" in result.error


def test_no_change_done_refusal_is_not_overtaken_by_early_done():
    """#1663: the production default early_done_threshold must not finish on
    the next turn after a no-change done refusal before the planner acts."""
    for action in ("press pageup", "scroll 640 400 0 500"):
        brain, provider, _, _ = _live(
            [f'{action}\ndone "moved"\n', 'done "already there"\n'],
            decider=FakeDecider({"risk": 0, "step_done": 0.9}),
            early_done_threshold=0.8,
        )
        result = asyncio.run(brain.run("move the current view"))
        # The second done with no change ends the task as not done (#1297).
        assert result.status == "no_effect" and result.turns == 2 and result.claim == "already there", action
        assert len(provider.calls) == 2, action
        assert f"{action} changed nothing on screen" in result.error, action
        assert "step_done" not in result.summary, action
        told = provider.calls[1]["messages"][1].content
        assert f"No visible screen change after {action}" in told, action


def test_rejected_typing_batch_does_not_leave_a_paging_key_pending_for_bare_done():
    """#1663/#1313: done refused after a repeated typing batch clears the
    pending last mutation, so the next bare done is not judged against the
    batch's stale `press home`."""
    brain, provider, _, _ = _live(
        ['type "hello"\npress home\n', 'type "hello"\npress home\ndone "typed"\n', 'done "typed hello"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.95}),
        early_done_threshold=None,
    )
    calls = _screen_moves_after_each_action(brain, verbs={"type"})
    result = asyncio.run(brain.run("replace the note with hello"))
    # The bare done is checked against the screen once, then accepted.
    assert result.status == "done" and result.turns == 4 and result.summary == "typed hello"
    assert len(provider.calls) == 4
    assert "done after typing exactly the same text" in provider.calls[2]["messages"][1].content
    assert not any("No visible screen change after press home" in c["messages"][1].content for c in provider.calls[2:])
    assert calls == [
        'type "hello"',
        "press home",
        'type "hello"',
        "press home",
        'done "typed"',
        'done "typed hello"',
        'done "typed hello"',
    ]


def test_repeated_typing_keeps_pending_ineffective_click_evidence_for_done():
    """#1313/#1663: refused repeated typing must keep the pending click
    evidence, so a done after it still ends no_effect, not done."""
    brain, provider, _, _ = _live(
        [
            'type "hello"\nclick 100 200\n',
            'type "hello"\nclick 100 200\ndone "completed"\n',
            'done "completed"\n',
        ],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    _screen_moves_after_each_action(brain, verbs={"type"})
    result = asyncio.run(brain.run("type hello and click"))
    assert result.status == "no_effect"
    assert "click 100 200 changed nothing on screen" in result.error
    assert len(provider.calls) == 4


def test_repeated_type_with_unchanged_frame_cannot_finish_as_done():
    """#1313/#1663: a repeated type whose frame did not change keeps its
    pending no-change check, so a done after it ends no_effect, not done."""
    brain, provider, _, _ = _live(
        ['type "hello"\n', 'type "hello"\ndone "completed"\n', 'done "completed"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    run = brain.executor.execute
    first = True

    async def execute(cmd, frame):
        nonlocal first
        res = await run(cmd, frame)
        if cmd.verb == "type":
            brain.ring.push(Frame(frame.jpeg, 1280, 831, brain.clock.now(), display=DISPLAY, changed=first, diff=0.0))
            first = False
        return res

    brain.executor.execute = execute
    result = asyncio.run(brain.run("type hello"))
    assert result.status == "no_effect"
    assert "type [redacted] changed nothing on screen" in result.error
    assert len(provider.calls) == 4


def test_modified_paging_chords_are_not_treated_as_bare_paging_keys():
    for chord in ("ctrl+pageup", "pageup+ctrl", "cmd+home"):
        brain, provider, backend, _ = _live(
            [f"press {chord}\n", 'done "switched"\n'],
            decider=FakeDecider({"risk": 0, "step_done": 0.9}),
            early_done_threshold=None,
        )
        result = asyncio.run(brain.run("run the shortcut"))
        assert result.status == "done" and len(provider.calls) == 2, chord
        told = provider.calls[1]["messages"][1].content
        assert "No visible screen change" not in told, chord
        assert any(e.kind == "key_down" for e in backend.posted), chord


def test_paging_key_under_held_modifier_is_not_treated_as_bare_paging_key():
    """Holding a modifier turns a bare `press pageup` into a chord, even if
    the modifier is released on the same turn before `_settle` runs."""
    brain, provider, backend, _ = _live(
        ["hold cmd\npress pageup\nrelease cmd\n", 'done "switched"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    result = asyncio.run(brain.run("run the held shortcut"))
    assert result.status == "done" and len(provider.calls) == 2
    assert "No visible screen change" not in provider.calls[1]["messages"][1].content
    assert [(e.kind, e.key) for e in backend.posted if e.kind in ("key_down", "key_up")] == [
        ("key_down", "cmd"),
        ("key_down", "pageup"),
        ("key_up", "pageup"),
        ("key_up", "cmd"),
    ]


def test_paging_key_is_modified_when_held_at_dispatch_and_released_before_ack():
    """#1663: the held-key snapshot is taken before awaiting the client, so a
    release reported before the acknowledgement stays a modified chord."""
    brain, provider, _, _ = _live(
        ["press pageup\n", 'done "switched"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    brain.gate.held.add("shift")
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        if cmd.verb == "press":
            brain.gate.held.discard("shift")
        return res

    brain.executor.execute = execute
    result = asyncio.run(brain.run("run the held shortcut"))
    assert result.status == "done" and len(provider.calls) == 2
    assert "No visible screen change" not in provider.calls[1]["messages"][1].content


def test_paging_key_is_bare_when_modifier_is_reported_only_before_ack():
    """#1663: a modifier reported down after dispatch but before the
    acknowledgement does not turn the bare paging key into a chord."""
    brain, provider, _, _ = _live(
        ["press pageup\n", 'done "switched"\n'],
        decider=FakeDecider({"risk": 0, "step_done": 0.9}),
        early_done_threshold=None,
    )
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        if cmd.verb == "press":
            brain.gate.held.add("shift")
        return res

    brain.executor.execute = execute
    result = asyncio.run(brain.run("page the tab"))
    assert result.status == "no_effect"
    told = provider.calls[1]["messages"][1].content
    assert "No visible screen change after press pageup" in told


def test_held_modifier_arriving_during_start_hold_suppresses_no_change():
    """#1663: modifiers held right before execute() count even if they arrive
    during _hold_for_start()."""
    brain, provider, _, _ = _live(['press pageup\ndone "selected"\n'], early_done_threshold=None, verify_done=False)

    async def hold_for_start(cmd):
        if cmd.verb == "press":
            brain.gate.held.add("shift")

    brain._hold_for_start = hold_for_start
    result = asyncio.run(brain.run("select up"))
    assert result.status == "done" and result.turns == 1 and result.summary == "selected"
    assert len(provider.calls) == 1


def test_paging_or_scroll_then_a_table_only_click_lets_the_verifier_decide():
    """#3394/#1663: a later click whose only effect is in the element table
    clears the earlier paging/scroll no-op and normal verification runs."""
    label = dict(n=4, role="AXStaticText", value="No search yet", id="result-label", x=700, y=500, w=100, h=40)
    send_btn = dict(n=5, role="AXButton", title="Send", id="send-button", x=700, y=600, w=80, h=30)
    for action in ("press pageup", "scroll 640 400 0 500"):
        decider = FakeDecider({"risk": 0, "step_done": 0.9})
        brain, provider, _, _ = _live(
            [f"{action}\n", 'click 746 519\ndone "opened"\n'],
            decider=decider,
            early_done_threshold=None,
        )
        brain.elements = ElementStore()
        brain.elements.receive(dict(table="t1", frame_seq=1, frame=[1280, 831], elements=[dict(label), dict(send_btn)]))
        run = brain.executor.execute

        async def execute(cmd, frame, *, _run=run, _brain=brain):
            res = await _run(cmd, frame)
            if cmd.verb == "click":
                _brain.ring.push(Frame(frame.jpeg, 1280, 831, _brain.clock.now(), display=DISPLAY, changed=False))
                seq = _brain.ring.seq
                _brain.elements.receive(
                    dict(
                        table="t2",
                        frame_seq=seq,
                        frame=[1280, 831],
                        elements=[dict(label, value="3 results"), dict(send_btn)],
                    )
                )
            return res

        brain.executor.execute = execute
        result = asyncio.run(brain.run("open the result"))
        assert result.status == "done" and result.summary == "opened", action
        assert len(provider.calls) == 2, action
        assert any("step_done" in c["questions"] for c in decider.calls), action


def _hold_frames_after(brain, verbs):
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        if cmd.verb in verbs:
            brain.frames_held = lambda: ("Private mode window minimized", brain.clock.now())
        return res

    brain.executor.execute = execute


def test_paging_or_scroll_with_frames_held_is_unknown_not_no_change():
    """#1663/#3401: while the client holds frames (a minimized Private-mode
    window), a page key or scroll with no picture is unknown, never refused
    as a no-change action."""
    for action in ("press pageup", "scroll 640 400 0 500"):
        brain, provider, _, _ = _live(
            [f'{action}\ndone "moved"\n'],
            decider=FakeDecider({"risk": 0, "step_done": 0.9}),
            early_done_threshold=None,
            verify_done=False,
        )
        _hold_frames_after(brain, {"press", "scroll"})
        result = asyncio.run(brain.run("move the current view"))
        assert result.status == "done" and result.turns == 1 and result.summary == "moved", action
        assert len(provider.calls) == 1, action
        assert any(
            f"The app stopped sending the screen after {action} (Private mode window minimized)" in f
            for f in brain.feedback
        ), action
        assert not any("No visible screen change" in f for f in brain.feedback), action


def _background_no_effect(monkeypatch, turns, unchanged_after=()):
    """A Background planner task whose lines are all acknowledged as posted
    to the app's process (pid-events). An unchanged frame follows each verb
    in `unchanged_after`. Returns the SessionBrain, the Drive ask if one was
    sent, and every command dispatched to the app."""
    from brain_host import as_brain_host
    from freefall.server.session import HEADER
    from test_drive_ask import ASKS, ack, consent, planner, started
    from test_server import client, frame, send

    as_brain_host(monkeypatch, "macos")
    planner(monkeypatch, turns, [])
    sent = []
    seq = 17

    async def run():
        nonlocal seq
        async with client("background", **ASKS) as (ws, s):
            s.cfg.app_response_timeout_s = 0.3
            w = started(s, ws)
            await consent(ws)
            await send(ws, "input.text.append", text="move the view")
            while True:
                event = await w.until_any(
                    "computer.commands", "confirm.request", "drive.request", "task.updated", timeout=6
                )
                if event["type"] == "confirm.request":
                    await send(ws, "confirm.reply", confirm_id=event["data"]["confirm_id"], approved=True)
                    continue
                if event["type"] == "drive.request":
                    return s.planning, event["data"], sent
                if event["type"] == "task.updated" and event["data"].get("state") in ("done", "stopped"):
                    return s.last_planned[1], None, sent
                if event["type"] == "computer.commands":
                    for cmd in event["data"]["cmds"]:
                        # `done` lines also go out over computer.commands; sent
                        # tracks the app input lines the client was asked to post.
                        verb = cmd["line"].split()[0]
                        if verb != "done":
                            sent.append(cmd)
                        await ack(ws, cmd, observed=dict(via="pid-events"))
                        if verb in unchanged_after:
                            seq += 1
                            raw = frame(seq)
                            await ws.send(HEADER.pack(1, 2.0, seq) + raw[HEADER.size :])
                            await send(ws, "media.frame.meta", seq=seq, display=7, captured=2.0)

    return asyncio.run(run())


@pytest.mark.usefixtures("unnamed_points_run")
def test_paging_and_scroll_with_no_change_never_ask_for_drive(monkeypatch):
    """#1663: paging keys and scroll report a no-change turn, but the
    Background Drive ask stays off for them; other no-change lines keep their
    eligibility (SessionBrain._settle)."""
    for action in ("press pageup", "scroll 64 48 0 500"):
        brain, ask, sent = _background_no_effect(monkeypatch, [[action], [action], ['done "stopped"']])
        assert ask is None and brain._no_effect_posts == 0 and len(sent) == 2, action

    brain, ask, sent = _background_no_effect(
        monkeypatch, [["click 40 40"], ["click 80 80"], ["click 90 60"], ['done "stopped"']]
    )
    assert ask is not None and ask["reason"] == "pointer" and brain._no_effect_posts == 2 and len(sent) >= 2


@pytest.mark.usefixtures("unnamed_points_run")
def test_background_type_and_click_no_change_still_ask_for_drive(monkeypatch):
    """#1663: Background typing that showed no change followed by an
    ineffective click still counts toward the Drive ask, as on main."""
    brain, ask, sent = _background_no_effect(
        monkeypatch,
        [['type "hello"'], ["click 40 40"], ['done "stopped"']],
        unchanged_after={"type"},
    )
    assert ask is not None and ask["reason"] == "pointer"
    assert brain._no_effect_posts == 2
    assert [c["line"] for c in sent] == ['type "hello"', "click 40 40"]
