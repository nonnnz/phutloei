"""Worker entry point: one reader thread, one inference loop, short-lived job threads."""

from __future__ import annotations

import argparse
import contextlib
import importlib
import logging
import os
import queue
import sys
import threading
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from . import PROTOCOL_VERSION, __version__
from .dictation import DictationSession
from .endpoint import EndpointConfig
from .models import Cancelled, ModelStore
from .protocol import Message, ProtocolError, Writer, read_messages
from .providers import ASRProvider, create_provider
from .text import TextConfig, TextPipeline
from .translate import ENHANCE_PROMPT, TRANSLATE_PROMPT, LocalTranslator, chat, tls_context
from .vad import SileroVAD

log = logging.getLogger("phutloei")


def default_threads() -> int:
    # Small recognisers slow down with many threads, and dictation shares the CPU with real work.
    return max(1, min(4, (os.cpu_count() or 2) // 2))


class Worker:
    def __init__(self, store: ModelStore, writer: Writer) -> None:
        self.store = store
        self.out = writer
        self.queue: queue.Queue[tuple[Message, bytes]] = queue.Queue()
        self.cancelled: set[str] = set()
        self.config: dict[str, Any] = {}
        self.pipeline = TextPipeline(TextConfig(), {})
        self.provider: ASRProvider | None = None
        self.loaded: tuple[Any, ...] | None = None
        self.vad: SileroVAD | None = None
        self.session: DictationSession | None = None
        self.translator: tuple[str, LocalTranslator] | None = None
        self.translate_lock = threading.Lock()
        self.last_used = time.monotonic()
        self.handlers: dict[str, Callable[[Message], Any]] = {
            "configure": self.configure,
            "load": lambda m: self.ensure_loaded(),
            "unload": lambda m: self.unload(),
            "start": self.start,
            "commit": self.commit,
            "stop": self.stop,
            "cancel": self.cancel,
            "process": lambda m: {"text": self.pipeline(str(m["text"]))},
            "models.list": lambda m: {"models": self.store.describe()},
            "models.remove": self.remove_model,
            "diagnostics": lambda m: self.diagnostics(),
            "selftest": lambda m: self.selftest(),
        }
        # These may take long, so they never run on the inference loop.
        self.jobs: dict[str, Callable[[Message], Any]] = {
            "translate": self.translate,
            "enhance": self.enhance,
            "models.download": self.download,
            "models.verify": lambda m: {"valid": self.store.verify(m["model"])},
            "models.import": lambda m: {"model": self.store.import_folder(Path(m["path"]))},
        }

    # -- plumbing ---------------------------------------------------------------------------

    def read(self, stream: Any) -> None:
        try:
            for msg, payload in read_messages(stream):
                # Cancellation must overtake audio that is still queued.
                if msg["type"] == "cancel":
                    self.cancelled.add(str(msg.get("session")))
                elif msg["type"] == "models.cancel":
                    self.store.cancel(str(msg.get("model")))
                    self.reply(msg, {})
                    continue
                self.queue.put((msg, payload))
        except ProtocolError as exc:
            log.error("protocol error: %s", exc)
        self.queue.put(({"type": "shutdown"}, b""))

    def run(self) -> None:
        self.out.send("ready", protocol=PROTOCOL_VERSION, version=__version__, pid=os.getpid())
        while True:
            try:
                msg, payload = self.queue.get(timeout=15)
            except queue.Empty:
                self.maybe_unload()
                continue
            kind = msg["type"]
            if kind == "shutdown":
                return
            if kind == "audio":
                self.audio(msg, payload)
            elif kind in self.jobs:
                threading.Thread(
                    target=self.guard, args=(msg, self.jobs[kind]), daemon=True
                ).start()
            elif kind in self.handlers:
                self.guard(msg, self.handlers[kind])
            else:
                self.fail(msg, "unknown_message", f"unknown message type: {kind}")

    def guard(self, msg: Message, handler: Callable[[Message], Any]) -> None:
        try:
            self.reply(msg, handler(msg) or {})
        except Cancelled:
            self.fail(msg, "cancelled", "cancelled")
        except Exception as exc:
            # Messages may contain transcripts, so only the type of failure is logged.
            log.error("%s failed: %s", msg["type"], type(exc).__name__)
            self.fail(msg, type(exc).__name__, str(exc))

    def reply(self, msg: Message, result: dict[str, Any]) -> None:
        if "id" in msg:
            self.out.send("response", id=msg["id"], ok=True, result=result)

    def fail(self, msg: Message, code: str, message: str) -> None:
        if "id" in msg:
            self.out.send("response", id=msg["id"], ok=False, code=code, message=message)
        else:
            self.out.send("error", code=code, message=message, session=msg.get("session"))

    # -- configuration and model lifetime ---------------------------------------------------

    def configure(self, msg: Message) -> None:
        config = msg["config"]
        EndpointConfig(**config.get("endpoint", {}))
        self.pipeline = TextPipeline(
            TextConfig.from_dict(config.get("text", {})), config.get("vocabulary", {})
        )
        self.config = config

    def ensure_loaded(self) -> dict[str, Any]:
        self.last_used = time.monotonic()
        model = str(self.config.get("model", ""))
        threads = int(self.config.get("threads") or default_threads())
        device = str(self.config.get("device", "cpu"))
        wanted = (model, threads, device)
        if self.provider is None or self.loaded != wanted:
            entry, path = self.store.require(model)
            if entry.kind != "asr":
                raise ValueError(f"{model} is not a speech model")
            started = time.perf_counter()
            self.out.send("model_status", model=model, status="loading")
            self.provider = self.loaded = None
            try:
                provider = create_provider(entry.provider, path, entry.options, threads, device)
                provider.warm_up()
            except Exception:
                self.out.send("model_status", model=model, status="failed")
                raise
            self.provider, self.loaded = provider, wanted
            ms = round((time.perf_counter() - started) * 1000)
            self.out.send("model_status", model=model, status="ready", load_ms=ms)
        if self.vad is None:
            self.vad = SileroVAD()
        return {"model": model, "streaming": self.provider.streaming, "threads": threads}

    def unload(self) -> None:
        if self.session is not None:
            raise RuntimeError("a dictation session is active")
        self.provider = self.loaded = None
        with self.translate_lock:
            self.translator = None
        self.out.send("model_status", model=self.config.get("model"), status="unloaded")

    def maybe_unload(self) -> None:
        minutes = self.config.get("retention_minutes")
        idle = time.monotonic() - self.last_used
        if minutes and self.provider and self.session is None and idle > minutes * 60:
            self.unload()

    def remove_model(self, msg: Message) -> None:
        if self.loaded and self.loaded[0] == msg["model"]:
            self.unload()
        self.store.remove(msg["model"])

    # -- dictation --------------------------------------------------------------------------

    def start(self, msg: Message) -> dict[str, Any]:
        session_id = str(msg["session"])
        info = self.ensure_loaded()
        if self.provider is None or self.vad is None:
            raise RuntimeError("model is not loaded")
        self.vad.reset()
        self.session = DictationSession(
            session_id,
            self.provider,
            self.vad,
            EndpointConfig(**self.config.get("endpoint", {})),
            self.pipeline,
            self.out.send,
            lambda: session_id in self.cancelled,
        )
        return info

    def current(self, msg: Message) -> DictationSession | None:
        session = self.session
        return session if session and session.id == msg.get("session") else None

    def audio(self, msg: Message, payload: bytes) -> None:
        if session := self.current(msg):
            self.last_used = time.monotonic()
            try:
                session.feed(payload)
            except Exception as exc:
                log.error("inference failed: %s", type(exc).__name__)
                self.session = None
                self.out.send(
                    "error", code="inference_failed", message=str(exc), session=session.id
                )

    def commit(self, msg: Message) -> None:
        if session := self.current(msg):
            session.commit()

    def stop(self, msg: Message) -> None:
        if session := self.current(msg):
            try:
                session.stop()
            finally:
                self.session = None
        else:
            # Always answer, so the app never waits for a session that already failed.
            self.out.send("session_end", session=msg.get("session"), segments=0)

    def cancel(self, msg: Message) -> None:
        if self.current(msg):
            self.session = None
        self.cancelled.discard(str(msg.get("session")))

    # -- jobs -------------------------------------------------------------------------------

    def translate(self, msg: Message) -> dict[str, Any]:
        phrases = [str(p) for p in msg["phrases"]]
        if remote := msg.get("remote"):
            return {"text": chat(remote, TRANSLATE_PROMPT, "\n".join(phrases)), "external": True}
        model = str(msg.get("model") or "opus-mt-th-en")
        with self.translate_lock:
            if self.translator is None or self.translator[0] != model:
                _, path = self.store.require(model)
                self.translator = (model, LocalTranslator(path, default_threads()))
            return {"text": self.translator[1].translate(phrases), "external": False}

    def enhance(self, msg: Message) -> dict[str, Any]:
        return {"text": chat(msg["remote"], ENHANCE_PROMPT, str(msg["text"]))}

    def download(self, msg: Message) -> None:
        model = str(msg["model"])
        last = 0.0

        def progress(done: int, total: int) -> None:
            nonlocal last
            now = time.monotonic()
            if now - last > 0.2 or done == total:
                last = now
                self.out.send("download_progress", model=model, done=done, total=total)

        self.store.download(model, progress)

    def diagnostics(self) -> dict[str, Any]:
        import onnxruntime

        return {
            "version": __version__,
            "protocol": PROTOCOL_VERSION,
            "python": sys.version.split()[0],
            "onnxruntime": onnxruntime.__version__,
            "execution_providers": onnxruntime.get_available_providers(),
            "loaded": self.loaded[0] if self.loaded else None,
            "threads": self.loaded[1] if self.loaded else default_threads(),
        }

    def selftest(self) -> dict[str, Any]:
        """Import every native runtime, to catch files missing from a packaged build."""
        import ctranslate2
        import numpy as np
        import sentencepiece

        for module in ("paxa_poopeyasr", "visai_openspeech", "typhoon_edge", "lomasub"):
            importlib.import_module(f"pythaiasr.{module}")
        SileroVAD()(np.zeros(512, dtype=np.float32))
        tls_context()
        everything = TextConfig(spelling=True, numbers=True, fillers=True, punctuation=False)
        TextPipeline(everything, {"โพสเกรส": "PostgreSQL"})("เอ่อ สองร้อยบาท ประเทษไทย โพสเกรส")
        return {"ctranslate2": ctranslate2.__version__, "sentencepiece": sentencepiece.__version__}


def main() -> None:
    parser = argparse.ArgumentParser(prog="phutloei-worker")
    parser.add_argument("--models-dir", type=Path, required=True)
    parser.add_argument("--catalog", type=Path, required=True)
    args = parser.parse_args()
    logging.basicConfig(stream=sys.stderr, level=logging.INFO, format="%(levelname)s %(message)s")

    # Libraries may print; stdout belongs to the protocol.
    protocol_out = os.fdopen(os.dup(1), "wb")
    os.dup2(2, 1)
    sys.stdout = sys.stderr

    worker = Worker(ModelStore(args.models_dir, args.catalog), Writer(protocol_out))
    threading.Thread(target=worker.read, args=(sys.stdin.buffer,), daemon=True).start()
    with contextlib.suppress(BrokenPipeError, KeyboardInterrupt):
        worker.run()
    # Skip native thread-pool teardown, which can hang while downloads are running.
    sys.stderr.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
