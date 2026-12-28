"""Pure geometry on an already masked frame. No OCR strings, actions or provider calls."""

from __future__ import annotations

import math
from dataclasses import dataclass

from .gaze import Look

Box = tuple[str, float, float, float, float]


def checked_boxes(items):
    if not isinstance(items, list) or len(items) > 320:
        return ()
    out = []
    for item in items:
        if not isinstance(item, dict) or item.get("unit") not in ("word", "line", "block"):
            continue
        coords = [item.get(k) for k in ("x", "y", "w", "h")]
        if not all(type(n) in (float, int) and 0 <= n <= 1 for n in coords):
            continue
        x, y, w, h = coords
        if x + w <= 1 and y + h <= 1 and 0 < w * h <= 0.20:
            out.append((item["unit"], x, y, w, h))
    return tuple(out)


@dataclass(frozen=True)
class Match:
    point: tuple[float, float]
    reason: str
    box: Box | None = None


def covers(box, p):
    _, x, y, w, h = box
    return x <= p.x <= x + w and y <= p.y <= y + h


def choose(p: Look, boxes, unit, source="current"):
    origin = p.x, p.y
    if not boxes or not p.raw:
        if source.startswith("choose_"):
            return Match(origin, "expired_focus")
        return Match(origin, "pending" if not boxes else "no_raw")
    w, h = p.frame.width, p.frame.height
    r = p.radius * min(w, h)

    def delta(a, b):
        return math.hypot((a[0] - b[0]) * w, (a[1] - b[1]) * h)

    options = []
    for box in boxes:
        kind, x, y, bw, bh = box
        if (unit != "region" and unit != kind) or (unit == "region" and kind == "word"):
            continue
        if bw * w < 3 or bh * h < 4:
            continue
        q = (max(x, min(x + bw, p.x)), max(y, min(y + bh, p.y)))
        # Do not drag a point that is already inside a line to its centre.
        if q != origin:
            dx = min(r * 0.1 / w, bw / 2)
            dy = min(r * 0.1 / h, bh / 2)
            q = (max(x + dx, min(x + bw - dx, p.x)), max(y + dy, min(y + bh - dy, p.y)))
        score = max(delta(origin, q), delta(p.raw, q))
        if kind == "word" and unit == "word":
            # A low-pass filter can lag the eyes by almost a radius. Only
            # extend reach for a compact word *already in the ring*, with
            # independent support from the raw eye and no close competitor.
            center = x + bw / 2, y + bh / 2
            compact = math.hypot(bw * w, bh * h) <= 2 * r
            raw_edge = max(x, min(x + bw, p.raw[0])), max(y, min(y + bh, p.raw[1]))
            supported = compact and delta(origin, center) <= r and delta(p.raw, raw_edge) <= r * 0.75
            if score > r * 0.5:
                if not supported or score > r * 0.9:
                    continue
                q = center
            elif supported and max(delta(origin, center), delta(p.raw, center)) <= r * 0.5:
                q = center
        elif score > r * 0.5:
            continue
        options.append((score, q, box))
    if not options:
        if source.startswith("choose_"):
            return Match(origin, "expired_focus")
        return Match(origin, "outside")
    options.sort()
    score, best, box = options[0]
    rival = next(
        (
            opt
            for opt in options[1:]
            if opt[0] - score <= max(4, r * 0.14) and delta(best, opt[1]) > 4 and box[0] == opt[2][0]
        ),
        None,
    )
    if rival and unit == "word":
        horizontal = abs(best[0] - rival[1][0]) * w >= abs(best[1] - rival[1][1]) * h
        axis = 0 if horizontal else 1
        pair = ("choose_left", "choose_right") if horizontal else ("choose_upper", "choose_lower")
        if source not in pair:
            return Match(origin, "pick_horizontal" if horizontal else "pick_vertical")
        _, best, box = sorted([options[0], rival], key=lambda v: v[1][axis])[pair.index(source)]
    elif rival:
        return Match(origin, "tie")
    elif source.startswith("choose_"):
        return Match(origin, "expired_focus")
    if delta(origin, best) > r * 0.5:
        return Match(best, "recentered", box)
    return Match(best, "inside" if best == origin else "snapped", box)
