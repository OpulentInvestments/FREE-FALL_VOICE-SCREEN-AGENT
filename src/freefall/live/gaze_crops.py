"""Select confirmed Mac observations and prepare isolated, marked JPEGs locally."""

from __future__ import annotations

import asyncio
import math
from collections import OrderedDict
from collections.abc import Coroutine
from hashlib import sha256
from io import BytesIO
from threading import Lock

from PIL import Image, ImageChops, ImageStat

from ..types import Frame
from .gaze import CAMERA_TTL, HORIZON, MAX_BYTES, MAX_SKEW, Look, Timeline, marked, screen_clock

COMPARE_WINDOW = 2.5  # seconds either side of the reference, not the tool's arrival


def select_looks(timeline: Timeline, kind: str, now: float) -> tuple[Look, ...]:
    """Read without advancing the clock. Run compare on a snapshot in a worker."""
    onset = timeline.onset
    if not timeline.confirmed_mode or onset is None or not 0 <= now - onset < HORIZON:
        return ()

    def valid(p: Look) -> bool:
        return (
            0 <= now - p.t < HORIZON
            and 0 <= p.t - screen_clock(p.frame)[0] <= MAX_SKEW
            and timeline.frame_scope(p.frame) == timeline.scope
            and not any(start <= p.t < end for start, end in timeline.gaps)
        )

    ref = timeline.word if timeline.word is not None else onset

    if kind == "past":
        past = next((p for p in reversed(timeline.history) if p.t < onset and valid(p)), None)
        return (past,) if past else ()

    if kind not in ("single", "compare") or not 0 <= now - ref < HORIZON:
        return ()
    # The last eye sample can time out before the next sampling tick records
    # that gap. Never borrow an older fixation for a word in that interval.
    anchor = timeline._anchor(ref) if ref < timeline.last_eye + CAMERA_TTL else None
    if anchor is not None and not valid(anchor):
        return ()
    if kind == "single":
        return (anchor,) if anchor else ()

    # Even when single-target alignment allows a slightly later sample, never
    # compare two post-reference targets. A blink can separate the two looks.
    candidates = sorted(
        (p for p in timeline.history if abs(p.t - ref) <= COMPARE_WINDOW and valid(p)),
        key=lambda p: abs(p.t - ref),
    )
    first = next((p for p in candidates if p.t <= ref), None)
    if first is None:
        return ()
    other = next((p for p in candidates if not first.near(p)), None)
    if other is None:
        other = _changed_page(first, candidates)
    if other is None:
        return ()
    return (first, other) if first.t < other.t else (other, first)


def _changed_page(first: Look, candidates: list[Look]) -> Look | None:
    """Check the same unmarked screen coordinates, ignoring eye jitter and distant UI changes."""
    f = first.frame
    seen = {f.jpeg}
    pages = []
    for p in candidates:
        if p.frame.jpeg not in seen:
            pages.append(p)
            seen.add(p.frame.jpeg)
    if not pages:
        return None
    # Bound decoding even on rapidly changing pages. Include both ends of
    # the distance-ordered list so a long run of local duplicates can end.
    if len(pages) > 8:
        pages = [pages[round(i * (len(pages) - 1) / 7)] for i in range(8)]
    x, y = int(first.x * f.width), int(first.y * f.height)
    r = max(8, int(first.radius * min(f.width, f.height)))
    box = max(0, x - r), max(0, y - r), min(f.width, x + r), min(f.height, y + r)

    def patch(frame: Frame) -> Image.Image:
        with Image.open(BytesIO(frame.jpeg)) as src:
            if src.size != (f.width, f.height):
                raise ValueError("Gaze frame size mismatch")
            return src.crop(box).convert("RGB").resize((24, 24), Image.Resampling.BOX)

    baseline = patch(f)
    for p in pages:
        delta = ImageChops.difference(baseline, patch(p.frame))
        # Ignore mild recompression noise in the downsampled RGB channels.
        if max(ImageStat.Stat(delta).mean) >= 4:
            return p
    return None


