"""Same-session handoff tests. Synthetic pixels, model events and audio only."""

import asyncio
from dataclasses import replace

import pytest
from test_gaze_continuity import answered_left, right
from test_gaze_dialogue import (
    QUIET,
    SOUND,
    LiveEvent,
    audio,
    dialogue,
    end_job,
    model,
    put,
    review_events,
    review_switch,
    session,
    talk,
    until,
)

from freefall.live.gaze import Look
from freefall.live.gaze_dialogue import INSTRUCTIONS
from freefall.live.gaze_elements import choose
from freefall.types import Frame


def test_product_capability_is_distinct_from_a_missed_observation():
    assert "视线辅助已开启" in INSTRUCTIONS and "你看不到屏幕。" not in INSTRUCTIONS
    assert "由本机说出" not in INSTRUCTIONS


def test_only_nearby_unambiguous_word_can_recenter_a_lagging_ring():
    frame = Frame(b"", 1200, 800, 1)
    p = Look(frame, 1, 0.35, 0.31, 0.125, 200, raw=(0.386, 0.355))
    word = ("word", 0.34, 0.385, 0.10, 0.044)
    result = choose(p, [word], "word")
    assert result.box == word and result.point == pytest.approx((0.39, 0.407))
    assert choose(p, [word], "line").box is None
    assert choose(replace(p, raw=(0.82, 0.7)), [word], "word").box is None
    assert choose(p, [("word", 0.34, 0.44, 0.10, 0.04)], "word").box is None
    assert choose(p, [word, ("word", 0.28, 0.385, 0.055, 0.044)], "word").reason == "pick_horizontal"


async def two_words(a, s):
    d = a.dual
    await put(s, 11, 1, None)
    d.receive(dict(at=1.02, seq=11, x=0.5, y=0.45, radius=0.1, screen_long=800, raw_x=0.5, raw_y=0.45, evidence=True))
    boxes = [dict(unit="word", x=0.48, y=y, w=0.04, h=0.04) for y in (0.4, 0.46)]
    d.receive(dict(seq=11, elements=boxes))
    d.accept_audio(1.04, SOUND)
    await put(s, 12, 1.12, None)
    await talk(a, "怎么读")
    await a._on_event(model("怎么读", unit="word"))
    await end_job(a)
    assert not d.vision.called
    assert a.backend.send_tool_result.await_args.args[2]["clarification"] == "pick_vertical"


@pytest.mark.parametrize("middle", ["blip", "other_topic", "page_changed", "expired", "no_eyes"])
def test_next_meaningful_turn_owns_a_spatial_choice(middle):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await two_words(a, s)
            await a._on_event(LiveEvent("turn_complete"))
            if middle == "other_topic":
                d.accept_audio(5, SOUND)
                await talk(a, "你好")
                await a._on_event(LiveEvent("audio_out", audio=b"hello"))
                await a._on_event(LiveEvent("turn_complete"))
            else:
                for i in range(11):
                    d.accept_audio(5 + i * 0.04, SOUND if not i else QUIET)
            if middle == "page_changed":
                d.timeline.changes.append((13, 5, (0, 0, 800, 480)))
            at = 11 if middle == "expired" else 7
            await put(s, 14, at, None if middle == "no_eyes" else 0.22)
            d.accept_audio(at + 0.04, SOUND)
            await talk(a, "下面这个")
            await a._on_event(model("下面这个", "choose_lower", "word", cid="next"))
            await end_job(a)
            assert d.vision.await_count == int(middle in ("blip", "no_eyes"))
            if d.vision.called:
                sent = next(e["pictures"][0] for e in review_events(s) if e.get("pictures"))
                assert sent["seq"] == 11 and sent["y"] > 0.45
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_one_voice_for_choices_silent_for_technical_failures():
    async def run():
        s = session()
        a = await dialogue(s)
        try:
            await two_words(a, s)
            await a._on_event(LiveEvent("transcript_out", text="上面还是下面？"))
            await a._on_event(LiveEvent("audio_out", audio=b"live question"))
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0)
            assert audio(s)[-1].endswith(b"live question")
            assert any(
                e.get("reply") == "上面还是下面？" and e["stage"] == "clarification_reply" for e in review_events(s)
            )
            await put(s, 15, 3, None)
            a.dual.accept_audio(3.04, SOUND)
            await talk(a, "读下这一行")
            await a._on_event(model("读下这一行", unit="line", cid="gap"))
            await end_job(a)
            await a._on_event(LiveEvent("audio_out", audio=b"should not speak"))
            assert len(audio(s)) == 1 and not a.dual.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("record", [True, False])
