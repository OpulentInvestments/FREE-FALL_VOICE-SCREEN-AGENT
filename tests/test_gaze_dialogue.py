"""Opted-in v2 wire. Synthetic content and speech, recorded event offsets only."""

import asyncio
import json
from unittest.mock import AsyncMock

import pytest
from test_gaze_live import LiveEvent, audio, put, request, review_events, review_switch, session, until

SOUND = b"\x01\x30" * 960
QUIET = bytes(1920)


async def dialogue(s, *, speak=True):
    data = dict(visual_gaze=True, dual_gaze=True, vision_model="deepseek-flash", gaze_dialogue=2, speak=speak)
    await s.receive(json.dumps(dict(type="live.start", data=data)))
    a = s.live
    a.backend.name = "gemini-live:gemini-live-1"
    a.backend.send_text = AsyncMock()
    a.backend.send_tool_result = AsyncMock()
    a.dual.vision = AsyncMock(return_value="[1] example")
    await review_switch(s)
    return a


def model(q, source="current", unit="region", anchor="", cid="read"):
    e = request(question=q, cid=cid)
    e.args.update(source=source, unit=unit, anchor=anchor)
    return e


async def talk(a, q, final=True):
    await a._on_event(LiveEvent("transcript_in", text=q, final=final))


async def end_job(a):
    await until(lambda: a.dual.job is None)
    await asyncio.sleep(0)


@pytest.mark.parametrize("q", ["我看的这个里面写了什么字？", "翻译一下这句话", "Could you sound it out?"])
def test_settled_natural_speech_with_matching_tool_does_not_wait_for_missing_final(q):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 131, 1, 0.43)
            for i in range(18):
                d.accept_audio(1.067 + i * 0.04, SOUND if i < 6 else QUIET)
            await put(s, 132, 1.75, None)
            await until(lambda: d.candidate)
            await talk(a, q, False)
            await a._on_event(model(q))
            for i in range(18, 30):
                d.accept_audio(1.067 + i * 0.04, QUIET)
                await asyncio.sleep(0.025)
            assert d.vision.await_count == 1
            assert d.vision.await_args.args[1][0].seq == 131
            assert d.allowed
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("q", ["hello", "用一个比喻来解释这个观点", "这两个问题比较有意思"])
def test_chat_with_visible_frame_has_neither_classifier_nor_delay(q):
    async def run():
        s = session()
        a = await dialogue(s)
        try:
            await put(s, 1, 1, 0.55)
            a.dual.accept_audio(1.04, SOUND)
            await talk(a, q)
            await a._on_event(LiveEvent("audio_out", audio=b"ok"))
            assert audio(s)
            assert not a.dual.vision.called and not a.backend.send_text.called
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["denied", "mismatch", "missing", "moved", "yes", "word", "paused"])
def test_semantic_gate_and_clarification(case):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        q = "念一下" if case != "denied" else "不要把它发出去"
        try:
            await put(s, 1, 1, 0.2 if case != "missing" else None)
            d.accept_audio(1.04, SOUND)
            words = "能不能把这个念出来" if case == "word" else q
            if case == "word":
                for i in range(1, 12):
                    d.accept_audio(1.04 + 0.04 * i, SOUND)
                await put(s, 2, 1.275, 0.8)
                await put(s, 3, 1.36, 0.8)
                await put(s, 4, 1.46, 0.8)
                d.receive(dict(segments=[["这个", 1.40, 0.18]]))
            await talk(a, words)
            if case == "paused":
                d.pause_images()
            await a._on_event(
                model(words if case != "mismatch" else "这里怎么读", anchor="这个" if case == "word" else "")
            )
            await end_job(a)
            if case in {"missing", "denied", "mismatch", "paused"}:
                assert d.vision.await_count == 0
                return
            assert d.vision.await_count == 1
            assert d.vision.await_args.args[1][0].seq == (3 if case == "word" else 1)
            if case == "moved":
                await a._on_event(LiveEvent("audio_out", audio=b"ok"))
                await a._on_event(LiveEvent("turn_complete"))
                for i in range(3):
                    await put(s, i + 2, 1.62 + i * 0.085, 0.82)
                d.accept_audio(1.83, SOUND)
                await talk(a, "怎么念")
                await a._on_event(model("怎么念", source="implicit", cid="b"))
                await end_job(a)
                assert d.vision.await_count == 1
                assert any(r.get("reason") == "previous_or_current" for r in review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_gap_confirmed_against_model_one_recheck_no_invented_crop():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 1, 1, 0.22)
            for i in range(16):
                d.accept_audio(1.05 + 0.04 * i, SOUND if i < 5 else QUIET)
            await until(lambda: d.candidate)
            q = "能再解释一遍吗"
            await talk(a, q)
            await until(lambda: a.backend.send_text.await_count)
            assert not d.vision.called
            assert "data:image" not in str(a.backend.send_text.await_args)
            await put(s, 2, 1.8, 0.22)
            await a._on_event(model(q))
            await end_job(a)
            await a._on_event(model(q, cid="duplicate"))
            assert d.vision.await_count == 1 and a.backend.send_text.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["repeat", "expired", "changed", "refusal", "moved", "hold", "off", "barge"])
