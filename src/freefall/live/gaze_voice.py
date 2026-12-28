"""Local speech activity for the Live microphone stream. No packet lookahead.

The classifier is turn evidence, never authority to upload a screenshot.
Keep the audio clock intact even for suppressed sounds.
"""

from __future__ import annotations

import array
import math


class VoiceGate:
    def __init__(self):
        self.floor = 56.0
        try:
            import webrtcvad

            self.detector = webrtcvad.Vad(1)
        except (ImportError, OSError):
            self.detector = None

    def classify(self, pcm):
        # PCM16 mono, 24 kHz -> two 20ms WebRTC frames at 8 kHz.
        a = array.array("h", pcm)
        down = array.array("h", ((a[i] + a[i + 1] + a[i + 2]) // 3 for i in range(0, 960, 3)))
        rms = math.sqrt(sum(v * v for v in down) / 320)
        # A single sustained sinusoid can otherwise trigger even WebRTC's
        # initial speech detector. Test fit to a 2nd-order tone recurrence.
        tone = diffuse = False
        if rms > 96:
            power = sum(x * x for x in down[1:-1])
            dot = sum(down[i] * (down[i - 1] + down[i + 1]) for i in range(1, 319))
            coef = dot / max(1, power)
            residual = sum((down[i - 1] + down[i + 1] - coef * down[i]) ** 2 for i in range(1, 319))
            tone = residual < power * 0.0001
            # Reject stationary, weakly correlated broadband sound during VAD
            # acquisition. Preserve modulated and voiced portions of soft speech.
            if abs(coef) < 0.38:
                blocks = [sum(v * v for v in down[i : i + 40]) for i in range(0, 320, 40)]
                diffuse = max(blocks) < 5 * min(blocks)
        signal = rms >= max(104, self.floor * 1.85) and not (tone or diffuse)
        if self.detector is not None:
            packet = down.tobytes() if signal else bytes(640)
            first = self.detector.is_speech(packet[:320], 8000)
            second = self.detector.is_speech(packet[320:], 8000)
            signal = signal and (first or second)
        elif signal:
            crossings = sum((x < 0) != (y < 0) for x, y in zip(down, down[1:]))
            signal = 3 <= crossings <= 145
        if not signal and not tone:
            self.floor = max(24, min(420, 0.92 * self.floor + 0.08 * min(rms, self.floor * 2)))
        return signal
