"""Synthetic pixels, fake audio + fake transports. No keys, camera or network."""

import asyncio
import json
from io import BytesIO
from unittest.mock import AsyncMock

import pytest
from PIL import Image

from freefall.config import Config
from freefall.live.base import LiveEvent
from freefall.providers.gemini_live import LiveSessionConfig, build_setup_message
from freefall.server.session import HEADER, LiveStartError, Session


def session():
    s = Session(
        Config(provider="fake:scripted", grounder="", decider="local", live_provider="fake:fixture"), ws=AsyncMock()
    )
    s.owner = True
    s.mode = "guide"
    return s


async def start(s):
    await s.receive(
        json.dumps(
            {
                "type": "live.start",
                "data": {"visual_gaze": True, "dual_gaze": True, "vision_model": "deepseek-flash", "speak": True},
            }
        )
    )
    assert s.live.dual is not None
    return s.live


async def put(s, seq, t, x, color="green", display=1):
    data = BytesIO()
    Image.new("RGB", (800, 480), color).save(data, "JPEG")
    await s.receive(HEADER.pack(1, t, seq) + data.getvalue())
    await s.receive(json.dumps({"type": "media.frame.meta", "data": {"seq": seq, "captured": t, "display": display}}))
    if x is not None:
        await evidence(s, seq, t, x)


async def evidence(s, seq, t, x):
    await s.receive(
        json.dumps(
            {
                "type": "live.gaze",
                "data": {
                    "seq": seq,
                    "at": t + 0.02,
                    "evidence": True,
                    "x": x,
                    "y": 0.45,
                    "radius": 0.1,
                    "screen_long": 800,
                },
            }
        )
    )


def request(kind="single", question="这里是什么", cid="a"):
    return LiveEvent("tool_call", name="route_turn", args={"kind": kind, "question": question}, call_id=cid)


def audio(s):
    return [c.args[0] for c in s.ws.send.await_args_list if isinstance(c.args[0], bytes) and c.args[0][0] == 3]


async def until(condition):
    async with asyncio.timeout(1.6):
        while not condition():
            await asyncio.sleep(0.01)


def test_dual_explicit_read_only_no_default_or_fallback():
    async def run():
        s = session()
        with pytest.raises(LiveStartError):
            await s.live_start(dual_gaze=True)
        s.owner = False
        with pytest.raises(LiveStartError):
            await s.live_start(visual_gaze=True, dual_gaze=True)
        s.owner = True
        a = await start(s)
        try:
            assert a.backend.tools == ["route_turn"]
            from freefall.live.gaze_dual import ROUTE

            setup = build_setup_message("gemini-live-1", LiveSessionConfig(), tools=[ROUTE])["setup"]
            assert setup["tools"][0]["functionDeclarations"][0]["behavior"] == "BLOCKING"
            await a._on_event(LiveEvent("tool_call", call_id="evil", name="act"))
            assert a.backend.results[-1][1]["ok"] is False
            assert a.summary()["resolver"] == {}
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_read_only_rejects_endpoint_override_without_trying_the_voice_fallback(monkeypatch):
    from freefall import live
    from freefall.live.fake import FakeLiveBackend

    async def run():
        s = session()
        attempted = []
        backend = FakeLiveBackend()
        backend.base_url = "https://example.invalid"
        backend.connect = AsyncMock()
        backend.close = AsyncMock()

        def make_backend(spec, *args, **kwargs):
            attempted.append(spec)
            return backend

        monkeypatch.setattr(live, "make_backend", make_backend)
        spec = "gemini-live:gemini-live-1"
        with pytest.raises(LiveStartError, match="default Gemini Live endpoint"):
            await s.live_start(spec, visual_gaze=True, dual_gaze=True, vision_model="deepseek-flash")
        assert attempted == [spec] and s.live is None
        backend.connect.assert_not_awaited()
        backend.close.assert_awaited_once()

    asyncio.run(run())


@pytest.mark.parametrize("previous", ["gaze", "ordinary"])
def test_only_gaze_to_ordinary_live_waits_for_a_fresh_unheld_screen(previous):
    async def run():
        s = session()
        if previous == "gaze":
            await start(s)
        else:
            await s.live_start()
        await put(s, 1, 1, 0.2)
        await s.live_stop()
        await s.live_start()
        a = s.live
        try:
            a.backend.send_frame = AsyncMock(return_value=True)
            if previous == "gaze":
                await asyncio.sleep(0)
                a.backend.send_frame.assert_not_awaited()
                a.decider = AsyncMock()
                await a._on_event(LiveEvent("tool_call", name="check", call_id="old"))
                await until(lambda: a.backend.results)
                assert not a.backend.results[-1][1]["ok"]
                a.decider.decide.assert_not_awaited()
                s.note_frames_held("privacy")
                await put(s, 2, 1.1, None)
                s.note_frames_held(None)
                await asyncio.sleep(0)
                a.backend.send_frame.assert_not_awaited()
                await put(s, 3, 1.2, None)
            await until(lambda: a.backend.send_frame.await_count)
            assert a.backend.send_frame.await_args.args[0].seq == (3 if previous == "gaze" else 1)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "text,last",
    [
        ("这是什么？停下。", "停下。"),
        ("这是什么停下。", "停下。"),
        ("What is this? Cancel.", ""),
        ("这是什么？别发。", ""),
        ("这是什么？请不要发。", ""),
    ],
)
def test_non_duplex_live_honors_final_stop_and_refusal(text, last):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.dual.vision = AsyncMock(return_value="forbidden")
            await put(s, 1, 1, 0.4)
            s.media(HEADER.pack(2, 1.01, 1) + b"\x01\x30" * 960)
            await until(lambda: a.metrics.speech_events)
            await a.backend.q.put(request())
            await a.backend.q.put(LiveEvent("transcript_in", text=text, final=True, args={"last": last}))
            await until(lambda: a.backend.results)
            a.dual.vision.assert_not_awaited()
            assert not a.dual.allowed and not a.backend.results[-1][1]["ok"]
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_gaze_hold_drops_queued_and_held_audio_and_rejects_late_questions():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_audio = AsyncMock()
            a.dual.vision = AsyncMock(return_value="wrong question")
            await put(s, 1, 1, 0.4)
            s.media(HEADER.pack(2, 1.01, 1) + bytes(1920))  # queued immediately before the hold
            s.note_frames_held("privacy")
            s.media(HEADER.pack(2, 1.02, 2) + b"\x01\x30" * 960)
            await asyncio.sleep(0)
            s.note_frames_held(None)
            s.media(HEADER.pack(2, 1.03, 3) + b"\x02\x30" * 960)  # still waiting for a fresh frame
            await put(s, 2, 1.1, 0.6)
            fresh = b"\x03\x30" * 960
            s.media(HEADER.pack(2, 1.11, 4) + fresh)
            await until(lambda: a.backend.send_audio.await_count)
            await a.backend.q.put(LiveEvent("transcript_in", text="这是什么？", final=True))
            await a.backend.q.put(request())
            await until(lambda: a.backend.results)
            a.dual.vision.assert_not_awaited()
            a.backend.send_audio.assert_awaited_once_with(fresh, 24000)
            assert not a.dual.allowed
            await a._on_event(LiveEvent("turn_complete"))
            await put(s, 3, 1.25, 0.7)
            s.media(HEADER.pack(2, 1.27, 5) + fresh)
            await a._on_event(LiveEvent("transcript_in", text="What is this?", final=True))
            await a._on_event(request(cid="fresh"))
            await until(lambda: a.dual.allowed)
            assert a.dual.vision.await_args.args[0] == "What is this?"
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("boundary", ["restart", "display", "pause"])
def test_delayed_mark_cannot_reintroduce_an_old_frame(boundary):
    """The shared ring can still hold a JPEG from before the current Live scope."""

    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.2)
            if boundary == "restart":
                await s.live_stop()
                a = await start(s)
            elif boundary == "display":
                await put(s, 2, 1.01, None, display=2)
            else:
                await s.receive(json.dumps({"type": "computer.input.nack", "data": {}}))
            await put(s, 3, 1.02, None)
            await evidence(s, 1, 1, 0.2)
            a.dual.vision = AsyncMock(return_value="wrong frame")
            s.media(HEADER.pack(2, 1.03, 1) + b"\x01\x30" * 960)
            await until(lambda: a.metrics.speech_events)
            await a.backend.q.put(LiveEvent("transcript_in", text="这里是什么", final=True))
            await a.backend.q.put(request())
            await until(lambda: a.backend.results)
            assert not a.dual.vision.called and not a.backend.results[-1][1]["ok"]
            assert not a.dual.timeline.history
            await evidence(s, 3, 1.02, 0.4)
            assert [p.frame.seq for p in a.dual.timeline.history] == [3]
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_no_early_voice_and_left_image_only_after_page_switch():
    async def run():
        s = session()
        a = await start(s)
        try:
            wait = asyncio.Event()

            async def vision(question, images):
                assert question == "这里是什么" and [x.seq for x in images] == [1]
                assert images[0].width < 800 and images[0].height < 480
                await wait.wait()
                return "左图"

            a.dual.vision = AsyncMock(side_effect=vision)
            a.backend.send_frame = AsyncMock()
            await put(s, 1, 1, 0.2, "red")
            a.dual.timeline.speech(1.01)
            a.dual.timeline.reference(1.02)
            await put(s, 2, 1.15, 0.78, "blue")
            await a._on_event(request())
            await until(lambda: a.dual.vision.await_count == 1)
            await a._on_event(request())  # replay
            await a._on_event(LiveEvent("audio_out", audio=b"early"))
            await a._on_event(LiveEvent("transcript_out", text="EARLY"))
            assert not a.dual.allowed and not audio(s) and not a.agent_text
            assert not a.backend.results and not a.backend.send_frame.called
            wait.set()
            await until(lambda: a.dual.allowed)
            assert a.dual.vision.await_count == 1 and a.backend.results[-1][1]["answer"] == "左图"
            await a._on_event(LiveEvent("audio_out", audio=b"accepted"))
            assert len(audio(s)) == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def stages(s):
    return [
        json.loads(c.args[0])["data"]["stage"]
        for c in s.ws.send.await_args_list
        if isinstance(c.args[0], str) and json.loads(c.args[0])["type"] == "live.gaze_stage"
    ]


