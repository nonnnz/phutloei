"""Private framing between the desktop app and this worker.

One ordered pipe: every message is a single JSON line. An ``audio`` line announces ``bytes`` and is
followed by exactly that many raw s16le mono 16 kHz bytes. Keeping audio and control on the same
pipe means a ``stop`` can never overtake the audio recorded before it.
"""

from __future__ import annotations

import json
import threading
from collections.abc import Iterator
from typing import Any, BinaryIO

MAX_LINE = 4 * 1024 * 1024
MAX_AUDIO = 1024 * 1024

Message = dict[str, Any]


class ProtocolError(Exception):
    """The peer broke framing. The stream cannot be resynchronised."""


def read_messages(stream: BinaryIO) -> Iterator[tuple[Message, bytes]]:
    while True:
        line = stream.readline(MAX_LINE + 1)
        if not line:
            return
        if len(line) > MAX_LINE:
            raise ProtocolError("control line too long")
        if not line.strip():
            continue
        try:
            msg = json.loads(line)
        except ValueError as exc:
            raise ProtocolError("invalid JSON line") from exc
        if not isinstance(msg, dict) or not isinstance(msg.get("type"), str):
            raise ProtocolError("message without a type")
        payload = b""
        if msg["type"] == "audio":
            size = msg.get("bytes")
            if not isinstance(size, int) or not 0 <= size <= MAX_AUDIO or size % 2:
                raise ProtocolError("invalid audio frame size")
            payload = stream.read(size)
            if len(payload) != size:
                return
        yield msg, payload


class Writer:
    """Thread-safe NDJSON writer."""

    def __init__(self, stream: BinaryIO) -> None:
        self._stream = stream
        self._lock = threading.Lock()

    def send(self, type_: str, **fields: Any) -> None:
        data = json.dumps({"type": type_, **fields}, ensure_ascii=False).encode() + b"\n"
        with self._lock:
            self._stream.write(data)
            self._stream.flush()
