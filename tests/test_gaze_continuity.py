"""Follow-ups on a moving display, using fake transport, pixels, and audio."""

import asyncio
import base64
import json
import math
import struct

import pytest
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
    session,
    talk,
    until,
)


async def answered_left(a, s, q="这是什么？", anchor="这"):
    await put(s, 116, 1, 0.39)
    a.dual.accept_audio(1.046, SOUND)
    await talk(a, q)
    await a._on_event(model(q, anchor=anchor, cid="first"))
    await end_job(a)
    await a._on_event(LiveEvent("transcript_out", text="A"))
    await a._on_event(LiveEvent("turn_complete"))
    assert a.dual.vision.await_count == 1


async def right(s, seq=196, at=2):
    for i in range(3):
        await put(s, seq - 2 + i, at - 0.16 + i * 0.08, 0.70, "blue")


def test_same_words_new_target_on_the_text_only_mac_client():
    """Reuse the words, not the last crop. A silent client still gets the updated caption."""

    async def run():
        s = session()
        a = await dialogue(s, speak=False)
        try:
            q = "What's this?"
            await answered_left(a, s, q, anchor="this")
            await right(s)
            a.dual.accept_audio(2.056, SOUND)
            await talk(a, q)
            await a._on_event(model(q, anchor="this", cid="second"))
            await end_job(a)
            crops = [call.args[1][0] for call in a.dual.vision.await_args_list]
            assert [image.seq for image in crops] == [116, 196]
            preview = [e["candidate_picture"] for e in review_events(s) if "candidate_picture" in e][-1]
            assert base64.b64decode(preview["jpeg"]) == crops[1].jpeg
            await a._on_event(LiveEvent("audio_out", audio=b"no speaker"))
            await a._on_event(LiveEvent("transcript_out", text="B"))
            await a._on_event(LiveEvent("turn_complete"))
            assert not audio(s)
            sent = [json.loads(c.args[0]) for c in s.ws.send.await_args_list if isinstance(c.args[0], str)]
            captions = [e["data"] for e in sent if e["type"] == "live.transcript" and e["data"]["role"] == "agent"]
            assert [c["text"] for c in captions if not c["final"]] == ["A", "B"]
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("mode", ["direct", "before_text", "ordinary", "prior", "implicit", "refuse", "different_chat"])
def test_left_right_same_question_and_free_chat(mode):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await answered_left(a, s)
            await right(s)
            d.accept_audio(2.056, SOUND)
            await until(lambda: d.candidate)
            q = {
                "ordinary": "hello",
                "prior": "刚刚那个是什么意思",
                "implicit": "怎么读",
                "refuse": "不要发图片",
                "different_chat": "这个建议很好，我想聊聊天",
            }.get(mode, "那这个是什么？")
            if mode == "before_text":
                await a._on_event(LiveEvent("audio_out", audio=b"old answer"))
            await talk(a, q, mode != "ordinary")
            if mode == "prior":
                await a._on_event(model(q, source="previous_answer", cid="history"))
                await end_job(a)
            if mode == "implicit":
                await a._on_event(model(q, source="implicit", cid="implicit"))
                await end_job(a)
                assert any(e.get("reason") == "previous_or_current" for e in review_events(s))
                return
            if mode != "before_text":
                await a._on_event(LiveEvent("audio_out", audio=b"old answer"))
            if mode not in ("direct", "before_text"):
                assert audio(s) and not a.backend.send_text.called
                assert d.vision.await_count == 1
                return
            assert not audio(s)
            await until(lambda: a.backend.send_text.called)
            assert a.backend.send_text.await_count == 1
            assert d.vision.await_count == 1
            await a._on_event(LiveEvent("turn_complete"))
            await a._on_event(model(q, anchor="这个", cid="second"))
            await end_job(a)
            assert d.vision.await_count == 2
            img = d.vision.await_args.args[1][0]
            assert img.seq == 196
            preview = [r["candidate_picture"] for r in review_events(s) if "candidate_picture" in r][-1]
            assert base64.b64decode(preview["jpeg"]) == img.jpeg
            await a._on_event(LiveEvent("audio_out", audio=b"fresh"))
            assert audio(s)[-1].endswith(b"fresh")
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "choice", ["choose_right", "choose_left", "choose_last", "expired", "redacted", "changed", "decline"]
)
def test_spatial_choice_uses_original_frames_even_without_new_gaze(choice):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 11, 1, 0.24)
            for i in range(14):
                d.accept_audio(1.04 + i * 0.04, SOUND)
            await right(s, 14, 1.45)
            await put(s, 15, 1.61, None)
            q = "能解释一下这个吗"
            await talk(a, q)
            await a._on_event(model(q, anchor="这个"))
            await end_job(a)
            assert not d.vision.called
            assert a.backend.send_tool_result.await_args.args[2].get("clarification") == "areas_horizontal"
            if choice == "redacted":
                d.pause_images()
            if choice == "changed":
                d.timeline.changes.append((16, 2, (0, 0, 800, 480)))
            for i in range(20):
                d.filter_mic(2 + i * 0.04, tone(500) if i < 3 else QUIET)
            at = 11 if choice == "expired" else 7.1
            await put(s, 17, at, None)
            d.accept_audio(at + 0.01, SOUND)
            phrase = {"choose_left": "左边", "choose_last": "后看的", "decline": "不要发图"}.get(choice, "右边")
            await talk(a, phrase)
            await a._on_event(
                model(phrase, source=choice if choice.startswith("choose_") else "choose_right", cid="resolve")
            )
            await end_job(a)
            assert d.vision.await_count == int(choice.startswith("choose_"))
            if d.vision.called:
                assert d.vision.await_args.args[1][0].seq == (11 if choice == "choose_left" else 14)
        finally:
            await s.live_stop()

    asyncio.run(run())