@pytest.mark.parametrize(
    "kind,question,allow",
    [
        ("talk", "这个月有几天", True),
        ("talk", "刚才你说什么", True),
        ("talk", "这件事怎么办", True),
        ("talk", "这里是什么", False),
        ("single", "这里是什么", False),
        ("single", "这个月有几天", False),
        ("compare", "这两个有什么区别", False),
    ],
)
def test_plain_or_unresolved_never_uploads(kind, question, allow):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.vision = AsyncMock()
            if "几天" in question:
                await put(s, 1, 1, 0.5)
            a.dual.timeline.speech(1.01)
            await a._on_event(request(kind, question))
            await until(lambda: a.dual.job is None)
            assert a.dual.allowed == allow
            assert not a.dual.vision.called
            assert a.backend.results[-1][1]["ok"] == allow
            assert ("clarify" in stages(s)) != allow
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("reason", ["interrupted", "tool_cancel", "hold", "scope", "clear", "speech", "stop", "pause"])
def test_cancel_pending_blocks_late_reply(reason):
    async def run():
        s = session()
        a = await start(s)
        try:

            async def late(*args):
                try:
                    await asyncio.sleep(4)
                except asyncio.CancelledError:
                    return "迟到的结论"

            a.dual.vision = AsyncMock(side_effect=late)
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            await a._on_event(request())
            await until(lambda: a.dual.vision.called)
            if reason == "hold":
                s.note_frames_held("secure")
            elif reason == "clear":
                a.dual.timeline.clear()
            elif reason == "speech":
                a.dual.timeline.speech(1.48)
            elif reason == "scope":
                a.dual.timeline.scope = ("other", (), 800, 480)
                a.dual.timeline.check_scope(s.ring.newest())
            elif reason == "pause":
                await s.stop()
                assert not a.dual.job and not a.dual.timeline.history
            elif reason == "stop":
                await s.live_stop()
            else:
                await a._on_event(LiveEvent(reason, args={"ids": ["a"]}))
            await asyncio.sleep(0.03)
            await a._on_event(LiveEvent("audio_out", audio=b"late"))
            assert not audio(s) and not a.dual.allowed and "ready" not in stages(s)
            assert not any(result.get("ok") for _, result in a.backend.results)
            if reason in ("hold", "clear", "scope", "stop"):
                assert not a.dual.timeline.history
            if reason == "speech":
                assert a.dual.job is None and a.dual.timeline.onset == 1.48
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "answer,outcome", [("NEED_FOCUS", "clarify"), ("", "clarify"), ("err", "error"), ("wait", "timeout")]
)
def test_unreliable_one_wait_or_error_no_leak(monkeypatch, answer, outcome):
    from freefall.live import gaze_dual

    monkeypatch.setattr(gaze_dual, "NOTICE", 0.015)
    monkeypatch.setattr(gaze_dual, "DEADLINE", 0.12)

    async def run():
        s = session()
        a = await start(s)
        try:

            async def vision(*args):
                if answer == "wait":
                    try:
                        await asyncio.sleep(5)
                    except asyncio.CancelledError:
                        return "不该念出"
                if answer == "err":
                    raise RuntimeError("dummy-private-value")
                return answer

            a.dual.vision = vision
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            await a._on_event(request())
            await until(lambda: a.dual.job is None)
            assert stages(s).count(outcome) == 1 and "ready" not in stages(s)
            if answer == "wait":
                assert stages(s).count("waiting") == 1
            assert "dummy-private-value" not in str(s.ws.send.await_args_list)
            await a._on_event(LiveEvent("transcript_out", text="不能抢答"))
            assert not a.agent_text and not a.dual.allowed
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "kind,question,allow",
    [
        ("talk", "别看屏幕，直接回答一加一", True),
        ("single", "别看屏幕，直接回答一加一", False),
        ("single", "这张图不要上传", False),
        ("single", "这个图别发出去", False),
        ("single", "不用看图，这个事情先放下", False),
        ("talk", "左上角写的什么字", False),
        ("talk", "刚才你说的那个问题", True),
        ("talk", "这个是什么意思", False),
        ("talk", "这两个字怎么读", False),
        ("single", "帮我看一下天气", True),  # misrouted chat gets a voice answer, never an image
    ],
)
def test_explicit_user_instruction_wins(kind, question, allow):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.vision = AsyncMock(return_value="不应上传")
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text=question, final=True))
            await a._on_event(request(kind, question))
            await until(lambda: not a.dual.job)
            assert not a.dual.vision.called and a.dual.allowed == allow
            assert ("talk" in stages(s)) == allow
            if allow:
                assert a.backend.results[-1][1] == {"ok": True, "mode": "talk"}
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("event", ["activity", "turn_complete", "scope", "speech"])
def test_closed_turn_cannot_reopen_gate(event):
    async def run():
        s = session()
        a = await start(s)
        try:
            ready = asyncio.Event()

            async def read(*args):
                await ready.wait()
                return "上一轮"

            await put(s, 1, 1, 0.4)
            a.dual.vision = AsyncMock(side_effect=read)
            a.dual.timeline.speech(1.01)
            await a._on_event(request())
            await until(lambda: a.dual.vision.called)
            if event == "scope":
                a.dual.timeline.clear()
            elif event == "speech":
                a.dual.timeline.speech(1.5)
            else:
                await a._on_event(LiveEvent(event, active=True))
            ready.set()
            await asyncio.sleep(0.04)
            assert not a.dual.allowed and "ready" not in stages(s)
            assert "cancelled" in stages(s)
            if event in ("scope", "speech"):
                assert len(a.backend.results) == 1 and a.backend.results[0][1]["ok"] is False
            if event == "speech":
                await a._on_event(request("talk", "你好", "b"))
                await until(lambda: a.dual.allowed)
                assert stages(s)[-1] == "talk"
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_delayed_final_reference_vetoes_talk():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="请解释"))
            await a._on_event(request("talk", "请解释"))
            await asyncio.sleep(0.28)
            await a._on_event(LiveEvent("transcript_in", text="请解释这里", final=True))
            await until(lambda: not a.dual.job)
            assert not a.dual.allowed and stages(s)[-1] == "clarify"
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("reason", ["hold", "refusal"])
def test_veto_scheduled_exactly_between_reading_and_request_start(reason):
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            a.backend.name = "gemini-live:gemini-live-1"
            await a._on_event(LiveEvent("transcript_in", text="这里是什么", final=True))
            a.dual.vision = AsyncMock(return_value="不该上传")
            original = a.dual.stage

            async def racing(stage, **kwargs):
                await original(stage, **kwargs)
                if stage == "reading":
                    if reason == "hold":
                        asyncio.get_running_loop().call_soon(s.note_frames_held, "secure")
                    else:
                        a.backend.q.put_nowait(LiveEvent("transcript_in", text="不要上传这个图", final=True))

            a.dual.stage = racing
            await a._on_event(request())
            await until(lambda: a.dual.job is None)
            assert "reading" in stages(s)
            assert not a.dual.vision.called and not a.dual.allowed
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("when", ["talk", "ready"])
def test_completion_during_client_handshake_cannot_reopen(when):
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            reached, resume = asyncio.Event(), asyncio.Event()
            send = a.dual.stage

            async def delayed(stage, **data):
                if stage == when:
                    reached.set()
                    await resume.wait()
                await send(stage, **data)

            a.dual.stage = delayed
            await a._on_event(request("talk", "你好") if when == "talk" else request())
            await asyncio.wait_for(reached.wait(), 1)
            await a._on_event(LiveEvent("turn_complete"))
            resume.set()
            await until(lambda: a.dual.job is None)
            await a._on_event(LiveEvent("audio_out", audio=b"late"))
            assert not a.dual.allowed and not audio(s)
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_no_tool_clarification_is_interruptible_on_next_voice():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="这是什么", final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"guess"))
            await a._on_event(LiveEvent("turn_complete"))
            assert not audio(s) and stages(s) == ["clarify"]
            a.dual.timeline.speech(1.38)
            await asyncio.sleep(0.02)
            assert a.dual.timeline.onset == 1.38 and stages(s) == ["clarify", "cancelled"]
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("event", ["turn_complete", "interrupted"])
def test_cannot_use_old_utterance_after_remote_end(event):
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="这是什么", final=True))
            await a._on_event(LiveEvent(event))
            await a._on_event(request())
            await until(lambda: not a.dual.job)
            assert not a.dual.allowed and "reading" not in stages(s)
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_new_source_frame_enforces_combined_budget_without_waiting_for_next_tick(monkeypatch):
    from freefall.live import gaze, gaze_crops

    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.4)
            p = a.dual.timeline.history[-1]
            await a.dual.cache.render(p)
            assert a.dual.cache.contains(p)
            for module in [gaze, gaze_crops]:
                monkeypatch.setattr(module, "MAX_BYTES", 2 * a.dual.timeline.size)
            await put(s, 2, 1.1, 0.4)
            assert a.dual.timeline.size == gaze.MAX_BYTES
            assert not a.dual.cache.contains(p)
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_unscheduled_crop_cannot_cross_reset():
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.4)
            cache, p = a.dual.cache, a.dual.timeline.history[-1]
            work = asyncio.create_task(cache.render(p))
            cache.clear()
            with pytest.raises(ValueError):
                await work
            assert not cache.contains(p)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "utterance,allowed",
    [
        ("这张图别发到云端", False),
        ("不要发图。" + "嗯" * 600 + "右边这是什么", False),
        ("这张图不要传到网上", False),
        ("这个请勿外传", False),
        ("请解释左边的图", False),
        ("左上角是什么", False),
        ("右下角这是什么", False),
        ("右边的图说了什么", True),
        ("请解释右上角的图", True),
    ],
)
def test_no_egress_on_refusal_or_conflicting_direction(utterance, allowed):
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.82)
            a.dual.timeline.speech(1.01)
            a.dual.vision = AsyncMock(return_value="右图")
            await a._on_event(LiveEvent("transcript_in", text=utterance, final=True))
            await a._on_event(request("single", "请解释这里"))
            await until(lambda: not a.dual.job)
            assert a.dual.vision.called is allowed and a.dual.allowed is allowed
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("text,allow", [("左边这两个区别是什么", False), ("左右这两个区别是什么", True)])
def test_comparison_checks_spoken_side(text, allow):
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.15)
            a.dual.timeline.speech(1.15)
            await put(s, 2, 1.14, 0.82)
            a.dual.vision = AsyncMock(return_value="比较")
            await a._on_event(request("compare", text))
            await until(lambda: not a.dual.job)
            assert a.dual.vision.called == allow
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_live1_protocol_only_mic_and_answer_no_unspoken_tool_text(monkeypatch):
    """Exercise the actual Gemini event parser and DeepSeek formatter with fake wires."""
    from freefall.providers import openai_compatible
    from freefall.providers.gemini_live import DEFAULT_BASE_URL, GeminiLiveSession

    async def run():
        received = asyncio.Queue()
        sent, reads = [], []
        ready = asyncio.Event()

        async def stub_sse(url, **options):
            reads.append(options["payload"]["messages"][-1]["content"][-1]["text"])
            await ready.wait()
            yield {"choices": [{"delta": {"content": "图里有一只贝壳"}, "finish_reason": "stop"}]}

        monkeypatch.setenv("FREEFALL_APP_KEYS", "DEEPSEEK_API_KEY,GEMINI_API_KEY")
        monkeypatch.setenv("DEEPSEEK_API_KEY", "fixture-only")
        monkeypatch.setattr(Config, "api_key", lambda *args: "gemini-fixture")
        monkeypatch.setattr(Config, "base_url", lambda *args: DEFAULT_BASE_URL)
        monkeypatch.setattr(GeminiLiveSession, "connect", AsyncMock())
        monkeypatch.setattr(GeminiLiveSession, "recv_message", AsyncMock(side_effect=received.get))
        monkeypatch.setattr(GeminiLiveSession, "_send_json", AsyncMock(side_effect=sent.append))
        monkeypatch.setattr(openai_compatible, "sse_json", stub_sse)
        s = session()
        await s.live_start(
            "gemini-live:gemini-live-1", speak=True, visual_gaze=True, dual_gaze=True, vision_model="deepseek-flash"
        )
        a = s.live
        try:
            await put(s, 1, 1, 0.22)
            s.media(HEADER.pack(2, 1.01, 1) + b"\x01\x30" * 960)
            await until(lambda: len(sent) > 0)
            await received.put({"serverContent": {"inputTranscription": {"text": "这里是什么", "finished": True}}})
            await received.put(
                {
                    "toolCall": {
                        "functionCalls": [
                            {
                                "name": "route_turn",
                                "id": "v1",
                                "args": {"kind": "single", "question": "这里是什么，额外编造的内容"},
                            }
                        ]
                    }
                }
            )
            await until(lambda: bool(reads))
            assert reads == ["这里是什么"]
            voice = {"serverContent": {"modelTurn": {"parts": [{"inlineData": {"data": "AAAAAA=="}}]}}}
            await received.put(voice)
            s.media(HEADER.pack(2, 1.17, 2) + bytes(1920))
            await until(lambda: len(sent) == 2 and a.dual.suppressed)
            assert not audio(s)
            ready.set()
            await until(lambda: a.dual.allowed)
            assert sent[-1]["toolResponse"]["functionResponses"][0]["response"]["answer"] == "图里有一只贝壳"
            await received.put(voice)
            await until(lambda: len(audio(s)) == 1)
            await received.put({"serverContent": {"turnComplete": True}})
            await until(lambda: not a.dual.allowed)
            assert not a.backend.frames_sent
            assert [list(item) for item in sent] == [["realtimeInput"], ["realtimeInput"], ["toolResponse"]]
            assert all(list(item["realtimeInput"]) == ["audio"] for item in sent[:-1])
            # The next turn is ordinary Gemini speech. No tool response, no
            # new image and no reference to the still-visible previous one.
            s.media(HEADER.pack(2, 1.50, 3) + b"\x01\x30" * 960)
            await until(lambda: len(sent) == 4)
            await received.put({"serverContent": {"inputTranscription": {"text": "Hello", "finished": True}}})
            await received.put(voice)
            await until(lambda: len(audio(s)) == 2)
            assert len(sent) == 4 and reads == ["这里是什么"]
            assert "clarify" not in stages(s)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("cancel", [False, True])
