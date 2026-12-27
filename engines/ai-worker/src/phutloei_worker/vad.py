"""Silero VAD (MIT), run directly on ONNX Runtime without PyTorch."""

from __future__ import annotations

import importlib.util
import sys
from pathlib import Path

import numpy as np
import onnxruntime as ort

from .endpoint import FRAME, SAMPLE_RATE, Audio

_FILE = "silero_vad_16k_op15.onnx"
_CONTEXT = 64


def _model_path() -> Path:
    if bundled := getattr(sys, "_MEIPASS", None):
        return Path(bundled) / "silero_vad" / "data" / _FILE
    # Locate without importing: the package itself needs PyTorch, the weights do not.
    spec = importlib.util.find_spec("silero_vad")
    if spec is None or not spec.submodule_search_locations:
        raise RuntimeError("silero-vad is not installed")
    return Path(next(iter(spec.submodule_search_locations))) / "data" / _FILE


class SileroVAD:
    def __init__(self) -> None:
        options = ort.SessionOptions()
        options.intra_op_num_threads = options.inter_op_num_threads = 1
        self._session = ort.InferenceSession(
            str(_model_path()), sess_options=options, providers=["CPUExecutionProvider"]
        )
        self._sr = np.array(SAMPLE_RATE, dtype=np.int64)
        self.reset()

    def reset(self) -> None:
        self._state = np.zeros((2, 1, 128), dtype=np.float32)
        self._context = np.zeros(_CONTEXT, dtype=np.float32)

    def __call__(self, frame: Audio) -> float:
        if len(frame) != FRAME:
            raise ValueError(f"VAD frames must be {FRAME} samples")
        x = np.concatenate([self._context, frame])
        prob, self._state = self._session.run(
            None, {"input": x[None, :], "state": self._state, "sr": self._sr}
        )
        self._context = frame[-_CONTEXT:]
        return float(prob[0, 0])