def tone(freq):
    return struct.pack("<960h", *[int(720 * math.sin(2 * math.pi * freq * i / 24000)) for i in range(960)])


@pytest.mark.parametrize("packets", [2, 6, 25])
def test_non_speech_cannot_own_the_next_question(packets):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 1, 1, None)
            for i in range(45):
                pcm = d.filter_mic(1 + i * 0.04, tone(500) if i < packets else QUIET)
                assert pcm is not None and len(pcm) == 1920
            assert d.timeline.onset is None
            await put(s, 2, 2.78, 0.68)
            d.accept_audio(2.82, SOUND)
            await talk(a, "读一下")
            await a._on_event(model("读一下"))
            await end_job(a)
            assert d.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_anchor_at_start_and_sustained_right_does_not_follow_the_later_glance():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await right(s, 196, 2)
            for i in range(25):
                d.accept_audio(2.056 + 0.04 * i, SOUND)
            for i in range(6):
                await put(s, 197 + i, 2.08 + i * 0.08, 0.7)
            for i in range(3):
                await put(s, 205 + i, 2.76 + i * 0.08, 0.38)
            q = "这个里面写的是什么字？"
            await talk(a, q)
            await a._on_event(model(q, anchor="这个"))
            await end_job(a)
            assert d.vision.await_count == 1 and d.vision.await_args.args[1][0].seq == 196
            assert any(e["stage"] == "focus_dominant" for e in review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_late_word_after_cross_confirmation_can_bind_newer_frame():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 1, 1, 0.21)
            for i in range(27):
                d.accept_audio(1.04 + i * 0.04, SOUND if i < 16 else QUIET)
            await right(s, 4, 1.52)
            await put(s, 5, 2.10, None)
            d.receive(dict(word_timing=True))
            q = "看一下这个字"
            await talk(a, q, False)
            await a._on_event(model(q, anchor="这个"))
            for i in range(27, 37):
                if d.corroborated:
                    break
                d.accept_audio(1.04 + i * 0.04, QUIET)
                await asyncio.sleep(0.031)
            assert d.corroborated
            d.receive(dict(segments=[["这个", 1.558, 0.12]]))
            await end_job(a)
            assert d.vision.await_count == 1 and d.vision.await_args.args[1][0].seq == 4
            assert any(e["stage"] == "clock_word" for e in review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("detector", ["auto", "fallback"])
def test_stationary_broadband_noise_then_stop_preserves_barge_in(detector):
    import array
    from pathlib import Path
    import random
    import wave

    from freefall.live.base import resample_pcm16
    from freefall.live.gaze_voice import VoiceGate

    gate = VoiceGate()
    if detector == "fallback":
        gate.detector = None
    r = random.Random(42)
    classifications = [
        gate.classify(array.array("h", [round(r.gauss(0, 680)) for _ in range(960)]).tobytes()) for _ in range(40)
    ]
    assert sum(classifications) < 2, classifications
    with wave.open(str(Path(__file__).parent / "fixtures" / "voice" / "en_stop.wav")) as w:
        samples = resample_pcm16(w.readframes(w.getnframes()), w.getframerate(), 24000)
    heard = [gate.classify(samples[i : i + 1920]) for i in range(0, len(samples) - 1919, 1920)]
    assert any(a and b for a, b in zip(heard, heard[1:]))


@pytest.mark.parametrize("mode", ["natural", "explicit_history", "mistaken_history", "late_input", "no_anchor"])
def test_followup_context_cannot_silently_reuse_a_repeated_visual_question(mode):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            q = "我看这个里面写了什么字呢？"
            await put(s, 116, 1, 0.39)
            d.accept_audio(1.046, SOUND)
            await talk(a, q)
            await a._on_event(model(q, anchor="" if mode == "no_anchor" else "这个", cid="first"))
            await end_job(a)
            await a._on_event(LiveEvent("transcript_out", text="A"))
            await a._on_event(LiveEvent("turn_complete"))
            await right(s, 196, 20.9)
            d.accept_audio(20.956, SOUND)
            if mode not in ("explicit_history", "mistaken_history"):
                q = "这个里面写的是什么字？"
                if mode == "late_input":
                    await a._on_event(LiveEvent("audio_out", audio=b"old"))
                await talk(a, q)
                await a._on_event(LiveEvent("audio_out", audio=b"old"))
                assert not audio(s)
                await until(lambda: a.backend.send_text.called)
                await a._on_event(LiveEvent("interrupted"))
                await a._on_event(model(q, cid="second", anchor="这个"))
                await end_job(a)
                assert d.vision.await_count == 2
                return
            if mode == "explicit_history":
                q = "我刚才问的里面写了什么字呢？"
            await talk(a, q)
            await a._on_event(model(q, source="previous_answer", cid="prior"))
            await end_job(a)
            if mode == "explicit_history":
                assert d.allowed
            else:
                assert not d.allowed
                assert any(e.get("reason") == "previous_or_current" for e in review_events(s))
            assert d.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_ambiguous_interior_word_estimate_does_not_masquerade_as_a_timestamp():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 11, 1, 0.26)
            for i in range(51):
                d.accept_audio(1.04 + i * 0.04, SOUND)
            for i in range(11):
                await put(s, 12 + i, 1.55 + i * 0.08, 0.74)
            await put(s, 23, 3.06, None)
            q = "你能帮我解释这个单词的意思吗"
            await talk(a, q)
            await a._on_event(model(q, anchor="这个"))
            await end_job(a)
            assert d.vision.await_count == 1
            events = review_events(s)
            picture = next(e for e in events if e["stage"] == "request")
            assert picture["word"] is None and 0.4 < picture["reference"] - picture["onset"] < 1.6
            assert picture["pictures"][0]["x"] > 0.7
            assert any(e["stage"] == "focus_estimated" for e in events)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("order", ["interrupted", "spanning", "short_anchor", "unrelated", "quick_switch"])