def test_deepseek_two_crops_wire_and_interruption(monkeypatch, cancel):
    """No live internet. Keep the provider, body, HTTP and SSE implementations intact."""
    import httpx

    from freefall.live.gaze_dual import make_vision
    from freefall.providers import _http

    async def run():
        calls, canceled = [], asyncio.Event()
        ready = asyncio.Event()

        async def handle(req):
            calls.append(req)
            try:
                await ready.wait()
            except asyncio.CancelledError:
                canceled.set()
                raise
            return httpx.Response(
                200,
                headers={"Content-Type": "text/event-stream"},
                text=(
                    'data: {"choices":[{"delta":{"role":"assistant","content":""},"finish_reason":null}]}\n\n'
                    'data: {"choices":[{"delta":{"content":"[1,2] 先红后蓝"},"finish_reason":"stop"}]}\n\n'
                    'data: {"choices":[],"usage":{"total_tokens":367}}\n\ndata: [DONE]\n\n'
                ),
            )

        async with httpx.AsyncClient(transport=httpx.MockTransport(handle)) as client:
            monkeypatch.setattr(_http, "client", lambda *args: client)
            monkeypatch.setenv("FREEFALL_APP_KEYS", "DEEPSEEK_API_KEY,GEMINI_API_KEY")
            monkeypatch.setenv("DEEPSEEK_API_KEY", "local-deepseek")
            monkeypatch.setenv("DASHSCOPE_API_KEY", "wrong-service")
            s = session()
            a = await start(s)
            try:
                a.dual.vision = make_vision(False)
                await put(s, 1, 1.0, 0.2, "red")
                a.dual.timeline.speech(1.20)
                a.dual.timeline.reference(1.23)
                await put(s, 2, 1.21, 0.82, "blue")
                await a._on_event(request("compare", "这两个有什么区别"))
                await until(lambda: len(calls) == 1)
                req = calls[0]
                assert str(req.url) == "https://api.deepseek.com/chat/completions"
                assert req.headers["authorization"] == "Bearer local-deepseek"
                payload = json.loads(req.content)
                assert payload["model"] == "deepseek-flash"
                assert payload["thinking"] == {"type": "disabled"}
                left, right, question = payload["messages"][-1]["content"]
                assert question["text"] == "这两个有什么区别"
                guide = payload["messages"][0]["content"]
                assert "指代词" in guide and "图1" in guide and "图2" in guide
                assert "-210 ms" in guide and "+0 ms" in guide
                assert [x["image_url"]["url"] for x in [left, right]] == [
                    a.dual.cache.crop(p).data_url() for p in a.dual.timeline.history
                ]
                assert not any(p.frame.data_url() in str(payload) for p in a.dual.timeline.history)
                await a._on_event(LiveEvent("audio_out", audio=b"premature"))
                assert not audio(s) and not a.dual.allowed
                if cancel:
                    await a._on_event(LiveEvent("interrupted"))
                    await until(canceled.is_set)
                ready.set()
                await until(lambda: a.dual.job is None)
                assert len(calls) == 1 and a.dual.allowed == (not cancel)
                if not cancel:
                    assert a.backend.results[-1][1]["answer"] == "先红后蓝"
            finally:
                await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    ("text", "kind"),
    [
        ("What's this?", "single"),
        ("这是什么？", "single"),
        ("What are these two?", "compare"),
        ("Don't send this picture", None),
        ("不要上传这个 chart", None),
        ("Hello!", None),
        ("刚刚那个图是什么", "past"),
    ],
)
def test_local_veto_and_language(text, kind):
    from freefall.live.gaze_dual import visual_kind

    assert visual_kind(text) == kind


