"""Turn-local microphone evidence. No audio or transcripts are archived here."""

from __future__ import annotations

import re
from dataclasses import dataclass

# Freefall's Mac microphone streams mono 24 kHz PCM16 in 40 ms packets.
# Count samples (not the clock between network callbacks) for end-of-speech.
MIN_SPEECH = 0.115
MIN_QUIET = 0.31
MIC_FRESH = 0.20
STABLE_TEXT = 0.18
# Cover a pair of 40 ms packets and a short correction after the tool arrives.
TOOL_SETTLE = 0.16


@dataclass
class SpeechEvidence:
    voiced_s: float = 0
    quiet_s: float = 0
    end: float | None = None
    received: float = 0
    text_changed: float = 0
    continuous: bool = True

    def packet(self, at: float, size: int, speech: bool, now: float):
        if size != 1920 or (self.end is not None and abs(at - self.end) > 0.015):
            # Missing or out-of-order samples cannot stand in for a pause.
            self.continuous = False
        duration = size / 48_000
        self.end = at + duration
        self.received = now
        if speech:
            self.voiced_s += duration
            self.quiet_s = 0
        else:
            self.quiet_s += duration

    def settled(self, now: float) -> bool:
        return (
            self.continuous
            and self.voiced_s >= MIN_SPEECH
            and self.quiet_s >= MIN_QUIET
            and 0 <= now - self.received <= MIC_FRESH
            and self.text_changed > 0
            and now - self.text_changed >= STABLE_TEXT
        )

    def isolated(self) -> bool:
        # Only a *measured* isolated packet qualifies. Keep ambiguity if a
        # real utterance, a gap, a word timestamp or any transcript preceded it.
        return self.continuous and 0 < self.voiced_s < 0.06 and self.quiet_s >= MIN_QUIET


def same_short_question(heard: str, requested: str) -> bool:
    """Compare only after the caller has checked the closed short-question grammar."""

    def normalized(text: str):
        text = re.sub(r"[\s?？!！。.,，]+", "", text.lower().replace("’", "'"))
        return text.removeprefix("请问").replace("啥", "什么").replace("what's", "whatis").rstrip("呢呀啊吗嘛")

    return normalized(heard) == normalized(requested)


def declines_screen(original: str) -> bool:
    text = re.sub(r"\s+", "", original)
    if re.search(
        r"(?:别|不要|不能|不准|禁止|不用|无需|不允许|不可以|别再|请勿|不许|不想|不需).{0,9}"
        r"(上传|外发|外传|分享|发送|[发传][出给往至到上]|[发传](?:了|吧)?(?:$|[。！？，；,.!?;])|截图|截屏|传图|发图|联网)",
        text,
    ):
        return True
    if re.search(
        r"(别|不要|不用|不必|禁止|无需|不准|不允许|不需要|不要再).{0,6}(看|读|截|传|发|识别|分析|参考|使用).{0,6}(图|画面|这|那|屏|页|窗口|内容)|只听我|不看屏幕",
        text,
    ):
        return True
    return bool(re.search(r"\b(?:no|do not|don't|never|without|stop|ignore|not)\b", original.lower().replace("’", "'")))