def _geometry(look: Look) -> tuple[tuple[int, int, int, int], dict]:
    f = look.frame
    screen, basis = screen_clock(f)
    short = min(f.width, f.height)
    if not (
        short > 0 and 0 <= look.t - screen <= MAX_SKEW and 0 <= look.x < 1 and 0 <= look.y < 1 and 0 < look.radius <= 1
    ):
        raise ValueError("Invalid gaze observation")
    # Match the pixel radius drawn by marked(). Shift the box, never the ring,
    # at an edge. Preserve source resolution for small text inside the circle.
    radius = max(8, int(look.radius * short))
    width = min(f.width, max(2 * radius + 16, round(short * 0.70)))
    height = min(f.height, max(2 * radius + 16, round(short * 0.52)))
    if (width, height) == (f.width, f.height):
        raise ValueError("No local crop possible")
    x, y = look.x * f.width, look.y * f.height
    left = max(0, min(f.width - width, round(x - width / 2)))
    top = max(0, min(f.height - height, round(y - height / 2)))
    stamp = dict(
        seq=f.seq,
        screen=screen,
        basis=basis,
        eye=look.t,
        x=(x - left) / width,
        y=(y - top) / height,
        radius=radius / min(width, height),
    )
    if look.historical:
        stamp["historical"] = True
    return (left, top, left + width, top + height), stamp


def _key(look: Look) -> tuple:
    # A sequence number can be reused after a reset; never retain source JPEGs
    # as cache keys. Equal pixels with new camera times get fresh stamps.
    f = look.frame
    return sha256(f.jpeg).digest(), f.width, f.height, look.x, look.y, look.radius, look.word_box


class CropCache:
    """Small RAM-only LRU. Call expire alongside Timeline.expire on the Mac clock."""

    def __init__(self):
        self._lock = Lock()
        self._generation = 0
        self._items: OrderedDict[tuple, tuple[float, bytes]] = OrderedDict()
        self._budget = MAX_BYTES
        self._now = -math.inf

    def clear(self):
        with self._lock:
            self._generation += 1
            self._items.clear()
            self._budget = MAX_BYTES
            self._now = -math.inf

    def expire(self, now: float, source_bytes: int):
        with self._lock:
            self._now = max(self._now, now)
            self._budget = max(0, MAX_BYTES - source_bytes)
            self._trim()

    def _trim(self):
        size = 0
        for key, (t, jpeg) in list(self._items.items()):
            if self._now - t >= HORIZON:
                del self._items[key]
            else:
                size += len(jpeg)
        while len(self._items) > 16 or size > self._budget:
            _, (_, jpeg) = self._items.popitem(last=False)
            size -= len(jpeg)

    def contains(self, look: Look) -> bool:
        key = _key(look)
        with self._lock:
            return self._now - look.t < HORIZON and key in self._items

    @staticmethod
    def stamp(look: Look) -> dict:
        return _geometry(look)[1]

    def render(self, look: Look) -> Coroutine[object, object, Frame]:
        """Bind the generation before scheduling, including time queued behind other work."""
        with self._lock:
            generation = self._generation
        return asyncio.to_thread(self.crop, look, generation=generation)

    def crop(self, look: Look, *, generation: int | None = None) -> Frame:
        """Synchronous rendering. Never hold the cache lock across JPEG operations."""
        with self._lock:
            if generation is None:
                generation = self._generation
            elif generation != self._generation:
                raise ValueError("Gaze cache cleared before rendering")
        f = look.frame
        box, stamp = _geometry(look)
        key = _key(look)
        with self._lock:
            if generation != self._generation:
                raise ValueError("Gaze cache cleared during rendering")
            hit = self._items.get(key)
        if hit:
            jpeg = hit[1]
        else:
            with marked(f, look) as image:
                if image.size != (f.width, f.height):
                    raise ValueError("Gaze frame size mismatch")
                buf = BytesIO()
                image.crop(box).save(buf, "JPEG", quality=90)
                jpeg = buf.getvalue()
        with self._lock:
            if self._generation != generation:
                raise ValueError("Gaze cache cleared during rendering")
            self._now = max(self._now, look.t)
            if self._now - look.t >= HORIZON:
                raise ValueError("Gaze observation expired")
            previous = self._items.pop(key, None)
            self._items[key] = (max(look.t, previous[0]) if previous else look.t, jpeg)
            self._trim()
        return Frame(jpeg, box[2] - box[0], box[3] - box[1], f.t, seq=f.seq, meta={"gaze_stamp": stamp})