def test_session_never_reuses_a_previous_turn_or_ignores_wrong_destination():
    async def run():
        s = session()
        for bad in ("other", None):
            with pytest.raises(LiveStartError):
                await s.live_start(visual_gaze=True, dual_gaze=True, vision_model=bad)
        a = await start(s)
        try:
            await put(s, 1, 1, 0.3)
            a.dual.timeline.speech(1.01)
            a.dual.vision = AsyncMock(return_value="blue")
            await a._on_event(request("single", "What's this?"))
            await until(lambda: a.dual.allowed)
            await a._on_event(LiveEvent("turn_complete"))
            a.dual.timeline.speech(1.1)
            await a._on_event(request(cid="fresh"))
            await until(lambda: "clarify" in stages(s))
            assert a.dual.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_owned_guide_socket_handshake_and_stop():
    """Exercise the full app-to-brain contract over a local test socket."""
    from ws_test_server import APP_OWNER_TOKEN, owner_fields, socket_dir, ws_connection

    from freefall.server import Hub

    async def run():
        hub = Hub(
            Config(provider="fake:scripted", decider="local", live_provider="fake:fixture"), owner_token=APP_OWNER_TOKEN
        )
        with socket_dir() as tmp:
            async with ws_connection(hub.websocket, tmp + "/ws") as ws:

                async def event(name, **data):
                    await ws.send(json.dumps({"type": name, "data": data}))

                async def read(name):
                    async with asyncio.timeout(3):
                        while True:
                            env = json.loads(await ws.recv())
                            if env["type"] == name:
                                return env["data"]

                await event(
                    "session.create",
                    mode="guide",
                    modes=["dry-run", "guide"],
                    capture="screen",
                    drive_consent=False,
                    capabilities=["live", "gaze.read_only"],
                    **owner_fields(),
                )
                assert (await read("session.created"))["gaze_live"]
                await event("live.start", visual_gaze=True, dual_gaze=True, vision_model="deepseek-flash")
                reply = await read("live.state")
                assert reply["on"] and reply["dual_gaze"] and reply["vision_model"] == "deepseek-flash"
                await event("input.text.append", text="ignored")
                assert (await read("error"))["code"] == "gaze_read_only"
                await event("live.stop")
                assert not (await read("live.state"))["on"]

    asyncio.run(run())


@pytest.mark.parametrize("op", ["observe", "decide", "act", "set_mode", "run_task"])
def test_dedicated_gaze_socket_excludes_local_control_even_between_turns(op):
    async def run():
        s = session()
        await s.create({"mode": "guide", "modes": ["guide"], "capabilities": ["live", "gaze.read_only"]})
        await put(s, 1, 0.1, None)

        # Any accidental fallthrough would fail immediately, never reach an
        # actual control, capture or provider operation.
        async def refused():
            with pytest.raises(ValueError, match="read.only"):
                await s.call(op)

        try:
            await refused()
            await start(s)
            await refused()
            await s.live_stop()
            await refused()
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_dedicated_gaze_socket_never_reuses_late_mic_for_push_to_talk():
    async def run():
        s = session()
        await s.create({"mode": "guide", "modes": ["guide"], "capabilities": ["live", "gaze.read_only"]})
        with pytest.raises(LiveStartError):
            await s.live_start()
        a = await start(s)
        closing, resume = asyncio.Event(), asyncio.Event()
        close = a.close

        async def delay():
            closing.set()
            await resume.wait()
            await close()

        a.close = delay
        task = asyncio.create_task(s.live_stop())
        try:
            await asyncio.wait_for(closing.wait(), timeout=1)
            s.media(HEADER.pack(2, 1.0, 1) + bytes(1920))
            assert not s.audio and s.early is None
            await s.receive(json.dumps({"type": "input.text.append", "data": {"text": "test"}}))
            assert json.loads(s.ws.send.await_args.args[0])["data"]["code"] == "gaze_read_only"
        finally:
            resume.set()
            await task
        assert await s.call("stop") == {"stopped": True}

    asyncio.run(run())


@pytest.mark.parametrize(
    "utterance",
    [
        "Hello!",
        "Hello there!",
        "你好，能听到我吗",
        "这个月有几天",
        "这个问题你怎么看",
        "What did you mean by that?",
        "How are you doing today?",
        "Thanks for that!",
        "Can you repeat what you said earlier?",
        "这里的天气怎么样",
        "这个星期几天上班",
        "别看屏幕，直接回答一加一",
        "How do I take a screenshot?",
        "什么是屏幕刷新率",
    ],
)
def test_plain_voice_flows_without_a_tool_or_a_look(utterance):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.dual.vision = AsyncMock()
            a.dual.timeline.speech(1)
            await a._on_event(LiveEvent("transcript_in", text=utterance, final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"ordinary"))
            assert len(audio(s)) == 1  # no wait for a frame, crop, tool or turnComplete
            await a._on_event(LiveEvent("transcript_out", text="reply"))
            assert a.agent_text == "reply"
            await a._on_event(LiveEvent("turn_complete"))
            await a._on_event(LiveEvent("audio_out", audio=b"stale"))
            assert len(audio(s)) == 1 and not a.dual.vision.called
            assert not stages(s) and not a.backend.results
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("words,hear", [("Hello", True), ("What's this?", False), ("这个是什么", False)])
def test_early_audio_is_bound_to_its_own_utterance(words, hear):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.vision = AsyncMock()
            a.dual.timeline.speech(1)
            await a._on_event(LiveEvent("audio_out", audio=b"early"))
            assert not audio(s)
            await a._on_event(LiveEvent("transcript_in", text=words, final=True))
            assert bool(audio(s)) is hear
            await a._on_event(LiveEvent("turn_complete"))
            assert ("clarify" in stages(s)) != hear
            assert not a.dual.vision.called
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_misdirected_greeting_never_uses_visible_frame():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.dual.vision = AsyncMock()
            await put(s, 1, 1, 0.4)
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="Hello!", final=True))
            await a._on_event(request("single", "这里是什么"))
            await until(lambda: a.dual.job is None)
            assert a.backend.results[-1][1] == {"ok": True, "mode": "talk"}
            await a._on_event(LiveEvent("audio_out", audio=b"hi"))
            assert len(audio(s)) == 1 and stages(s) == ["talk"]
            a.dual.vision.assert_not_awaited()
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_untranscribed_answer_does_not_request_gaze_or_leak_to_next_turn():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.timeline.speech(1)
            await a._on_event(LiveEvent("audio_out", audio=b"unknown"))
            await a._on_event(LiveEvent("turn_complete"))
            assert not stages(s) and not audio(s)
            a.dual.timeline.speech(2)
            await a._on_event(LiveEvent("transcript_in", text="Hello", final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"new"))
            assert len(audio(s)) == 1 and audio(s)[0].endswith(b"new")
        finally:
            await s.live_stop()

    asyncio.run(run())


