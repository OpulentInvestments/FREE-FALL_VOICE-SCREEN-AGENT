"""Time-bounded attention, independent of the voice and vision providers.

Only refer to observations still in the masked timeline. No copies of screenshots
or eye features, and no arrival-clock estimates for word or screen timestamps.
"""

from __future__ import annotations

import math
from dataclasses import dataclass

from .gaze import HORIZON, Look, Timeline
from .gaze_elements import choose, covers
from .gaze_target import TurnTarget

STAY_SECONDS = 0.15
FOLLOW_SECONDS = 8.0


def stationary(t: Timeline, look: Look) -> float:
    """Contiguous dwell ending at this observation, in capture seconds."""
    first, count = look.t, 0
    for p in reversed(t.history):
        if p.t > look.t:
            continue
        if look.t - p.t > 0.65 or first - p.t > 0.18:
            break
        if math.hypot((look.x - p.x) * p.frame.width, (look.y - p.y) * p.frame.height) > look.diameter_limit / 2:
            break
        if any(start <= look.t and end > p.t for start, end in t.gaps):
            break
        count += 1
        first = p.t
    return look.t - first if count >= 3 else 0.0


def stable_cluster(t, look):
    return stationary(t, look) + 1e-6 >= STAY_SECONDS


def opening_cluster(t, p):
    """The onset can land halfway through acquisition. Use only observations
    already available, in the same contiguous run. Don't wait or move the pin."""
    if not p or stable_cluster(t, p):
        return p
    for later in reversed(t.history):
        if later.t <= p.t:
            break
        if later.t > t.onset + 0.34:
            continue
        if p.near(later) and stationary(t, later) + 1e-6 >= max(STAY_SECONDS, later.t - p.t):
            return later
    return None


@dataclass(frozen=True)
class Pin:
    seq: int
    eye: float

    @classmethod
    def of(cls, p):
        return cls(p.frame.seq, p.t)

    def resolve(self, t, now):
        p = next((p for p in reversed(t.history) if p.frame.seq == self.seq and p.t == self.eye), None)
        if p and 0 <= now - p.t < HORIZON and t.frame_scope(p.frame) == t.scope and not t.changed_at(p, now):
            return p
        return None


@dataclass(frozen=True)
class Attention:
    """Last answered task. A repeated utterance is a risk signal, never permission."""

    pin: Pin
    revision: int
    question: str
    anchor: str
    box: tuple | None
    unit: str

    def switched(self, t, now, current, boxes):
        if t.revision != self.revision or not current or not stable_cluster(t, current):
            return False
        old = self.pin.resolve(t, now)
        if old is None:
            # A changed page cannot make the previous answer current again.
            return 0 < current.t - self.pin.eye < HORIZON
        if self.box and covers(self.box, current):
            return False
        if not old.near(current):
            return True
        other = choose(current, boxes, self.unit).box if self.box else None
        return bool(other and not covers(other, old))

    def resembles(self, text):
        """Compare with the *model-selected* last task, in any script.

        No intent labels or upload authorization are produced by this check.
        """
        if not text or not self.question:
            return False
        if text == self.question or text == self.anchor:
            return True

        if (
            self.anchor
            and self.question.startswith(self.anchor)
            and text.startswith(self.anchor)
            and len(text) == len(self.anchor) + 1
        ):
            return True

        # A newly spoken pointer can replace the entire old pointer. Compare
        # the rest of the task around the model's quoted span, not a lexicon.
        if self.anchor and self.question.count(self.anchor) == 1:
            prefix, suffix = self.question.split(self.anchor)
            rest = len(prefix) + len(suffix)
            if (
                rest >= 3
                and 0 < len(text) - rest <= max(3, len(self.anchor))
                and text.startswith(prefix)
                and text.endswith(suffix)
            ):
                return True

        def pairs(q):
            return set(zip(q, q[1:]))

        a, b = pairs(text), pairs(self.question)
        overlap = len(a & b)
        if overlap >= 4 and 2 * overlap >= 0.60 * (len(a) + len(b)):
            return True
        return (overlap >= 2 and 2 * overlap >= 0.7 * (len(a) + len(b))) or (
            bool(self.anchor) and self.anchor in text and overlap >= 2 and overlap >= 0.5 * min(len(a), len(b))
        )


@dataclass(frozen=True)
class PendingAreas:
    revision: int
    asked: float
    earlier: Pin
    later: Pin
    horizontal: bool
    unit: str
    action: str

    @classmethod
    def create(cls, t, now, p, q, intent):
        dx = abs(p.x - q.x) * p.frame.width
        dy = abs(p.y - q.y) * p.frame.height
        return cls(t.revision, now, Pin.of(p), Pin.of(q), dx >= dy, intent.unit, intent.action)

    @property
    def reason(self):
        return "areas_horizontal" if self.horizontal else "areas_vertical"

    def pick(self, t, now, source):
        if t.revision != self.revision or not 0 <= now - self.asked <= FOLLOW_SECONDS:
            return None
        a, b = self.earlier.resolve(t, now), self.later.resolve(t, now)
        if not a or not b:
            return None
        if source in ("choose_first", "choose_last"):
            return a if source == "choose_first" else b
        axis = ("choose_left", "choose_right") if self.horizontal else ("choose_upper", "choose_lower")
        if source not in axis:
            return None
        return sorted((a, b), key=lambda p: p.x if self.horizontal else p.y)[axis.index(source)]


def competing_look(t, first):
    if t.word is not None or t.last_voice <= t.onset:
        return None
    for p in reversed(t.history):
        if p.t < t.onset:
            break
        if p.t <= t.last_voice and not first.near(p) and stable_cluster(t, p):
            return p
    return None


def strong_opening(t, first, anchor, question):
    """Use onset only when the reference *starts* the question and the
    same stable run spans both sides of it. Never favor a glance at the end.
    """
    if not anchor or not question.startswith(anchor) or question.count(anchor) != 1:
        return False
    if first.t > t.onset or not stable_cluster(t, first):
        return False
    # Require actual observations through the opening, not a silent gap.
    for p in reversed(t.history):
        if p.t < t.onset + 0.19:
            break
        if p.t <= min(t.last_voice, t.onset + 0.38) and first.near(p) and stationary(t, p) >= p.t - first.t + 0.10:
            return True
    return False


def estimate_target(t, now, question, anchor):
    """Coarse fallback for an interior reference only. A compact uncertainty
    interval must be fully covered by the same stationary run. Never label it
    as word timing or use a too-short turn to infer a fixation.
    """
    span = t.last_voice - t.onset
    if not anchor or question.count(anchor) != 1 or not 0.65 <= span <= 6:
        return None
    f = question.index(anchor) / len(question)
    if not 0.18 <= f <= 0.82:
        return None
    ref = t.onset + span * f
    margin = min(0.23, max(0.125, span * 0.11))
    point = t._anchor(ref)
    if not point or abs(point.t - ref) > 0.12:
        return None
    for p in reversed(t.history):
        if p.t < ref + margin:
            break
        if p.t <= min(ref + margin + 0.16, t.last_voice) and point.near(p) and stationary(t, p) >= p.t - ref + margin:
            target = TurnTarget(t.turn_id, t.revision, ref, None, "single", (point,))
            if target.usable(t, now):
                return target
    return None
