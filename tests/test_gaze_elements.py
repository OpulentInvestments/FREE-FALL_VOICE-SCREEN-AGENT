import asyncio
from dataclasses import replace

from test_gaze_live import put, session, start


def test_word_line_and_two_close_boxes():
    async def run():
        from freefall.live.gaze_elements import choose

        s = session()
        a = await start(s)
        try:
            await put(s, 1, 1, 0.5)
            p = a.dual.timeline.history[-1]
            p = replace(p, raw=(0.5, 0.45))
            words = [
                ("word", 0.45, 0.43, 0.04, 0.04),
                ("word", 0.51, 0.43, 0.04, 0.04),
                ("line", 0.42, 0.43, 0.16, 0.04),
            ]
            assert choose(p, words, "word").reason == "pick_horizontal"
            assert choose(p, words, "word", "choose_left").point[0] < 0.5
            assert choose(p, words, "line").reason == "inside"
            assert choose(p, words[1:], "word").reason == "snapped"
            # A "left" answer has no meaning once the two alternatives are gone.
            assert choose(p, [], "word", "choose_left").reason == "expired_focus"
            assert choose(replace(p, raw=None), words, "word", "choose_right").reason == "expired_focus"
            assert choose(p, words[2:], "word", "choose_right").reason == "expired_focus"
            far = replace(p, raw=(0.25, 0.45))
            assert choose(far, words[1:], "word").point == (0.5, 0.45)
            assert choose(p, [("line", 0.8, 0.43, 0.1, 0.04)], "line").point == (0.5, 0.45)
        finally:
            await s.live_stop()

    asyncio.run(run())