def test_capability_chat_is_immediate_and_only_audited_by_opt_in(record):
    async def run():
        s = session()
        a = await dialogue(s)
        try:
            if not record:
                await review_switch(s, 0)
            await put(s, 10, 1, 0.7)
            a.dual.accept_audio(1.04, SOUND)
            q = "你支持视线追踪吗"
            await talk(a, q, False)
            await a._on_event(LiveEvent("audio_out", audio=b"yes"))
            assert audio(s)[-1].endswith(b"yes")
            await a._on_event(LiveEvent("transcript_out", text="支持"))
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0)
            assert not a.backend.send_text.called and not a.dual.vision.called
            assert any(e.get("question") == q and e.get("reply") == "支持" for e in review_events(s)) == record
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_late_quiet_switch_gets_one_semantic_recheck_within_upload_limit(monkeypatch):
    from freefall.live import gaze_dual

    monkeypatch.setattr(gaze_dual, "RECHECK_AFTER", 0.035)

    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await answered_left(a, s)
            await right(s, 176, 2)
            d.accept_audio(2.05, SOUND)
            await until(lambda: d.candidate)
            await put(s, 177, 4.02, None)
            await talk(a, "这是什么词")
            await asyncio.sleep(0.08)
            assert a.backend.send_text.await_count == 1 and d.vision.await_count == 1
            await a._on_event(model("这是什么词", unit="word", anchor="这", cid="switch"))
            await end_job(a)
            assert d.vision.await_count == 2
            assert d.vision.await_args.args[1][0].seq == 176
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("end", ["confirmed", "declined", "cleared"])
def test_late_final_choice_does_not_authorize_before_confirmation(end, monkeypatch):
    from freefall.live import gaze_dual

    monkeypatch.setattr(gaze_dual, "CONFIRM_TAIL", 0.025)

    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await two_words(a, s)
            await a._on_event(LiveEvent("turn_complete"))
            # Short speech or a discontinuity: only the provider's final
            # transcript can authorize the pending selection.
            await put(s, 13, 3, None)
            d.accept_audio(3.04, SOUND)
            d.speech.continuous = False
            await talk(a, "下面", False)
            await a._on_event(model("下面", "choose_lower", "word", cid="choice"))
            await asyncio.sleep(0.06)
            assert not d.vision.called
            if end == "cleared":
                d.pause_images()
            await talk(a, "不要传图" if end == "declined" else "下面。")
            await end_job(a)
            assert d.vision.await_count == int(end == "confirmed")
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_partial_and_interrupted_questions_are_reviewable_without_sending_a_crop():
    async def run():
        s = session()
        a = await dialogue(s)
        try:
            await put(s, 1, 1, 0.21)
            a.dual.accept_audio(1.04, SOUND)
            await talk(a, "请看下", False)
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0)
            assert any(e.get("question") == "请看下" for e in review_events(s))
            assert not a.dual.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("outcome", ["quiet", "chat", "interrupted"])
def test_quiet_evidence_that_arrives_just_after_the_reminder_tick(outcome, monkeypatch):
    from freefall.live import gaze_dual

    monkeypatch.setattr(gaze_dual, "RECHECK_AFTER", 0.19)

    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 10, 1, 0.34)
            for i in range(4):
                d.accept_audio(1.04 + i * 0.04, SOUND)
            await until(lambda: d.candidate)
            await talk(a, "这个怎么读", False)
            for i in range(4, 15):
                await asyncio.sleep(0.03)
                d.accept_audio(1.04 + i * 0.04, QUIET)
                if i == 10 and outcome == "chat":
                    await a._on_event(LiveEvent("audio_out", audio=b"direct"))
                    assert audio(s)[-1].endswith(b"direct")
                if i == 10 and outcome == "interrupted":
                    d.pause_images()
            await asyncio.sleep(0.07)
            assert a.backend.send_text.await_count == int(outcome == "quiet")
            assert not d.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_interrupted_chat_keeps_only_the_delivered_transcript_in_review():
    async def run():
        s = session()
        a = await dialogue(s)
        try:
            await put(s, 10, 1, 0.5)
            a.dual.accept_audio(1.04, SOUND)
            await talk(a, "支持视线吗", False)
            await a._on_event(LiveEvent("transcript_out", text="支持"))
            await a._on_event(LiveEvent("interrupted"))
            await asyncio.sleep(0)
            assert any(
                e.get("question") == "支持视线吗" and e.get("reply") == "支持" and e["stage"] == "cancelled"
                for e in review_events(s)
            )
            assert not a.dual.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_a_word_underline_must_not_reuse_the_original_cached_circle():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 11, 1, None)
            d.receive(
                dict(at=1.02, seq=11, x=0.5, y=0.45, radius=0.1, screen_long=800, raw_x=0.5, raw_y=0.45, evidence=True)
            )
            d.receive(dict(seq=11, elements=[dict(unit="word", x=0.47, y=0.43, w=0.06, h=0.04)]))
            d.accept_audio(1.04, SOUND)
            await until(lambda: d.candidate)
            await talk(a, "怎么读")
            await a._on_event(model("怎么读", unit="word"))
            await end_job(a)
            previews = [e["candidate_picture"] for e in review_events(s) if e.get("candidate_picture")]
            assert len(previews) == 2 and previews[0]["jpeg"] != previews[1]["jpeg"]
            assert previews[1]["jpeg"] == d.vision.await_args.args[1][0].b64()
        finally:
            await s.live_stop()

    asyncio.run(run())
