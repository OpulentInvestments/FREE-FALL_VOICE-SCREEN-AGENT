"""Opt-in, local-only diagnostics. This observer cannot initiate a model request."""

from __future__ import annotations

import time

from ..redact import redact


class GazeReview:
    def __init__(self, dual):
        self.dual = dual
        self.token = 0
        self.after_turn = 0
        self.reported = 0

    def subscribe(self, token):
        if type(token) is not int or not 0 <= token <= 2**31 - 1:
            return
        self.token = token
        # Never export a question that was already in progress at opt-in or clear.
        self.after_turn = self.dual.timeline.turn_id
        if token:
            self.note("attached")

    def note(self, stage, *, pictures=None, candidate=None, question=None, answer=None, reply=None, **fields):
        if candidate is not None and (stage != "candidate" or pictures is not None):
            return
        if pictures is not None and stage != "request":
            return
        d = self.dual
        t = d.timeline
        token, turn = self.token, t.turn_id
        if not token or not d.agent.s.owner or d.agent.closed:
            return
        if stage != "attached" and turn <= self.after_turn:
            return
        if stage == "heard":
            if self.reported == turn:
                return
            self.reported = turn
        version = t.revision
        packet = dict(token=token, turn=turn, stage=stage, **fields)
        if stage != "attached":
            packet.update(onset=t.onset, word=t.word, signal=t.reason, observations=len(t.history))
            if t.speech_received is not None:
                packet["since_ms"] = round(1000 * (time.monotonic() - t.speech_received))
            for key, text in (("question", question), ("answer", answer), ("reply", reply)):
                if text:
                    packet[key] = redact(text)[:1200]

        async def deliver():
            if token != self.token or not d.agent.s.owner or d.agent.closed:
                return
            if pictures or candidate:
                if t.revision != version or d.voice_only or d.agent.s.frames_held is not None:
                    return
                if candidate and (turn != t.turn_id or candidate[1].seq != fields.get("candidate_seq")):
                    return
                # Keep temporary candidates off the archive's pictures path.
                # Only a locally rendered crop is eligible for either path.
                images = [candidate] if candidate else pictures
                if not 1 <= len(images) <= 2 or sum(len(c.jpeg) for _, c in images) > 600_000:
                    if not candidate:
                        packet["omitted"] = True
                else:
                    items = []
                    for p, c in images:
                        stamp = c.meta["gaze_stamp"]
                        if c.width >= p.frame.width and c.height >= p.frame.height:
                            return
                        items.append(
                            dict(
                                seq=c.seq,
                                jpeg=c.b64(),
                                screen=stamp["screen"],
                                basis=stamp["basis"],
                                eye=p.t,
                                x=p.x,
                                y=p.y,
                                cx=stamp["x"],
                                cy=stamp["y"],
                                radius=stamp["radius"],
                                width=c.width,
                                height=c.height,
                                historical=p.historical,
                            )
                        )
                    if candidate:
                        packet["candidate_picture"] = items[0]
                    else:
                        packet["pictures"] = items
            await d.agent.s.emit("live.gaze_review", **packet)

        # The voice pump, its interruption path and the vision deadline never
        # wait for the review socket or for a local archive write.
        d.spawn(deliver())
