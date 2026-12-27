#!/usr/bin/env python3
"""Regenerate models/manifests/catalog.json from models/manifests/sources.json.

Large files use the SHA-256 that Hugging Face records for the pinned revision. Small files are not
content-addressed by SHA-256 upstream, so they are downloaded at that revision and hashed here.
"""

import hashlib
import json
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "models" / "manifests"
HUB = "https://huggingface.co"


def get(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "phutloei"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def pin(model: dict) -> dict:
    repo, revision = model["repo"], model["revision"]
    meta = json.loads(get(f"{HUB}/api/models/{repo}/revision/{revision}?blobs=true"))
    assert meta["sha"] == revision and not meta.get("gated"), f"{repo}: moved or gated"
    blobs = {s["rfilename"]: s for s in meta["siblings"]}
    files = []
    for name in model["files"]:
        blob = blobs[name]
        if "lfs" in blob:
            digest, size = blob["lfs"]["sha256"], blob["lfs"]["size"]
        else:
            data = get(f"{HUB}/{repo}/resolve/{revision}/{name}")
            digest, size = hashlib.sha256(data).hexdigest(), len(data)
        files.append({"path": name, "size": size, "sha256": digest})
    return {**model, "files": files}


if __name__ == "__main__":
    sources = json.loads((ROOT / "sources.json").read_text("utf-8"))
    with ThreadPoolExecutor(8) as pool:
        models = list(pool.map(pin, sources["models"]))
    out = {"version": 1, "models": models}
    (ROOT / "catalog.json").write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n", "utf-8")
    for m in models:
        print(m["id"], round(sum(f["size"] for f in m["files"]) / 1e6), "MB")