async def voice_hold(s):
    await s.receive(
        json.dumps(
            {"type": "client.state", "data": {"frames_held": "cannot check focused field", "gaze_voice_only": True}}
        )
    )


def test_explicit_voice_only_discards_pixels_but_keeps_audio_and_fences_the_gap():
    async def run():
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_audio = AsyncMock()
            a.dual.vision = AsyncMock(return_value="new image")
            await put(s, 1, 1, 0.3)
            await voice_hold(s)
            assert s.ring.newest() is None and not a.dual.timeline.history
            assert s._validated_jpeg is None and s.ring.seq == 1
            pcm = b"\x01\x30" * 960
            s.media(HEADER.pack(2, 1.1, 1) + pcm)
            await voice_hold(s)  # repeated publication must not reset conversation
            await until(lambda: a.backend.send_audio.called)
            await a._on_event(LiveEvent("transcript_in", text="Hello!", final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"hi"))
            assert len(audio(s)) == 1 and not stages(s)
            await a._on_event(LiveEvent("turn_complete"))
            s.media(HEADER.pack(2, 2.0, 2) + pcm)
            s.note_frames_held(None)
            await put(s, 2, 2.01, 0.32)
            await a._on_event(LiveEvent("transcript_in", text="这是什么", final=True))
            await a._on_event(request())
            await until(lambda: a.dual.job is None)
            a.dual.vision.assert_not_awaited()
            await a._on_event(LiveEvent("turn_complete"))
            await put(s, 3, 3, 0.8)
            s.media(HEADER.pack(2, 3.04, 3) + pcm)  # first post-gap sample was at 3.02
            await a._on_event(LiveEvent("transcript_in", text="这里是什么", final=True))
            await a._on_event(request(cid="new"))
            await until(lambda: a.dual.allowed)
            assert [i.seq for i in a.dual.vision.await_args.args[1]] == [3]
            await a._on_event(LiveEvent("turn_complete"))
            s.media(HEADER.pack(2, 4.01, 4) + pcm)
            await a._on_event(LiveEvent("transcript_in", text="刚才你说什么", final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"chat"))
            assert len(audio(s)) == 2 and a.dual.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_voice_only_interrupts_pending_image_and_keeps_old_answer_silent():
    async def run():
        s = session()
        a = await start(s)
        try:
            gate = asyncio.Event()

            async def waiting(*_):
                await gate.wait()
                return "stale"

            a.dual.vision = AsyncMock(side_effect=waiting)
            await put(s, 1, 1, 0.3)
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="这是什么", final=True))
            await a._on_event(request())
            await until(lambda: a.dual.vision.called)
            await voice_hold(s)
            gate.set()
            await until(lambda: a.backend.results)
            await a._on_event(LiveEvent("audio_out", audio=b"late image"))
            assert not audio(s) and "ready" not in stages(s)
            assert not a.dual.timeline.history and s.ring.newest() is None
            await a._on_event(LiveEvent("turn_complete"))
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_quiet_gap_or_stale_image_does_not_disable_chat():
    async def run():
        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1.0, 0.3)
            a.dual.cache.render = AsyncMock()
            a.dual.timeline.speech(1.05)
            a.dual.timeline.speech(1.8)
            await a._on_event(LiveEvent("transcript_in", text="Hello", final=True))
            s.ring.newest().t -= 2
            await until(lambda: not a.dual.timeline.history)
            await a._on_event(LiveEvent("audio_out", audio=b"reply"))
            assert len(audio(s)) == 1 and not stages(s)
            a.dual.cache.render.assert_not_called()
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("first", ["Hello", "你好", "能听到吗？"])
def test_short_check_in_can_stream_before_the_final_transcription(first):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.timeline.speech(1)
            await a._on_event(LiveEvent("transcript_in", text=first))
            await a._on_event(LiveEvent("audio_out", audio=b"natural"))
            assert len(audio(s)) == 1 and not stages(s)
            await a._on_event(LiveEvent("interrupted"))
            await a._on_event(LiveEvent("audio_out", audio=b"late", interrupted_tail=True))
            assert len(audio(s)) == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def review_events(s):
    return [
        json.loads(c.args[0])["data"]
        for c in s.ws.send.await_args_list
        if isinstance(c.args[0], str) and json.loads(c.args[0])["type"] == "live.gaze_review"
    ]


async def review_switch(s, token=123):
    await s.receive(json.dumps({"type": "live.gaze", "data": {"review": token}}))
    await asyncio.sleep(0)


