"""Downloads and runs real models. Only with `pytest -m model`; see .github/workflows/models.yml."""

import os
from pathlib import Path

import numpy as np
import pytest

from phutloei_worker.models import ModelStore
from phutloei_worker.providers import create_provider
from phutloei_worker.translate import LocalTranslator

pytestmark = pytest.mark.model
CATALOG = Path(__file__).resolve().parents[3] / "models/manifests/catalog.json"


@pytest.fixture(scope="module")
def store(tmp_path_factory):
    root = os.environ.get("PHUTLOEI_MODELS")
    return ModelStore(Path(root) if root else tmp_path_factory.mktemp("models"), CATALOG)


@pytest.mark.parametrize("model", ["paxa-poopeyasr-50m", "typhoon-asr-edge", "visai-streaming-ctc"])
def test_speech_model(store, model):
    store.download(model, lambda done, total: None)
    assert store.verify(model)
    entry, path = store.require(model)
    provider = create_provider(entry.provider, path, entry.options, 2, "cpu")
    assert provider.streaming is entry.info["streaming"]
    provider.warm_up()
    stream = provider.open_phrase()
    noise = np.random.default_rng(0).normal(0, 0.001, 32_000).astype(np.float32)
    assert isinstance(stream.feed(noise), str) and isinstance(stream.finish(), str)


def test_translation(store):
    store.download("opus-mt-th-en", lambda done, total: None)
    translator = LocalTranslator(store.require("opus-mt-th-en")[1], 2)
    text = translator.translate(["ช่วยสร้าง API ด้วย FastAPI แล้วเชื่อมต่อกับ PostgreSQL", "Keep this."])
    assert "FastAPI" in text and "PostgreSQL" in text and text.endswith("Keep this.")
