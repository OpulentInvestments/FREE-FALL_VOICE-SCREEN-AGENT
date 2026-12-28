"""Read-only visual context for Live. All event times are Mac session seconds.

The server's monotonic clock controls pacing only. Never match by network
arrival, move a mark to another JPEG, or write a model image into FrameRing.
"""

from __future__ import annotations

import math
import time
from collections import deque
from dataclasses import dataclass
from io import BytesIO

from PIL import Image, ImageDraw

from ..types import Frame

HORIZON = 30.0
MAX_SKEW = 0.22
CAMERA_TTL = 0.18
HISTORY_TTL = 0.42  # same exposure deadline as GazeTiming.history on the Mac
MAX_BYTES = 24 * 1024 * 1024


@dataclass(frozen=True)
class Look:
    frame: Frame
    t: float
    x: float
    y: float
    radius: float = 0.105  # normalized to the shorter edge, like marked()
    diameter_limit: float = 0.0  # in this frame's pixels, even for an app crop
    historical: bool = False  # never mark the main image, even if it has the same seq
    raw: tuple[float, float] | None = None
    # The exact same-frame word, when supported. No recognized text is stored.
    word_box: tuple[float, float, float, float] | None = None

    def near(self, other: Look) -> bool:
        w, h = self.frame.width, self.frame.height
        distance = math.hypot((self.x - other.x) * w, (self.y - other.y) * h)
        return distance <= max(self.diameter_limit, other.diameter_limit) + 1e-7


