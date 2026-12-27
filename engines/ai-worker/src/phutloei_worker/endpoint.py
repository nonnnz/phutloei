"""Pause detection: turns a stream of VAD frames into phrases.

Invariant: every captured frame belongs to at most one phrase. Audio held back after a pause is
returned to the pre-roll buffer, so neighbouring phrases neither overlap nor lose sound.
"""

from __future__ import annotations

from collections import deque
from dataclasses import dataclass
from typing import Literal

import numpy as np
from numpy.typing import NDArray

SAMPLE_RATE = 16_000
FRAME = 512
FRAME_MS = FRAME * 1000 / SAMPLE_RATE

Audio = NDArray[np.float32]


@dataclass(frozen=True)
class EndpointConfig:
    silence_ms: int = 700
    min_speech_ms: int = 160
    max_segment_ms: int = 20_000
    threshold: float = 0.5
    pre_roll_ms: int = 320
    post_roll_ms: int = 320

    def __post_init__(self) -> None:
        if not 0.05 <= self.threshold <= 0.95:
            raise ValueError("threshold must be between 0.05 and 0.95")
        if self.silence_ms < 100 or self.max_segment_ms < 1000:
            raise ValueError("silence_ms or max_segment_ms is too small")


@dataclass
class Event:
    kind: Literal["start", "audio", "end", "drop"]
    audio: Audio | None = None
    reason: str = ""


class Endpointer:
    HARD_LIMIT_MS = 2000

    def __init__(self, config: EndpointConfig) -> None:
        self.cfg = config
        self._ring: deque[Audio] = deque(maxlen=max(1, round(config.pre_roll_ms / FRAME_MS)))
        self._held: list[Audio] = []
        self.active = False
        self._voiced = self._silence = self._length = 0.0

    def push(self, frame: Audio, prob: float) -> list[Event]:
        if not self.active:
            if prob < self.cfg.threshold:
                self._ring.append(frame)
                return []
            audio = np.concatenate([*self._ring, frame])
            self._ring.clear()
            self.active = True
            self._voiced, self._silence, self._length = FRAME_MS, 0.0, FRAME_MS
            return [Event("start"), Event("audio", audio)]

        self._length += FRAME_MS
        # Hysteresis: staying in speech is easier than entering it.
        if prob >= self.cfg.threshold - 0.15:
            self._voiced += FRAME_MS
            self._silence = 0.0
            events = self._release_held()
            events.append(Event("audio", frame))
        else:
            self._silence += FRAME_MS
            if self._silence <= self.cfg.post_roll_ms:
                events = [Event("audio", frame)]
            else:
                self._held.append(frame)
                events = []

        if self._silence >= self.cfg.silence_ms:
            events.append(self._end("pause"))
        elif self._length >= self.cfg.max_segment_ms and (
            # Prefer cutting in a brief dip over cutting through a word.
            self._silence > 0 or self._length >= self.cfg.max_segment_ms + self.HARD_LIMIT_MS
        ):
            events.append(self._end("max_length"))
        return events

    def finish(self, reason: str) -> list[Event]:
        """Close the current phrase immediately (manual commit or stop)."""
        if not self.active:
            return []
        return [*self._release_held(), self._end(reason)]

    def _release_held(self) -> list[Event]:
        if not self._held:
            return []
        audio = np.concatenate(self._held)
        self._held.clear()
        return [Event("audio", audio)]

    def _end(self, reason: str) -> Event:
        self.active = False
        self._ring.clear()
        self._ring.extend(self._held)
        self._held.clear()
        if self._voiced < self.cfg.min_speech_ms:
            return Event("drop", reason="too_short")
        return Event("end", reason=reason)