def test_one_turn_clarification_not_crossing_privacy_or_change(case):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 10, 1, 0.32)
            d.accept_audio(1.04, SOUND)
            await until(lambda: d.candidate)
            await talk(a, "读一下")
            await a._on_event(model("读整段"))
            await end_job(a)
            assert not d.vision.called
            assert any(e.get("reason") == "pending_target" for e in review_events(s))
            if case == "hold":
                d.pause_images()
            if case == "off":
                d.clear()
            if case == "barge":
                await a._on_event(LiveEvent("interrupted"))
            when = 10.8 if case == "expired" else 1.93
            for i in range(3):
                await put(s, 11 + i, when - 0.18 + i * 0.08, 0.8 if case == "moved" else 0.32)
            if case == "changed":
                d.timeline.changes.append((12, when - 0.09, (120, 100, 370, 250)))
            d.accept_audio(when, SOUND)
            q = "不要把这个发出去" if case == "refusal" else "帮我念一下"
            await talk(a, q)
            await a._on_event(model(q, source="resume", cid="follow"))
            await end_job(a)
            assert d.vision.await_count == int(case == "repeat")
            if case == "repeat":
                assert d.vision.await_args.args[1][0].seq == 10
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("mode", ["words", "line", "near", "distant", "switched", "changed_prompt"])
def test_snap_uses_only_the_original_frame_and_checks_both_positions(mode):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 10, 1, None)
            d.receive(
                dict(
                    at=1.02,
                    seq=10,
                    x=0.5,
                    y=0.45,
                    radius=0.1,
                    screen_long=800,
                    raw_x=0.2 if mode == "distant" else 0.5,
                    raw_y=0.45,
                    evidence=True,
                )
            )
            d.accept_audio(1.04, SOUND)
            await until(lambda: d.candidate)
            boxes = [dict(unit="word", x=0.51, y=0.43, w=0.05, h=0.04)]
            if mode in ("line", "words"):
                boxes += [
                    dict(unit="word", x=0.44, y=0.43, w=0.05, h=0.04),
                    dict(unit="line", x=0.42, y=0.43, w=0.16, h=0.04),
                ]
            await put(s, 11, 1.18, None)
            d.receive(dict(seq=11 if mode == "switched" else 10, elements=boxes))
            q = "给我念一下"
            await talk(a, q)
            await a._on_event(model(q, unit="line" if mode == "line" else "word"))
            if mode == "changed_prompt":
                await talk(a, "别发图片")
            await end_job(a)
            if mode == "words":
                assert not d.vision.called
                assert any(e.get("reason") == "pick_horizontal" for e in review_events(s))
                await put(s, 12, 2.2, 0.5)
                d.accept_audio(2.23, SOUND)
                await talk(a, "左边")
                await a._on_event(model("左边", source="choose_left", unit="word", cid="pick"))
                await end_job(a)
            if mode == "changed_prompt":
                assert not d.vision.called
                return
            assert d.vision.await_count == 1
            sent = [e["pictures"][0] for e in review_events(s) if e.get("pictures")][-1]
            preview = [e["candidate_picture"] for e in review_events(s) if e.get("candidate_picture")][-1]
            assert sent == preview and sent["seq"] == 10
            assert sent["jpeg"] == d.vision.await_args.args[1][0].b64()
            if mode == "words":
                assert 0.47 <= sent["x"] < 0.5
            elif mode == "near":
                assert 0.5 < sent["x"] <= 0.53
            else:
                assert sent["x"] == 0.5
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("mode", ["stale", "no_word", "word", "within", "out_of_turn", "no_target"])
def test_never_guess_a_late_glance_is_the_earlier_word(mode):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 11, 1, 0.23)
            d.accept_audio(1.04, SOUND)
            await until(lambda: d.candidate)
            for i in range(1, 13):
                d.accept_audio(1.04 + 0.04 * i, SOUND)
            for i in range(3):
                await put(s, 12 + i, 1.27 + i * 0.08, 0.82)
            words = {
                "word": [["这个", 1.06, 0.15]],
                "within": [["看这个", 1.03, 0.15]],
                "out_of_turn": [["这个", 0.30, 0.18]],
            }
            if mode in words:
                d.receive(dict(segments=words[mode]))
            if mode == "stale":
                d.timeline.last_voice = -2
            q = "看这个什么意思"
            await talk(a, q)
            await a._on_event(model(q, anchor="这个" if mode != "no_target" else "那个"))
            await end_job(a)
            assert d.vision.await_count == int(mode in ("word", "within"))
            if d.vision.called:
                assert d.vision.await_args.args[1][0].seq == 11
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("behavior", ["prior", "new", "brief", "same", "partial_chat", "unmatched"])
def test_no_extra_voice_wait_and_remember_the_task_when_user_only_picks_a_side(behavior):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 1, 1, 0.21)
            d.accept_audio(1.04, SOUND)
            if behavior == "partial_chat":
                await talk(a, "介绍一下你自己", False)
                await a._on_event(LiveEvent("audio_out", audio=b"ack"))
                assert audio(s)
                assert not d.vision.called and not a.backend.send_text.called
                return
            await talk(a, "这段怎么读")
            ev = model("这段怎么读", unit="word")
            ev.args["action"] = "read"
            await a._on_event(ev)
            await end_job(a)
            await a._on_event(LiveEvent("audio_out", audio=b"ok"))
            await a._on_event(LiveEvent("turn_complete"))
            for i in range(3):
                await put(
                    s, 2 + i, 1.6 + 0.085 * i, 0.22 if behavior == "same" or (behavior == "brief" and i < 2) else 0.8
                )
            d.accept_audio(1.813, SOUND)
            q = "怎么念"
            await talk(a, q)
            ev = model(q, "implicit", "word", cid="2")
            ev.args["action"] = "pronounce"
            await a._on_event(ev)
            await end_job(a)
            assert d.vision.await_count == 1
            if behavior in ("brief", "same"):
                assert a.backend.send_tool_result.await_args.args[2]["mode"] == "talk"
                return
            assert any(e.get("reason") == "previous_or_current" for e in review_events(s))
            await put(s, 6, 2.8, 0.8)
            d.accept_audio(2.83, SOUND)
            words = "刚说的" if behavior == "prior" else "眼前这个"
            await talk(a, words)
            ev = model(words, "previous_answer" if behavior == "prior" else "current", "word", cid="3")
            if behavior == "unmatched":
                ev.args["question"] = "另一个词"
            await a._on_event(ev)
            await end_job(a)
            if behavior == "prior":
                assert a.backend.send_tool_result.await_args.args[2]["mode"] == "talk"
            elif behavior == "unmatched":
                assert d.vision.await_count == 1
            else:
                assert d.vision.await_count == 2
                pic = d.vision.await_args.args[1][0]
                assert pic.seq == 6 and "发音" in pic.meta["alignment"]
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("mode", ["none", "decline", "hello", "no_response", "gap", "late_tool", "late_audio"])
def test_a_silent_turn_does_not_need_a_picture_to_recover(mode, monkeypatch):
    from freefall.live import gaze_dual

    def no_legacy(*_):
        raise AssertionError("the v2 router must not consult the old grammar")

    monkeypatch.setattr(gaze_dual, "short_visual", no_legacy)
    monkeypatch.setattr(gaze_dual, "visual_kind", no_legacy)
    monkeypatch.setattr(gaze_dual, "OUTPUT_GRACE", 0.34)
    monkeypatch.setattr(gaze_dual, "RECHECK_AFTER", 0.23)

    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 10, 1, None)
            for i in range(16):
                d.accept_audio(1.04 + i * 0.04, SOUND if i < 5 else QUIET)
            q = {"hello": "Hello", "decline": "先别发图"}.get(mode, "我想知道它指的是什么")
            await talk(a, q, mode == "none")
            if mode == "gap":
                d.speech.continuous = False
            if mode == "decline":
                await a._on_event(model(q))
            if mode == "hello":
                await a._on_event(LiveEvent("audio_out", audio=b"answer"))
            for i in range(16, 38):
                if i == 26 and mode == "late_tool":
                    await a._on_event(model(q))
                if i == 26 and mode == "late_audio":
                    await a._on_event(LiveEvent("audio_out", audio=b"late"))
                d.accept_audio(1.04 + i * 0.04, QUIET)
                await asyncio.sleep(0.025)
            await end_job(a)
            assert not d.vision.called and not a.backend.send_text.called
            reasons = [e["reason"] for e in review_events(s) if e["stage"] == "clarify"]
            if mode == "late_tool":
                assert reasons == ["no_frame"]
            else:
                assert reasons == (["transcript_pending"] if mode in ("none", "no_response") else [])
            if mode == "late_audio":
                assert audio(s)
        finally:
            await s.live_stop()

    asyncio.run(run())
