"""Bind a spoken reference to existing masked observations on the Mac clock.

This module owns visual selection only. It has no provider, microphone, UI or
authorization policy. An observation is never moved to a different screenshot.
"""

from __future__ import annotations

import asyncio
import copy
from dataclasses import dataclass

from .gaze import CAMERA_TTL, HORIZON, MAX_SKEW, Look, Timeline, screen_clock
from .gaze_crops import select_looks


def continuing_focus(t: Timeline, at: float, same: object) -> bool:
    """A stable but unpaired sample can explain a gap. It can never fill one."""
    if not t.history or not isinstance(same, dict) or type(at) not in (int, float):
        return False
    p = t.history[-1]
    return (
        type(same.get("seq")) is int
        and same["seq"] == p.frame.seq
        and type(same.get("eye")) in (int, float)
        and same["eye"] == p.t
        and 0 < at - p.t < CAMERA_TTL
        and at - screen_clock(p.frame)[0] > MAX_SKEW
        and not any(start <= at and end > p.t for start, end in t.gaps)
    )


@dataclass(frozen=True)
class TurnTarget:
    """Immutable selection. Revalidate its identity, never retarget at send time."""

    turn: int
    revision: int
    reference: float
    word: float | None
    kind: str
    looks: tuple[Look, ...]

    def current(self, t: Timeline) -> bool:
        return self.turn == t.turn_id and self.revision == t.revision and self.word == t.word and t.onset is not None

    def changed_screen(self, t: Timeline) -> bool:
        return self.kind == "single" and t.changed_at(self.looks[0], self.reference)

    def usable(self, t: Timeline, now: float) -> bool:
        if not self.current(t) or not 0 <= now - self.reference < HORIZON:
            return False
        if self.kind == "single":
            original = self.looks[0]
            if self.changed_screen(t) or any(
                original.t < p.t <= self.reference and not original.near(p) for p in reversed(t.history)
            ):
                return False
        for p in self.looks:
            if not 0 <= now - p.t < HORIZON or not any(p is entry for entry in t.history):
                return False
            if t.frame_scope(p.frame) != t.scope or not 0 <= p.t - screen_clock(p.frame)[0] <= MAX_SKEW:
                return False
            # A hard loss between the observation and the word revokes a
            # single target. Loss after that interval is irrelevant.
            other = self.reference if self.kind == "single" else p.t
            if any(start <= max(p.t, other) and end > min(p.t, other) for start, end in t.gaps):
                return False
        return True

    @classmethod
    def single(cls, t: Timeline, now: float, candidate: TurnTarget | None = None) -> TurnTarget | None:
        if candidate and candidate.usable(t, now):
            return candidate
        return cls._select(t, "single", now)

    @classmethod
    def _select(cls, t: Timeline, kind: str, now: float) -> TurnTarget | None:
        looks = select_looks(t, kind, now)
        ref = t.word if t.word is not None else t.onset
        if not looks or ref is None:
            return None
        return cls(t.turn_id, t.revision, ref, t.word, kind, looks)

    @classmethod
    async def resolve(cls, t: Timeline, kind: str, now: float, candidate: TurnTarget | None) -> TurnTarget | None:
        if kind == "single":
            return cls.single(t, now, candidate)
        if kind == "compare":
            # Comparing same-position patches may decode images. Only operate
            # on a bounded snapshot in the worker.
            snapshot = copy.copy(t)
            snapshot.history, snapshot.gaps = t.history.copy(), t.gaps.copy()
            return await asyncio.to_thread(cls._select, snapshot, kind, now)
        return cls._select(t, kind, now)