def test_repeat_check_follows_the_last_answer_not_noisy_packet_ids(order):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await answered_left(a, s)
            if order == "interrupted":
                d.accept_audio(1.25, SOUND)
                await a._on_event(LiveEvent("interrupted"))
            if order in ("spanning", "quick_switch"):
                await put(s, 192, 1.89, 0.39)
                await put(s, 193, 2, 0.7)
            else:
                await right(s)
            d.accept_audio(2.056, SOUND)
            if order in ("spanning", "quick_switch"):
                for i in range(3):
                    await put(s, 194 + i, 2.08 + i * 0.08, 0.39 if order == "quick_switch" else 0.7)
            q = {"short_anchor": "这个", "unrelated": "谢谢你"}.get(order, "这是什么？")
            await talk(a, q)
            await a._on_event(LiveEvent("audio_out", audio=b"first"))
            await asyncio.sleep(0.02)
            check = order not in ("unrelated", "quick_switch")
            assert bool(audio(s)) is not check
            assert a.backend.send_text.await_count == int(check)
            assert d.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_short_spoken_interruption_keeps_the_initial_packet_and_its_time():
    from pathlib import Path
    import wave
    from freefall.live.base import resample_pcm16

    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await answered_left(a, s)
            a.playing_until = s.clock.now() + 3
            with wave.open(str(Path(__file__).parent / "fixtures" / "voice" / "en_stop.wav")) as w:
                pcm = resample_pcm16(w.readframes(w.getnframes()), w.getframerate(), 24000)
            packets = [pcm[i : i + 1920] for i in range(0, len(pcm) - 1919, 1920)]
            old = d.timeline.turn_id
            output = []
            for i, p in enumerate(packets):
                output.append(d.filter_mic(2 + 0.04 * i, p))
                if d.timeline.turn_id != old:
                    assert i > 0 and output[i - 1] is None
                    assert output[i] == packets[i - 1] + p
                    assert d.timeline.onset == pytest.approx(2 + 0.04 * (i - 1))
                    break
            else:
                pytest.fail("missed real stop")
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("q", ["这个是什么？", "这是什么？", "我想聊一下今天的安排"])
def test_changed_pointer_with_the_same_task_does_not_bypass_current_focus(q):
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 116, 1, 0.32)
            d.accept_audio(1.046, SOUND)
            first = "左边是什么？"
            await talk(a, first)
            await a._on_event(model(first, anchor="左边", cid="left"))
            await end_job(a)
            await a._on_event(LiveEvent("transcript_out", text="left"))
            await a._on_event(LiveEvent("turn_complete"))
            await right(s)
            d.accept_audio(2.05, SOUND)
            await talk(a, q)
            await a._on_event(LiveEvent("audio_out", audio=b"old"))
            if q.startswith("我想"):
                assert audio(s) and not a.backend.send_text.called
                return
            assert not audio(s)
            await until(lambda: a.backend.send_text.called)
            await a._on_event(model(q, anchor="这", cid="next"))
            await end_job(a)
            assert d.vision.await_count == 2 and d.vision.await_args.args[1][0].seq == 196
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_revised_local_transcript_revokes_an_earlier_unique_word_match():
    async def run():
        s = session()
        a = await dialogue(s)
        d = a.dual
        try:
            await put(s, 11, 1, 0.25)
            for i in range(14):
                d.accept_audio(1.04 + i * 0.04, SOUND)
            await right(s, 14, 1.45)
            await put(s, 15, 1.61, None)
            d.receive(dict(word_timing=True))
            q = "你看这个词"
            await talk(a, q, False)
            await a._on_event(model(q, anchor="这个"))
            await talk(a, q)
            await until(lambda: d.dialogue.intent is not None)
            assert not d.dialogue.frozen
            d.receive(dict(segments=[["这个", 1.05, 0.14]]))
            assert d.timeline.word == 1.05
            d.receive(dict(segments=[["这个", 1.05, 0.14], ["这个", 1.41, 0.10]]))
            await end_job(a)
            assert not d.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())
