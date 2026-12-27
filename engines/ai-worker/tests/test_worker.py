"""Drives the real worker process over its pipes."""

import io
import json
import subprocess
import sys
from pathlib import Path

import pytest

from phutloei_worker.__main__ import Worker
from phutloei_worker.models import ModelStore
from phutloei_worker.protocol import ProtocolError, Writer, read_messages

ROOT = Path(__file__).resolve().parents[3]
CATALOG = ROOT / "models/manifests/catalog.json"
CONTRACT = json.loads((ROOT / "packages/contracts/messages.json").read_text("utf-8"))


def spawn(tmp_path, *messages):
    data = b"".join(m if isinstance(m, bytes) else json.dumps(m).encode() + b"\n" for m in messages)
    done = subprocess.run(  # noqa: S603
        [sys.executable, "-m", "phutloei_worker", "--models-dir", tmp_path, "--catalog", CATALOG],
        input=data,
        capture_output=True,
        timeout=60,
    )
    assert done.returncode == 0, done.stderr.decode()
    return [json.loads(line) for line in done.stdout.splitlines()]


def test_every_contract_message_has_a_handler(tmp_path):
    worker = Worker(ModelStore(tmp_path, CATALOG), Writer(io.BytesIO()))
    known = {*worker.handlers, *worker.jobs, "audio", "models.cancel", "shutdown"}
    sent = {m["type"] for m in CONTRACT["to_worker"]}
    assert sent <= known
    configure = CONTRACT["to_worker"][0]
    worker.configure(configure)
    assert worker.pipeline("โพสเกรส") == "PostgreSQL"


def test_process_lifecycle(tmp_path):
    out = spawn(
        tmp_path,
        CONTRACT["to_worker"][0],
        {"type": "start", "id": 2, "session": "a"},
        {"type": "audio", "session": "a", "bytes": 4},
        b"\x00\x00\n{",  # raw audio may contain newlines and braces
        {"type": "stop", "session": "a"},
        {"type": "nope", "id": 3},
        {"type": "models.list", "id": 4},
    )
    assert out[0]["type"] == "ready" and out[0]["protocol"] == CONTRACT["protocol"]
    by_id = {m["id"]: m for m in out if m["type"] == "response"}
    assert by_id[1]["ok"]
    assert not by_id[2]["ok"] and "not installed" in by_id[2]["message"]
    assert {"type": "session_end", "session": "a", "segments": 0} in out
    assert by_id[3]["code"] == "unknown_message"
    assert len(by_id[4]["result"]["models"]) >= 5


@pytest.mark.parametrize("data", [b"nope\n", b'{"type":"audio","bytes":3}\n', b"[]\n"])
def test_bad_framing(data):
    with pytest.raises(ProtocolError):
        list(read_messages(io.BytesIO(data)))