@pytest.mark.parametrize("mode", ["off", "single", "gap", "unclear", "http", "compare", "late", "off_again", "chat"])
def test_gaze_review_owner_opt_in_only_exact_attempts_and_safe_diagnostics(mode):
    from freefall.providers.base import ProviderError

    async def run():
        s = session()
        a = await start(s)
        try:
            if mode != "off":
                await review_switch(s)
            if mode == "off_again":
                await review_switch(s, 0)
            seen = []

            async def vision(question, images):
                seen.extend(images)
                if mode == "http":
                    raise ProviderError("Private provider details", status=429)
                return "NEED_FOCUS" if mode == "unclear" else "[1] 访问量"

            a.dual.vision = vision
            await put(s, 1, 1, None if mode == "gap" else 0.2, "red")
            if mode == "compare":
                await put(s, 2, 1.14, 0.8, "blue")
            a.dual.timeline.speech(1.024)
            a.dual.timeline.reference(1.03)
            if mode == "late":
                await review_switch(s, 456)
            words = "这两个有什么区别" if mode == "compare" else "这是啥？"
            if mode == "chat":
                words = "Hello"
            await a._on_event(LiveEvent("transcript_in", text=words, final=True))
            if mode != "chat":
                await a._on_event(request("compare" if mode == "compare" else "single", words))
                await until(lambda: a.dual.job is None)
            if a.dual.allowed or mode == "chat":
                await a._on_event(LiveEvent("transcript_out", text="回答"))
                await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0.02)
            packets = [d for d in review_events(s) if d["stage"] != "attached"]
            if mode in ("off", "late", "off_again"):
                assert not packets
                return
            assert packets and all(d["token"] == 123 and d["turn"] == 1 for d in packets)
            assert "Private provider" not in str(packets)
            assert "jpeg" not in str(a.backend.results)
            if mode == "chat":
                assert not seen and all(not d.get("pictures") for d in packets)
                assert any(d["stage"] == "talk" for d in packets)
                return
            assert any(d.get("question") == words for d in packets)
            images = [p for d in packets for p in d.get("pictures", [])]
            if mode == "gap":
                assert not images and not seen
                assert packets[-1]["reason"] == "no_frame"
                return
            assert len(images) == (2 if mode == "compare" else 1)
            assert [p["jpeg"] for p in images] == [f.b64() for f in seen]
            assert images[0]["seq"] == 1 and images[0]["x"] == 0.2
            assert images[0]["eye"] == 1.02 and images[0]["screen"] == 1
            assert any(d.get("word") == 1.03 and d.get("onset") == 1.024 for d in packets)
            if mode in ("unclear", "http"):
                assert packets[-1]["reason"] == ("need_focus" if mode == "unclear" else "http_429")
                return
            assert any(d.get("answer") == "访问量" and d["cited"] == [1] for d in packets)
            assert any(d.get("reply") == "回答" for d in packets)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "case",
    [
        "这是啥",
        "这是什么？",
        "这啥？",
        "What's this?",
        "partial",
        "decline",
        "gap",
        "hello",
        "late_tool",
        "barge",
        "hold",
        "duplicate_end",
        "tool",
    ],
)
def test_short_visual_question_recovery_once_and_interruptible(case):
    async def run():
        s = session()
        a = await start(s)
        try:
            await review_switch(s)
            text = {"decline": "不要发图，这是啥", "hello": "Hello"}.get(
                case, case if "这" in case or "?" in case else "这是啥"
            )
            await put(s, 1, 1, None if case == "gap" else 0.21, "blue")
            await put(s, 2, 1.15, None if case == "gap" else 0.82, "red")  # page at the end of speech
            a.dual.timeline.speech(1.02)
            await a._on_event(LiveEvent("transcript_in", text=text, final=case != "partial"))
            if case == "hold":
                a.dual.pause_images()
            seen, release = [], asyncio.Event()
            a.backend.send_text = AsyncMock()

            async def read(question, images):
                seen.append((question, images[0].seq))
                await release.wait()
                return "[1] 图表"

            a.dual.vision = read
            if case == "tool":
                await a._on_event(request(question=text))
                await until(lambda: seen)
                release.set()
                await until(lambda: a.dual.allowed)
            await a._on_event(LiveEvent("audio_out", audio=b"guess"))
            await a._on_event(LiveEvent("turn_complete"))
            if case in ("partial", "decline", "gap", "hello", "hold"):
                await asyncio.sleep(0.04)
                assert not seen and not a.backend.send_text.called
                return
            if case == "tool":
                assert len(seen) == 1 and not a.backend.send_text.called
                return
            assert not audio(s)
            await until(lambda: seen)
            if case == "barge":
                a.dual.timeline.speech(1.38)
            if case == "late_tool":
                await a._on_event(request(question=text))
            if case == "duplicate_end":
                await a._on_event(LiveEvent("turn_complete"))
            release.set()
            await until(lambda: a.dual.job is None)
            assert seen == [(text, 1)]
            if case == "barge":
                assert not a.backend.send_text.called
                return
            assert a.backend.send_text.await_count == 1
            reply = a.backend.send_text.await_args.args[0]
            assert "图表" in reply and "jpeg" not in reply
            await a._on_event(LiveEvent("audio_out", audio=b"safe"))
            await a._on_event(LiveEvent("turn_complete"))
            assert len(audio(s)) == 1 and len(seen) == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_review_acoustic_start_visible_without_transcript_and_revoke_is_immediate():
    async def run():
        s = session()
        a = await start(s)
        try:
            await review_switch(s)
            a.dual.accept_audio(1.0, b"\x01\x30" * 960)
            await asyncio.sleep(0.01)
            assert [p["stage"] for p in review_events(s)] == ["attached", "voice"]
            a.dual.review.note("request", question="Private value")
            await review_switch(s, 0)
            await asyncio.sleep(0.01)
            assert "Private value" not in str(review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_review_does_not_admit_an_unowned_socket_or_export_provider_secrets(monkeypatch):
    async def run():
        s = session()
        a = await start(s)
        try:
            s.owner = False
            await review_switch(s)
            a.dual.timeline.speech(0.1)
            a.dual.review.note("transcript", question="must not appear")
            assert not review_events(s)
            s.owner = True
            await review_switch(s, 456)
            a.dual.timeline.speech(1)
            a.dual.review.note("vision", answer="fake_key_abcdefghijk")
            await asyncio.sleep(0.01)
            assert "fake_key_abcdefghijk" not in str(review_events(s))
            assert any("[redacted]" in p.get("answer", "") for p in review_events(s))
        finally:
            await s.live_stop()

    monkeypatch.setenv("DEEPSEEK_API_KEY", "fake_key_abcdefghijk")
    asyncio.run(run())


@pytest.mark.parametrize(
    "order", ["late", "end_first", "provider_end", "no_tool", "refused", "lost", "switched", "hello", "interrupted"]
)
def test_gemini_wire_transcription_order_is_not_the_gaze_clock(monkeypatch, order):
    """Exercise provider JSON, local audio clock, old/new frames, real tool routing and request formatting."""
    from freefall.providers import openai_compatible
    from freefall.providers.gemini_live import DEFAULT_BASE_URL, GeminiLiveSession

    async def run():
        received = asyncio.Queue()
        sent, reads = [], []
        ready = asyncio.Event()

        async def stub_sse(url, **options):
            reads.append(options["payload"]["messages"][-1]["content"][-1]["text"])
            await ready.wait()
            yield {"choices": [{"delta": {"content": "图里有一只贝壳"}, "finish_reason": "stop"}]}

        monkeypatch.setenv("FREEFALL_APP_KEYS", "DEEPSEEK_API_KEY,GEMINI_API_KEY")
        monkeypatch.setenv("DEEPSEEK_API_KEY", "fixture-only")
        monkeypatch.setattr(Config, "api_key", lambda *args: "gemini-fixture")
        monkeypatch.setattr(Config, "base_url", lambda *args: DEFAULT_BASE_URL)
        monkeypatch.setattr(GeminiLiveSession, "connect", AsyncMock())
        monkeypatch.setattr(GeminiLiveSession, "recv_message", AsyncMock(side_effect=received.get))
        monkeypatch.setattr(GeminiLiveSession, "_send_json", AsyncMock(side_effect=sent.append))
        monkeypatch.setattr(openai_compatible, "sse_json", stub_sse)
        s = session()
        await s.live_start(
            "gemini-live:gemini-live-1", speak=True, visual_gaze=True, dual_gaze=True, vision_model="deepseek-flash"
        )
        a = s.live
        try:
            await review_switch(s)
            ready.set()
            await put(s, 1, 1, 0.22, "blue")
            s.media(HEADER.pack(2, 1.01, 1) + b"\x01\x30" * 960)
            await until(lambda: bool(sent))
            question = "Hello" if order == "hello" else "这是啥"

            def words(text, done):
                return {"serverContent": {"inputTranscription": {"text": text, "finished": done}}}

            tool = {
                "toolCall": {
                    "functionCalls": [
                        {"name": "route_turn", "id": "wire", "args": {"kind": "single", "question": "这是啥"}}
                    ]
                }
            }
            end = {"serverContent": {"turnComplete": True}}
            voice = {"serverContent": {"modelTurn": {"parts": [{"inlineData": {"data": "AAAAAA=="}}]}}}
            await received.put(words(question, False))
            if order in ("no_tool", "switched", "hello"):
                await received.put(voice)
                await received.put(end)
            else:
                await received.put(tool)
                if order == "end_first":
                    await received.put(end)
                if order == "interrupted":
                    await received.put({"toolCallCancellation": {"ids": ["wire"]}})
            # A new screen while waiting. Only the first frame can be used.
            await asyncio.sleep(0.55)
            await put(s, 2, 1.56, 0.78, "red")
            assert not reads
            if order == "switched":
                s.media(HEADER.pack(2, 1.6, 2) + b"\x01\x30" * 960)
            if order == "lost":
                a.dual.pause_images()
            if order != "provider_end":
                await received.put(words("，不要发图" if order == "refused" else "", True))
            if order in ("refused", "lost", "switched", "hello", "interrupted", "provider_end"):
                if order == "provider_end":
                    await until(lambda: a.dual.job is None)
                await asyncio.sleep(0.06)
                assert not reads
                if order == "hello":
                    assert audio(s)
                return
            await until(lambda: bool(reads))
            await until(lambda: a.dual.allowed)
            assert [p["pictures"][0]["seq"] for p in review_events(s) if p["stage"] == "request"] == [1]
            assert not audio(s)
            await received.put(voice)
            await received.put(end)
            await until(lambda: bool(audio(s)))
            assert reads == ["这是啥"]
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_live_daily_conversation_across_reopens_only_sends_the_current_visual_question():
    async def one_cycle(cycle):
        s = session()
        a = await start(s)
        try:
            await review_switch(s, 50 + cycle)
            reads = []

            async def read(q, images):
                reads.append((q, [im.seq for im in images]))
                return "[1] 图表"

            a.dual.vision = read
            a.backend.send_text = AsyncMock()
            for index, text in enumerate(["Hello", "这是啥", "你刚刚说什么", "这个是什么意思", "谢谢"]):
                at = index + 1.0
                await put(s, index + 1, at, 0.2 if index == 1 else 0.8)
                a.dual.timeline.speech(at + 0.02)
                await asyncio.sleep(0.04)  # let the client clock advance past the synthetic exposure
                await a._on_event(LiveEvent("transcript_in", text=text, final=True))
                if index == 1:
                    await a._on_event(LiveEvent("audio_out", audio=b"unverified"))
                    await a._on_event(LiveEvent("turn_complete"))
                    await until(lambda: a.dual.allowed)
                if index == 3:
                    await a._on_event(request(question=text, cid="second"))
                    await until(lambda: a.dual.allowed)
                await a._on_event(LiveEvent("audio_out", audio=b"spoken"))
                await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0)
            assert reads == [("这是啥", [2]), ("这个是什么意思", [4])]
            assert len(audio(s)) == 5 and all(packet.endswith(b"spoken") for packet in audio(s))
            assert [e["turn"] for e in review_events(s) if e["stage"] == "request"] == [2, 4]
        finally:
            await s.live_stop()

    async def run():
        for cycle in range(3):
            await one_cycle(cycle)

    asyncio.run(run())


