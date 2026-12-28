"""Offline, owner-only Live: the visual referent of a turn survives a later glance."""

import asyncio
import json
from unittest.mock import AsyncMock

import pytest

from freefall.live.base import LiveEvent
from test_gaze_live import audio, put, request, review_events, review_switch, session, stages, start, until

# Relative offsets from the frame-192 incident. Synthetic images and microphone.
ONSET = 1.244
EYE = 1.175
QUESTION = "这是什么？"


async def begin(s, a, *, next_offset=0.001, review=True):
    if review:
        await review_switch(s)
    d = a.dual
    d.vision = AsyncMock(return_value="[1] A")
    a.backend.send_tool_result = AsyncMock(wraps=a.backend.send_tool_result)
    await put(s, 192, 1, None, "blue")
    d.receive(dict(seq=192, at=EYE, x=0.31, y=0.91, radius=0.10, screen_long=800, evidence=True))
    await put(s, 193, ONSET + next_offset, None, "blue")
    d.accept_audio(ONSET, b"\x01\x30" * 960)
    if not review:
        await until(lambda: d.candidate is not None)
        return None
    await until(lambda: any("candidate_picture" in e for e in review_events(s)))
    return next(e["candidate_picture"] for e in review_events(s) if "candidate_picture" in e)


async def gap(s, at, same):
    data = dict(at=at, evidence=True, lost=True)
    if same is not None:
        data["same"] = same
    await s.receive(json.dumps(dict(type="live.gaze", data=data)))


async def ask(a, cid="a", text=QUESTION):
    await a._on_event(LiveEvent("transcript_in", text=text, final=True))
    await a._on_event(request(question=text, cid=cid))
    await until(lambda: a.dual.job is None)
    await asyncio.sleep(0)


@pytest.mark.parametrize(
    "mode", ["unpaired", "lost", "changed_eye", "changed_seq", "expired", "prior_loss", "malformed"]
)
def test_frame192_requires_positive_continuity(mode):
    async def run():
        s = session()
        a = await start(s)
        try:
            candidate = await begin(s, a)
            same = {"seq": 192, "eye": EYE}
            if mode == "changed_eye":
                same["eye"] -= 0.01
            if mode == "changed_seq":
                same["seq"] = 191
            if mode == "malformed":
                same = "invalid"
            if mode == "prior_loss":
                await gap(s, ONSET - 0.015, None)
            if mode == "expired":
                await put(s, 194, 1.50, None)
                a.dual.receive({"reference": 1.40})
            await gap(s, 1.38 if mode == "expired" else ONSET - 0.002, None if mode == "lost" else same)
            assert a.dual.timeline.last_eye == EYE
            assert len(a.dual.timeline.history) == 1
            await ask(a)
            if mode == "unpaired":
                a.dual.vision.assert_awaited_once()
                sent = a.dual.vision.await_args.args[1][0]
                assert sent.seq == 192 and sent.b64() == candidate["jpeg"]
                assert sent.meta["gaze_stamp"]["eye"] == candidate["eye"] == EYE
                assert any(e["stage"] == "frame_gap" for e in review_events(s))
                a.backend.send_tool_result.assert_awaited_once_with("a", "route_turn", {"ok": True, "answer": "A"})
            else:
                a.dual.vision.assert_not_called()
                assert "clarify" in stages(s)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("word", [False, True])
def test_prepared_a_and_next_question_b(word):
    async def run():
        s = session()
        a = await start(s)
        try:
            candidate = await begin(s, a)
            # Even a nearer post-reference B (+31 ms) cannot rewrite A (-69 ms).
            await put(s, 194, ONSET + 0.011, 0.81, "red")
            if word:
                a.dual.receive({"reference": ONSET + 0.035})
            await ask(a)
            sent = a.dual.vision.await_args.args[1][0]
            assert sent.seq == (194 if word else 192)
            assert (sent.b64() == candidate["jpeg"]) is (not word)
            assert a.dual.allowed
            await a._on_event(LiveEvent("audio_out", audio=b"first"))
            await a._on_event(LiveEvent("turn_complete"))
            await put(s, 195, 2.1, 0.81, "red")
            a.dual.accept_audio(2.13, b"\x01\x30" * 960)
            a.dual.vision.return_value = "[1] B"
            await ask(a, cid="b", text="那这个呢？")
            assert a.dual.vision.await_count == 2
            assert a.dual.vision.await_args.args[1][0].seq == 195
            a.backend.send_tool_result.assert_awaited_with("b", "route_turn", {"ok": True, "answer": "B"})
            await a._on_event(LiveEvent("audio_out", audio=b"second"))
            assert len(audio(s)) == 2
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["before", "after", "elsewhere", "heartbeat", "renewed"])
def test_screen_change_between_original_and_reference(case):
    async def run():
        s = session()
        a = await start(s)
        d = a.dual
        try:
            when = ONSET + (0.001 if case == "after" else -0.021)
            await begin(s, a, next_offset=when - ONSET)
            rect = {"elsewhere": [620, 20, 65, 65], "heartbeat": []}.get(case, [215, 403, 45, 47])
            data = dict(seq=193, display=1, captured=when, changed_rect=rect)
            await s.receive(json.dumps({"type": "media.frame.meta", "data": data}))
            if case == "renewed":
                d.receive(dict(seq=193, at=when + 0.01, x=0.31, y=0.91, radius=0.1, screen_long=800, evidence=True))
            await ask(a)
            if case == "before":
                d.vision.assert_not_called()
                assert any(e.get("reason") == "screen_changed" for e in review_events(s))
            else:
                d.vision.assert_awaited_once()
                assert d.vision.await_args.args[1][0].seq == (193 if case == "renewed" else 192)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("when", ["before_send", "during_read"])
