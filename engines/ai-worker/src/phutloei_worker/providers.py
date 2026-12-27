"""Interchangeable speech recognisers behind one small interface."""

from __future__ import annotations

from abc import ABC, abstractmethod
from pathlib import Path
from typing import Any

import numpy as np

from .endpoint import Audio


class ASRStream(ABC):
    """One phrase. Text returned is always the full phrase so far, never a delta."""

    @abstractmethod
    def feed(self, audio: Audio) -> str: ...

    @abstractmethod
    def finish(self) -> str: ...


class ASRProvider(ABC):
    """A loaded model. Static capabilities live in the model catalog."""

    #: True only when partial text is produced while audio is still arriving.
    streaming: bool = False
    #: No integrated runtime currently implements boosting, so none claims it.
    keyword_boosting: bool = False
    #: Some models recognise the first syllable better after a short silence (see BENCHMARKS.md).
    lead_silence_ms: int = 0

    def open_phrase(self) -> ASRStream:
        stream = self.create_stream()
        if self.lead_silence_ms:
            stream.feed(np.zeros(16 * self.lead_silence_ms, dtype=np.float32))
        return stream

    @abstractmethod
    def create_stream(self) -> ASRStream: ...

    def warm_up(self) -> None:
        stream = self.create_stream()
        stream.feed(np.zeros(16_000, dtype=np.float32))
        stream.finish()


class _PaxaStream(ASRStream):
    def __init__(self, model: Any) -> None:
        self._s = model.stream()

    def feed(self, audio: Audio) -> str:
        return str(self._s.feed(audio)["text"])

    def finish(self) -> str:
        return str(self._s.finish()["text"])


class PaxaProvider(ASRProvider):
    streaming = True

    def __init__(self, path: Path, options: dict[str, Any], threads: int, device: str) -> None:
        from pythaiasr.paxa_poopeyasr import PaxaPoopeyASR

        self._m = PaxaPoopeyASR(
            str(path), device=device, precision=options["precision"], num_threads=threads
        )

    def create_stream(self) -> ASRStream:
        return _PaxaStream(self._m)


class _VisaiStream(ASRStream):
    def __init__(self, model: Any) -> None:
        self._m = model
        self._s = model.create_stream()

    def _text(self) -> str:
        # Decode the whole phrase: per-chunk decoding loses the spaces between English words.
        ids = [t[0] for t in self._s.tokens] if self._m.mode == "ctc-stream" else self._s._dec_out
        return str(self._m.detok.decode(ids)).strip() if ids else ""

    def feed(self, audio: Audio) -> str:
        self._s.process_chunk(audio)
        return self._text()

    def finish(self) -> str:
        self._s.flush()
        return self._text()


class VisaiProvider(ASRProvider):
    streaming = True

    def __init__(self, path: Path, options: dict[str, Any], threads: int, device: str) -> None:
        from pythaiasr.visai_openspeech import VisaiOpenSpeechStreaming

        self._m = VisaiOpenSpeechStreaming(
            str(path),
            precision=options["precision"],
            mode=options["mode"],
            chunk_size=options["chunk"],
            device=device,
            num_threads=threads,
        )

    def create_stream(self) -> ASRStream:
        return _VisaiStream(self._m)


class _SegmentedStream(ASRStream):
    """For whole-clip models: no partials, one result when the phrase ends."""

    def __init__(self, model: Any) -> None:
        self._m = model
        self._audio: list[Audio] = []

    def feed(self, audio: Audio) -> str:
        self._audio.append(audio)
        return ""

    def finish(self) -> str:
        if not self._audio:
            return ""
        return str(self._m.transcribe(np.concatenate(self._audio))).strip()


class TyphoonEdgeProvider(ASRProvider):
    """The weights are cache-aware, but PyThaiASR only exposes whole-clip decoding for them."""

    def __init__(self, path: Path, options: dict[str, Any], threads: int, device: str) -> None:
        from pythaiasr.typhoon_edge import TyphoonASREdgeStreaming

        self._m = TyphoonASREdgeStreaming(
            str(path), precision=options["precision"], device=device, num_threads=threads
        )

    def create_stream(self) -> ASRStream:
        return _SegmentedStream(self._m)


class LomasubProvider(ASRProvider):
    def __init__(self, path: Path, options: dict[str, Any], threads: int, device: str) -> None:
        from pythaiasr.lomasub import LomasubWhisperASR

        self._m = LomasubWhisperASR(
            encoder_path=path / "encoder_model.onnx",
            decoder_path=path / "decoder_model.onnx",
            decoder_with_past_path=path / "decoder_with_past_model.onnx",
            tokenizer_path=path / "tokenizer.json",
            config_path=path / "config.json",
            generation_config_path=path / "generation_config.json",
            precision=options["precision"],
            device=device,
        )

    def create_stream(self) -> ASRStream:
        return _SegmentedStream(self._m)


REGISTRY: dict[str, type[Any]] = {
    "paxa": PaxaProvider,
    "visai-streaming": VisaiProvider,
    "typhoon-edge": TyphoonEdgeProvider,
    "lomasub": LomasubProvider,
}


def create_provider(
    kind: str, path: Path, options: dict[str, Any], threads: int, device: str
) -> ASRProvider:
    if kind not in REGISTRY:
        raise ValueError(f"unknown ASR provider: {kind}")
    provider: ASRProvider = REGISTRY[kind](path, options, threads, device)
    provider.lead_silence_ms = int(options.get("lead_silence_ms", 0))
    return provider