@pytest.mark.parametrize("problem", ["speech_stale", "screen_stale", "transcript_pending"])
def test_visual_diagnostic_survives_a_missing_tool_without_sending_an_image(monkeypatch, problem):
    from freefall.live import gaze_dual

    monkeypatch.setattr(gaze_dual, "FINAL_GRACE", 0.05)

    async def run():
        s = session()
        a = await start(s)
        try:
            a.dual.vision = AsyncMock()
            await review_switch(s)
            if problem != "screen_stale":
                await put(s, 1, 1, 0.25)
            a.dual.timeline.speech(1.01)
            await a._on_event(LiveEvent("transcript_in", text="这是啥", final=problem != "transcript_pending"))
            if problem == "speech_stale":
                await put(s, 2, 4, 0.75)
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0.1)
            a.dual.vision.assert_not_awaited()
            assert review_events(s)[-1].get("reason") == problem
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["missing", "partial", "hello", "interrupted", "normal", "hold", "late", "muted"])
def test_visual_turn_does_not_need_a_provider_end_marker(monkeypatch, case):
    async def run():
        from freefall.live import gaze_dual

        monkeypatch.setattr(gaze_dual, "ROUTE_GRACE", 0.055, raising=False)
        monkeypatch.setattr(gaze_dual, "OUTPUT_GRACE", 0.065, raising=False)
        monkeypatch.setattr(gaze_dual, "FINAL_GRACE", 0.05)
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.speak = case != "muted"
            await put(s, 1, 1.0, 0.21)
            a.dual.timeline.speech(1.02)
            a.backend.send_text = AsyncMock()
            a.dual.vision = AsyncMock(return_value="[1] 这是折线图")
            text = "hello" if case == "hello" else "这是啥"
            await a._on_event(LiveEvent("transcript_in", text=text, final=case != "partial"))
            if case in ("normal", "late", "muted"):
                await a._on_event(request(question=text))
                await until(lambda: a.dual.allowed)
                if case == "normal":
                    await a._on_event(LiveEvent("audio_out", audio=b"reply"))
                elif case == "muted":
                    await a._on_event(LiveEvent("transcript_out", text="回答"))
                await a._on_event(LiveEvent("turn_complete"))
            if case == "interrupted":
                await a._on_event(LiveEvent("interrupted"))
            if case == "hold":
                a.dual.pause_images()
            await asyncio.sleep(0.24)
            answers = [
                json.loads(c.args[0])["data"]["text"]
                for c in s.ws.send.await_args_list
                if isinstance(c.args[0], str)
                and json.loads(c.args[0])["type"] == "live.transcript"
                and json.loads(c.args[0])["data"]["role"] == "agent"
            ]
            if case in ("missing", "late"):
                assert answers == ["这是折线图"]
                assert stages(s).count("ready") == 1
                assert a.backend.send_text.await_count == int(case == "missing")
                await a._on_event(request(question=text, cid="late"))
                await a._on_event(LiveEvent("turn_complete"))
                await a._on_event(LiveEvent("audio_out", audio=b"late"))
                assert not audio(s)
            if case in ("partial", "hold"):
                assert stages(s).count("clarify") == 1
                await a._on_event(LiveEvent("turn_complete"))
                assert stages(s).count("clarify") == 1
            if case in ("normal", "muted", "hello", "interrupted"):
                assert "这是折线图" not in answers and "clarify" not in stages(s)
            assert a.dual.vision.await_count == int(case in ("missing", "normal", "late", "muted"))
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["empty_end", "new_voice", "privacy", "local_word", "no_word", "chat"])
def test_visual_feedback_stays_on_its_own_turn(monkeypatch, case):
    async def run():
        from freefall.live import gaze_dual

        monkeypatch.setattr(gaze_dual, "ROUTE_GRACE", 0.04)
        monkeypatch.setattr(gaze_dual, "OUTPUT_GRACE", 0.09)
        monkeypatch.setattr(gaze_dual, "WORD_GRACE", 0.05, raising=False)
        s = session()
        a = await start(s)
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_text = AsyncMock()
            a.dual.vision = AsyncMock(return_value="[1] visual result")
            await put(s, 1, 1.0, 0.2)
            a.dual.accept_audio(1.02, b"\x01\x30" * 960)
            if case != "no_word":
                a.dual.receive({"reference": 1.02})
            if case in ("local_word", "no_word", "chat"):
                if case == "chat":
                    await a._on_event(LiveEvent("transcript_in", text="刚才你说什么", final=True))
                await asyncio.sleep(0.16)
                assert stages(s) == (["clarify"] if case == "local_word" else [])
                a.dual.vision.assert_not_called()
                return
            await a._on_event(LiveEvent("transcript_in", text="这是啥", final=True))
            await until(lambda: a.dual.allowed)
            if case == "new_voice":
                a.dual.timeline.speech(1.25)
            elif case == "privacy":
                a.dual.pause_images()
            else:
                # Original turn ends just after a recovered result was sent.
                await a._on_event(LiveEvent("turn_complete"))
                await a._on_event(LiveEvent("audio_out", audio=b"answer"))
                await a._on_event(LiveEvent("turn_complete"))
                await a._on_event(LiveEvent("audio_out", audio=b"tail"))
            await asyncio.sleep(0.15)
            assert "caption" not in stages(s)
            assert len(audio(s)) == int(case == "empty_end")
            assert a.dual.vision.await_count == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("case", ["blip", "barge", "after", "remote", "muted"])