class Timeline:
    """Bounded observations. Several camera times may refer to one shared JPEG."""

    def __init__(self):
        self.history: deque[Look] = deque()
        # FrameGate deltas cover frames with no matched eye as well. No JPEGs.
        self.changes: deque[tuple[int, float, tuple[int, ...]]] = deque(maxlen=240)
        self.word_timing = False
        self.turn_id = 0
        self.gaps: deque[tuple[float, float]] = deque(maxlen=600)
        self.confirmed_mode = False
        self.frame_count = 0
        self.size = 0
        self.onset = self.word = self.speech_received = None
        self.reply_for = None
        self.responding = False
        self.last_voice = -math.inf
        self.last_eye = -math.inf
        self.stable = False
        self.scope = None
        self.revision = 0
        self.on_expire = None  # count derived JPEGs against the same history budget
        self.on_reset = None  # optional dual session, synchronous invalidation
        self.reason = "waiting"

    def clear(self):
        # The owner must see whether the old utterance still awaits a tool
        # before we erase the onset. The hook never yields to another task.
        if self.on_reset:
            self.on_reset(clear=True)
        self.forget_images()
        self.onset = self.word = self.speech_received = None
        self.reply_for = None
        self.responding = False
        self.last_voice = -math.inf

    def forget_images(self):
        """Revoke all spatial evidence while preserving an ordinary voice turn."""
        self.history.clear()
        self.changes.clear()
        self.gaps.clear()
        self.frame_count = 0
        self.confirmed_mode = False
        self.size = 0
        self.stable = False
        self.last_eye = -math.inf
        self.scope = None
        self.reason = "waiting"
        self.revision += 1

    def expire(self, now: float):
        while self.changes and self.changes[0][1] <= now - HORIZON:
            self.changes.popleft()
        while self.gaps and self.gaps[0][1] <= now - HORIZON:
            self.gaps.popleft()
        limit = 600 if self.confirmed_mode else 240
        while self.history and (
            now - self.history[0].t >= HORIZON
            or self.size > MAX_BYTES
            or self.frame_count > 240
            or len(self.history) > limit
        ):
            dropped = self.history.popleft().frame
            if not self.confirmed_mode or not self.history or dropped.seq != self.history[0].frame.seq:
                self.size -= len(dropped.jpeg)
                if self.confirmed_mode:
                    self.frame_count -= 1
        if self.on_expire:
            self.on_expire(now, self.size)
        ttl = CAMERA_TTL if self.confirmed_mode else MAX_SKEW
        if now - self.last_eye > ttl:
            if self.confirmed_mode and (not self.gaps or math.isfinite(self.gaps[-1][1])):
                self.lost(self.last_eye + ttl)
            self.stable = False
            self.reason = "stale" if self.last_eye > -math.inf else "waiting"

    def lost(self, at: float | None = None):
        # Missing camera input is never an observation. During a tentative
        # switch a later confirmation can close the gap at its original time.
        if at is not None and type(at) in (int, float) and math.isfinite(at) and at >= self.last_eye:
            # A slow "lost" event cannot extend the previous fixation. Preserve
            # an earlier explicit gap if observations finish out of order.
            if self.confirmed_mode:
                at = min(at, self.last_eye + CAMERA_TTL)
            if self.gaps and not math.isfinite(self.gaps[-1][1]):
                at = min(at, self.gaps.pop()[0])
            self.gaps.append((at, math.inf))
        self.stable = False
        self.reason = "lost"

    @property
    def reply_seen(self) -> bool:
        return self.onset is not None and self.reply_for == self.onset

    def reply_started(self):
        # Consecutive audio chunks can continue across the next microphone onset.
        if not self.responding:
            self.responding = True
            self.reply_for = self.onset

    def reply_ended(self, *, interrupted: bool):
        self.responding = False
        if interrupted and self.reply_seen:
            self.onset = self.word = self.speech_received = None

    def speech(self, at: float):
        starting = self.onset is None or self.reply_seen or at - self.last_voice >= 0.55
        if starting:
            if self.on_reset:
                self.on_reset(clear=False)
            self.turn_id += 1
            self.onset = at
            self.speech_received = time.monotonic()
            self.word = None
        self.last_voice = max(self.last_voice, at)

    def reference(self, at: float):
        # Optional on-device ASR reports speech time, never callback time.
        if self.onset is not None and type(at) in (int, float) and self.onset - 0.20 <= at <= self.last_voice + 0.2:
            self.word = at

    @staticmethod
    def frame_scope(frame: Frame):
        return frame.meta.get("display"), tuple(frame.meta.get("region") or ()), frame.width, frame.height

    def check_scope(self, frame: Frame):
        scope = self.frame_scope(frame)
        if self.scope is not None and self.scope != scope:
            self.clear()
        self.scope = scope

    def note_change(self, frame: Frame):
        rect = frame.meta.get("changed_rect")
        if isinstance(rect, list) and len(rect) == 4 and all(type(v) is int for v in rect):
            self.changes.append((frame.seq, screen_clock(frame)[0], tuple(rect)))

    def changed_at(self, p: Look, reference: float) -> bool:
        """A newer frame matters only if it changes this area before the word.
        For a post-word fallback, reject pixels that first appeared after it.
        """
        w, h = p.frame.width, p.frame.height
        x, y, r = p.x * w, p.y * h, p.radius * min(w, h)
        for seq, at, (left, top, width, height) in reversed(self.changes):
            if (seq > p.frame.seq and at <= reference) or (seq <= p.frame.seq and reference < at <= p.t):
                if left < x + r and left + width > x - r and top < y + r and top + height > y - r:
                    return True
        return False

    def confirm(
        self,
        frame: Frame,
        t: float,
        x: float,
        y: float,
        radius: float,
        screen_long: float,
        *,
        historical: bool = False,
        raw: tuple[float, float] | None = None,
    ):
        """Swift has confirmed a real observation. Do not require a second dwell."""
        if not all(type(v) in (int, float) and math.isfinite(v) for v in (t, x, y, radius, screen_long)):
            self.lost()
            return
        if t <= self.last_eye:
            return
        captured, _ = screen_clock(frame)
        short = min(frame.width, frame.height)
        if not (
            0 <= t - captured <= MAX_SKEW
            and 0 <= x < 1
            and 0 <= y < 1
            and short > 0
            and 0 < screen_long <= 1e6
            and 0 < radius * short <= screen_long / 12 + 1e-5
        ):
            self.lost(t)
            self.reason = "skew"
            return
        self.check_scope(frame)
        if self.history and (not self.confirmed_mode or frame.seq < self.history[-1].frame.seq):
            return
        self.confirmed_mode = True
        if math.isfinite(self.last_eye) and t - self.last_eye > CAMERA_TTL:
            self.lost(self.last_eye + CAMERA_TTL)
        if self.gaps and not math.isfinite(self.gaps[-1][1]):
            start, _ = self.gaps.pop()
            if start < t:
                self.gaps.append((start, t))
        if not self.history or self.history[-1].frame.seq != frame.seq:
            self.size += len(frame.jpeg)
            self.frame_count += 1
        self.history.append(Look(frame, t, x, y, radius, screen_long / 6, historical, raw))
        self.last_eye = t
        self.stable = not historical
        self.reason = "history" if historical else "stable"
        self.expire(t)

    def _anchor(self, reference: float) -> Look | None:
        left, right = reference - 0.45, reference + 0.20
        for start, end in reversed(self.gaps):
            if start <= reference < end:
                return None
            if end <= reference:
                left = max(left, end)
                break
            right = min(right, start)
        # A confirmed pre-word look owns the reference. A closer sample from
        # the next fixation may only supply an otherwise missing target.
        if self.confirmed_mode:
            for p in reversed(self.history):
                if p.t <= reference:
                    if p.t >= left and reference - p.t < CAMERA_TTL:
                        return p
                    break
            left = reference
        penalty = 0 if self.confirmed_mode else 0.07
        return min(
            (p for p in self.history if left <= p.t <= right),
            key=lambda p: abs(p.t - reference) + (penalty if p.t > reference else 0),
            default=None,
        )


def screen_clock(f: Frame) -> tuple[float, str]:
    if f.meta.get("changed_rect") == []:
        return f.meta["client_ts"], "heartbeat"
    if "captured" in f.meta:
        return f.meta["captured"], "capture"
    return f.meta["client_ts"], "client"


def marked(frame: Frame, look: Look | None) -> Image.Image:
    with Image.open(BytesIO(frame.jpeg)) as src:
        image = src.convert("RGB")
    if look is not None:
        x, y = look.x * image.width, look.y * image.height
        r = max(8, int(min(image.size) * look.radius))
        draw = ImageDraw.Draw(image)
        for pad, color, width in ((2, "#102033", 6), (0, "#22F3FA", 3)):
            a = r + pad
            draw.ellipse((x - a, y - a, x + a, y + a), outline=color, width=width)
        if look.word_box:
            left, top, word_width, height = look.word_box
            # Keep the letters clear. The circle alone can contain several words.
            line = min(image.height - 1, (top + height) * image.height + 2)
            draw.line((left * image.width, line, (left + word_width) * image.width, line), fill="#22F3FA", width=2)
    return image
