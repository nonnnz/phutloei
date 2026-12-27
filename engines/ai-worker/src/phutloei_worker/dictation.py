"""One dictation session: audio in, ordered phrases out."""

from __future__ import annotations

import time
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

import numpy as np

from .endpoint import FRAME, FRAME_MS, Audio, EndpointConfig, Endpointer, Event
from .providers import ASRProvider, ASRStream

Emit = Callable[..., None]


@dataclass
class Segment:
    seq: int
    raw: str
    text: str


class DictationSession:
    def __init__(
        self,
        session_id: str,
        provider: ASRProvider,
        vad: Callable[[Audio], float],
        config: EndpointConfig,
        process: Callable[[str], str],
        emit: Emit,
        is_cancelled: Callable[[], bool] = lambda: False,
    ) -> None:
        self.id = session_id
        self._provider = provider
        self._vad = vad
        self._endpointer = Endpointer(config)
        self._process = process
        self._emit = emit
        self._is_cancelled = is_cancelled
        self._rest: Audio = np.zeros(0, dtype=np.float32)
        self._stream: ASRStream | None = None
        self._partial = ""
        self._seq = 0
        self._clock_ms = 0.0
        self.segments: list[Segment] = []

    def feed(self, pcm: bytes) -> None:
        audio: Audio = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / np.float32(32768)
        data: Audio = np.concatenate([self._rest, audio])
        whole = len(data) // FRAME * FRAME
        self._rest = data[whole:].copy()
        for i in range(0, whole, FRAME):
            if self._is_cancelled():
                return
            self._push(data[i : i + FRAME])

    def commit(self) -> None:
        """Finalise the current phrase now and keep listening."""
        self._handle(self._endpointer.finish("manual"))

    def stop(self) -> None:
        """Flush everything that was recorded, then close."""
        if len(self._rest):
            self._push(np.pad(self._rest, (0, FRAME - len(self._rest))))
            self._rest = self._rest[:0]
        self._handle(self._endpointer.finish("stop"))
        if not self._is_cancelled():
            self._emit("session_end", session=self.id, segments=self._seq)

    def _push(self, frame: Audio) -> None:
        self._clock_ms += FRAME_MS
        self._handle(self._endpointer.push(frame, self._vad(frame)))

    def _handle(self, events: list[Event]) -> None:
        for event in events:
            if self._is_cancelled():
                return
            if event.kind == "start":
                self._stream = self._provider.open_phrase()
                self._partial = ""
                self._emit("speech_start", session=self.id, seq=self._seq + 1)
            elif event.kind == "audio" and self._stream and event.audio is not None:
                text = self._stream.feed(event.audio)
                if text and text != self._partial:
                    self._partial = text
                    self._emit("partial", session=self.id, seq=self._seq + 1, text=text)
            elif event.kind == "end":
                self._finalize(event.reason)
            elif event.kind == "drop":
                self._stream = None
                self._emit("discarded", session=self.id, seq=self._seq + 1, reason=event.reason)

    def _finalize(self, reason: str) -> None:
        stream, self._stream = self._stream, None
        if stream is None:
            return
        started = time.perf_counter()
        self._emit("finalizing", session=self.id, seq=self._seq + 1)
        raw = stream.finish().strip()
        text = self._process(raw).strip() if raw else ""
        if self._is_cancelled():
            return
        if not text:
            self._emit("discarded", session=self.id, seq=self._seq + 1, reason="empty")
            return
        self._seq += 1
        self.segments.append(Segment(self._seq, raw, text))
        fields: dict[str, Any] = {
            "session": self.id,
            "seq": self._seq,
            "raw": raw,
            "text": text,
            "reason": reason,
            "audio_ms": round(self._clock_ms),
            "finalize_ms": round((time.perf_counter() - started) * 1000, 1),
        }
        self._emit("segment", **fields)
