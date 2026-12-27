import hashlib
import http.server
import json
import threading

import pytest

from phutloei_worker.models import Cancelled, ModelError, ModelStore

DATA = {"a.onnx": bytes(range(256)) * 4000, "b.json": b"{}"}


@pytest.fixture
def server():
    class Handler(http.server.BaseHTTPRequestHandler):
        ranges = []
        corrupt = False
        cut = None

        def do_GET(self):
            body = DATA[self.path.rsplit("/", 1)[1]]
            start = 0
            if value := self.headers.get("Range"):
                start = int(value.split("=")[1].rstrip("-"))
                Handler.ranges.append(start)
            self.send_response(206 if start else 200)
            self.send_header("Content-Length", str(len(body) - start))
            self.end_headers()
            out = bytes(len(body) - start) if Handler.corrupt else body[start:]
            self.wfile.write(out[: Handler.cut] if Handler.cut else out)

        def log_message(self, *args):
            pass

    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    yield Handler, f"http://127.0.0.1:{httpd.server_port}"
    httpd.shutdown()


@pytest.fixture
def store(tmp_path, server):
    files = [
        {"path": n, "size": len(b), "sha256": hashlib.sha256(b).hexdigest()}
        for n, b in DATA.items()
    ]
    base = {"kind": "asr", "provider": "x", "options": {}, "repo": "o/r", "revision": "r1"}
    models = [{"id": "m", **base, "files": files}, {"id": "n", **base, "files": files[1:]}]
    catalog = tmp_path / "catalog.json"
    catalog.write_text(json.dumps({"models": models}))
    return ModelStore(tmp_path / "models", catalog, server[1])


def test_download_verify_remove(store):
    seen = []
    store.download("m", lambda d, t: seen.append((d, t)))
    assert store.verify("m") and seen[-1][0] == seen[-1][1]
    store.remove("m")
    assert not store.installed(store.get("m"))
    assert store.installed(store.get("n")), "files shared with another model must stay"


def test_interrupted_download_resumes(store, server):
    handler, _ = server
    handler.cut = 300_000
    with pytest.raises(ModelError, match="interrupted"):
        store.download("m", lambda d, t: None)
    handler.cut = None
    store.download("m", lambda d, t: None)
    assert handler.ranges and handler.ranges[0] == 300_000 and store.verify("m")


def test_corrupt_download_is_discarded(store, server):
    server[0].corrupt = True
    with pytest.raises(ModelError, match="checksum"):
        store.download("m", lambda d, t: None)
    assert not list(store.root.rglob("a.onnx*"))


def test_cancel_keeps_partial(store):
    with pytest.raises(Cancelled):
        store.download("m", lambda d, t: store.cancel("m"))
    assert list(store.root.rglob("*.part"))


def test_import_checks_hashes(store, tmp_path):
    src = tmp_path / "src"
    src.mkdir()
    for n, b in DATA.items():
        (src / n).write_bytes(b)
    assert store.import_folder(src) == "m" and store.verify("m")
    (src / "b.json").write_bytes(b"[]")
    with pytest.raises(ModelError):
        store.import_folder(src)


def test_missing_model(store):
    with pytest.raises(ModelError, match="not installed"):
        store.require("m")


def test_catalog_rejects_path_escape(tmp_path):
    entry = {"id": "e", "kind": "asr", "provider": "x", "options": {}, "repo": "o/r"}
    entry |= {"revision": "r", "files": [{"path": "../x", "size": 1, "sha256": "0" * 64}]}
    (tmp_path / "c.json").write_text(json.dumps({"models": [entry]}))
    with pytest.raises(ModelError):
        ModelStore(tmp_path, tmp_path / "c.json")