def test_playback_glitch_is_not_an_immediate_new_turn(case):
    async def run():
        s = session()
        a = await start(s)
        try:
            a.speak = case != "muted"
            d = a.dual
            pcm = b"\x01\x30" * 960
            d.accept_audio(1.0, pcm)
            await a._on_event(LiveEvent("transcript_in", text="Hello", final=True))
            await a._on_event(LiveEvent("audio_out", audio=b"\x01\x21" * 24000))
            old = d.version
            if case == "after":
                a.playing_until = s.clock.now() - 2
            assert d.accept_audio(1.5, pcm)
            if case in ("muted", "after"):
                assert d.version > old
                return
            if case == "remote":
                await a._on_event(LiveEvent("interrupted"))
                assert not d.allowed
                return
            if case == "barge":
                assert d.accept_audio(1.54, pcm)
                assert d.version > old and not d.allowed and d.timeline.onset == 1.5
                return
            assert d.accept_audio(1.54, bytes(len(pcm)))
            assert d.version == old and d.allowed
            await a._on_event(LiveEvent("audio_out", audio=b"continuation"))
            assert audio(s)[-1].endswith(b"continuation")
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("order", ["tool", "end_first", "no_tool", "hold", "decline"])
def test_look_is_prepared_locally_and_late_final_uses_its_original_frame(order):
    async def run():
        s = session()
        a = await start(s)
        d = a.dual
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_text = AsyncMock()
            d.vision = AsyncMock(return_value="[1] 这是折线图")
            await review_switch(s)
            await put(s, 17, 1.0, 0.23)
            d.accept_audio(1.02, b"\x01\x30" * 960)
            text = "这是啥"
            if order != "end_first":
                await a._on_event(LiveEvent("transcript_in", text=text))
            if order != "no_tool":
                await a._on_event(request(question=text))
            if order == "end_first":
                await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0.15)
            assert not d.vision.called
            prepared = [e for e in review_events(s) if e["stage"] == "candidate"]
            assert prepared and prepared[0]["candidate_seq"] == 17
            assert not any("pictures" in e for e in review_events(s))
            if order == "hold":
                d.pause_images()
            await put(s, 18, 1.7, 0.83)
            await asyncio.sleep(0.65)
            await put(s, 19, 2.40, 0.83)
            await asyncio.sleep(0.65)
            assert not d.vision.called
            await a._on_event(LiveEvent("transcript_in", text="不要发图" if order == "decline" else text, final=True))
            if order in ("hold", "decline"):
                await asyncio.sleep(0.3)
                assert not d.vision.called
                return
            await until(lambda: "ready" in stages(s))
            await a._on_event(request(question=text, cid="duplicate"))
            await asyncio.sleep(0.04)
            assert d.vision.await_count == 1
            image = d.vision.await_args.args[1][0]
            assert image.seq == 17 and image.meta["gaze_stamp"]
            assert [e["pictures"][0]["seq"] for e in review_events(s) if "pictures" in e] == [17]
            results = [
                json.loads(c.args[0])["data"]
                for c in s.ws.send.await_args_list
                if isinstance(c.args[0], str) and json.loads(c.args[0])["type"] == "live.gaze_stage"
            ]
            assert any(e.get("answer") == "这是折线图" for e in results)
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("scenario", ["end_before_text", "expired", "privacy", "cutoff", "no_chain"])
def test_end_before_first_transcript_is_bounded_and_never_guesses(monkeypatch, scenario):
    async def run():
        from freefall.live import gaze_dual

        monkeypatch.setattr(gaze_dual, "FINAL_GRACE", 0.14)
        s = session()
        a = await start(s)
        d = a.dual
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_text = AsyncMock()
            d.vision = AsyncMock(return_value="[1] 曲线图")
            await review_switch(s)
            await put(s, 1, 1, 0.24)
            d.accept_audio(1.02, b"\x01\x30" * 960)
            if scenario == "no_chain":
                await a._on_event(LiveEvent("transcript_in", text="不要发图"))
            await a._on_event(LiveEvent("turn_complete"))
            # A fresh heartbeat already spans the 1.02 s speech onset.
            await put(s, 2, 1.06, None)
            if scenario == "expired":
                await asyncio.sleep(0.17)
            if scenario == "privacy":
                await voice_hold(s)
            if scenario == "cutoff":
                await a._on_event(LiveEvent("interrupted"))
            await a._on_event(LiveEvent("transcript_in", text="这是啥", final=True))
            await asyncio.sleep(0.09)
            if scenario != "end_before_text":
                assert not d.vision.called
                return
            assert d.vision.await_count == 1 and d.allowed
            await a._on_event(LiveEvent("audio_out", audio=b"model audio"))
            await a._on_event(LiveEvent("audio_out", audio=b"second packet"))
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0.02)
            assert len(audio(s)) == 2
            trace = [p["stage"] for p in review_events(s)]
            assert trace.count("first_audio") == 1
            assert trace.index("request") < trace.index("vision") < trace.index("first_audio") < trace.index("spoken")
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("revoke", [False, True])
def test_missing_tool_waits_for_delayed_eye_but_not_a_later_display(revoke):
    async def run():
        s = session()
        a = await start(s)
        d = a.dual
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            a.backend.send_text = AsyncMock()
            d.vision = AsyncMock(return_value="[1] A")
            await put(s, 1, 1.0, None)
            d.accept_audio(1.02, b"\x01\x30" * 960)
            await put(s, 2, 1.12, None)
            await a._on_event(LiveEvent("transcript_in", text="这是什么", final=True))
            await a._on_event(LiveEvent("turn_complete"))
            await asyncio.sleep(0.04)
            assert not d.vision.called
            if revoke:
                await voice_hold(s)
            await evidence(s, 1, 1.0, 0.25)
            await asyncio.sleep(0.11)
            if revoke:
                assert not d.vision.called
            else:
                assert d.vision.await_count == 1
                assert d.vision.await_args.args[1][0].seq == 1
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize(
    "case",
    [
        "question",
        "unconfirmed",
        "conflict",
        "cut",
        "hold",
        "decline",
        "talk",
        "fragment",
        "stalled",
        "tool_only",
        "wrong_turn",
        "no_tool",
        "noise",
        "repeat",
    ],
)
def test_short_question_confirmation_and_unsent_candidate(monkeypatch, case):
    from freefall.live import gaze_dual

    async def run():
        monkeypatch.setattr(gaze_dual, "FINAL_GRACE", 0.54)
        s = session()
        a = await start(s)
        d = a.dual
        try:
            a.backend.name = "gemini-live:gemini-live-1"
            await review_switch(s)
            d.vision = AsyncMock(return_value="[1] 蓝图")
            speech, silence = b"\x01\x30" * 960, bytes(1920)
            if case == "noise":
                d.accept_audio(0.01, speech)
                for i in range(1, 24):
                    d.accept_audio(0.01 + i * 0.04, silence)
            if case == "wrong_turn":
                d.accept_audio(0.01, speech)
                await a._on_event(LiveEvent("transcript_in", text="不要发图"))
            await put(s, 289, 1, 0.25)
            for i in range(6):
                d.accept_audio(1.097 + i * 0.04, speech)
            for i in range(6, 18):
                if case != "stalled":
                    d.accept_audio(1.097 + i * 0.04, silence)
            await put(s, 290, 1.78, 0.8)
            await asyncio.sleep(0.06)
            text = {"talk": "hello", "fragment": "这是", "unconfirmed": "这是什么东西呢？"}.get(case, "这是啥？")
            if case != "tool_only":
                await a._on_event(LiveEvent("transcript_in", text=text))
            if case != "no_tool":
                await a._on_event(request(question="那是什么" if case == "conflict" else text))
            if case == "hold":
                await voice_hold(s)
            if case == "cut":
                await a._on_event(LiveEvent("interrupted"))
            if case == "decline":
                await asyncio.sleep(0.04)
                await a._on_event(LiveEvent("transcript_in", text="别发图"))
            for i in range(18, 34):
                if case != "stalled":
                    d.accept_audio(1.097 + i * 0.04, silence)
                await asyncio.sleep(0.04)
            packets = review_events(s)
            candidates = [p for p in packets if p.get("candidate_picture")]
            if case == "wrong_turn":
                # Two unseparated questions, with an explicit refusal on the first.
                assert not candidates and d.ambiguous
            else:
                assert candidates and candidates[-1]["candidate_picture"]["seq"] == 289
                assert "pictures" not in candidates[-1] and not candidates[-1].get("omitted")
            if case in ("question", "unconfirmed", "noise", "repeat"):
                assert d.vision.await_count == 1
                assert d.vision.await_args.args[1][0].b64() == candidates[-1]["candidate_picture"]["jpeg"]
                assert any(e["stage"] == "corroborated" for e in packets)
                if case == "repeat":
                    await a._on_event(LiveEvent("transcript_in", text=text, final=True))
                    await a._on_event(request(question=text, cid="late"))
                    assert d.vision.await_count == 1
            else:
                d.vision.assert_not_called()
                assert not any(p.get("pictures") for p in packets)
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_short_speaker_spike_during_tool_does_not_erase_the_question():
    async def run():
        s = session()
        a = await start(s)
        try:
            d = a.dual
            a.backend.name = "gemini-live:gemini-live-1"
            speech = b"\x01\x30" * 960
            d.accept_audio(1.0, speech)
            await a._on_event(LiveEvent("transcript_in", text="这是啥"))
            await a._on_event(request(question="这是啥"))
            d.accept_audio(1.65, speech)
            d.accept_audio(1.69, bytes(1920))
            assert d.call_id == "a" and d.timeline.onset == 1.0
            d.accept_audio(1.75, speech)
            d.accept_audio(1.79, speech)
            assert d.call_id is None and d.timeline.onset == 1.75
        finally:
            await s.live_stop()

    asyncio.run(run())


@pytest.mark.parametrize("mode", ["spike", "speaker", "barge", "clear", "normal", "gap"])
def test_packet_filter_preserves_real_barge_in_and_time(mode):
    async def run():
        s = session()
        a = await start(s)
        try:
            d = a.dual
            speech = b"\x01\x30" * 960
            silence = bytes(1920)
            if mode == "normal":
                assert d.filter_mic(1, speech) == speech
                return
            d.filter_mic(1.0, speech)
            await a._on_event(LiveEvent("transcript_in", text="这是啥"))
            if mode == "speaker":
                d.timeline.reply_for = d.timeline.onset
                a.playing_until = s.clock.now() + 1.5
            else:
                await a._on_event(request(question="这是啥"))
            assert d.filter_mic(1.8, speech) is None
            if mode == "barge":
                assert d.filter_mic(1.84, speech) == speech + speech
                assert d.timeline.onset == 1.8 and d.call_id is None
            elif mode == "clear":
                d.clear()
                assert d.filter_mic(1.84, silence) == silence
            elif mode == "gap":
                assert d.filter_mic(2.3, speech) == silence
                assert d.timeline.onset == 1.0
            else:
                assert d.filter_mic(1.84, silence) == silence + silence
                assert d.timeline.onset == 1.0
        finally:
            await s.live_stop()

    asyncio.run(run())


def test_long_untranscribed_gap_expires_without_claiming_a_deliberate_interruption():
    async def run():
        s = session()
        a = await start(s)
        try:
            d = a.dual
            await review_switch(s)
            for i in range(85):
                d.accept_audio(1.0 + i * 0.04, (b"\x01\x30" * 960 if i < 5 else bytes(1920)))
            d.accept_audio(4.4, b"\x01\x30" * 960)
            await asyncio.sleep(0.025)
            assert not d.ambiguous
            assert any(e["stage"] == "quiet" and e["reason"] == "unconfirmed_speech" for e in review_events(s))
        finally:
            await s.live_stop()

    asyncio.run(run())