@pytest.mark.parametrize("change", ["owner", "gap", "word", "refusal", "competing_focus"])
def test_recheck_target_and_permission_at_each_boundary(when, change):
    async def run():
        s = session()
        a = await start(s)
        d = a.dual
        try:
            await begin(s, a)
            stage = d.stage

            async def revise():
                if change == "owner":
                    s.owner = False
                elif change == "gap":
                    await gap(s, ONSET - 0.002, None)
                elif change == "word":
                    d.receive({"reference": ONSET - 0.01})
                elif change == "refusal":
                    await a._on_event(LiveEvent("transcript_in", text="别发图", final=True))
                else:
                    d.receive(
                        dict(seq=192, at=ONSET - 0.03, x=0.86, y=0.18, radius=0.1, screen_long=800, evidence=True)
                    )

            async def notice(name, **fields):
                await stage(name, **fields)
                if name == "reading" and when == "before_send":
                    await revise()

            async def read(*args):
                if when == "during_read":
                    await revise()
                return "[1] stale"

            d.stage = notice
            d.vision = AsyncMock(side_effect=read)
            await ask(a)
            assert d.vision.await_count == int(when == "during_read")
            assert not d.allowed and "ready" not in stages(s) and "result" not in stages(s)
            assert not any(e.get("answer") == "stale" for e in review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("review", [False, True])
def test_frame192_request_bytes_and_reply(monkeypatch, review):
    """Inspect serialized provider bytes at a local transport. No external I/O."""
    import httpx

    from freefall.live.gaze_dual import make_vision
    from freefall.providers import _http

    async def run():
        payloads = []

        async def handle(req):
            payloads.append(json.loads(req.content))
            return httpx.Response(
                200,
                headers={"Content-Type": "text/event-stream"},
                text='data: {"choices":[{"delta":{"content":"[1] A"},"finish_reason":"stop"}]}\n\ndata: [DONE]\n\n',
            )

        async with httpx.AsyncClient(transport=httpx.MockTransport(handle)) as client:
            monkeypatch.setattr(_http, "client", lambda *args: client)
            monkeypatch.setenv("FREEFALL_APP_KEYS", "DEEPSEEK_API_KEY")
            monkeypatch.setenv("DEEPSEEK_API_KEY", "fixture")
            s = session()
            a = await start(s)
            try:
                preview = await begin(s, a, review=review)
                d = a.dual
                d.vision = make_vision(False)
                await gap(s, ONSET - 0.002, {"seq": 192, "eye": EYE})
                # Advance the shared screen clock beyond the eight-frame ring.
                for seq in range(194, 206):
                    await put(s, seq, ONSET + (seq - 193) * 0.125, None, "red")
                assert not payloads
                await ask(a)
                assert len(payloads) == 1 and d.allowed
                system, user = payloads[0]["messages"]
                assert "-69 ms" in system["content"]
                img, text = user["content"]
                assert text["text"] == QUESTION
                if review:
                    request_image = next(e["pictures"][0] for e in review_events(s) if e["stage"] == "request")
                    assert request_image["jpeg"] == preview["jpeg"]
                    assert img["image_url"]["url"] == "data:image/jpeg;base64," + preview["jpeg"]
                else:
                    assert not review_events(s)
                a.backend.send_tool_result.assert_awaited_once_with("a", "route_turn", {"ok": True, "answer": "A"})
            finally:
                await s.live_stop()

    asyncio.run(run())
