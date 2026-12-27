#!/usr/bin/env python3
"""Builds the self-contained worker and places it where Tauri bundles it from."""

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ENGINE = ROOT / "engines/ai-worker"
TARGET = ROOT / "apps/desktop/src-tauri/worker"


def main() -> None:
    subprocess.run(
        ["uv", "run", "--frozen", "pyinstaller", "--noconfirm", "--log-level", "ERROR", "worker.spec"],
        cwd=ENGINE,
        check=True,
    )
    shutil.rmtree(TARGET, ignore_errors=True)
    shutil.copytree(ENGINE / "dist/worker", TARGET, symlinks=False)
    # Git ignores the folder; Tauri needs it to exist even in builds without a worker.
    (TARGET / ".keep").touch()

    # The frozen worker must start, load its text pipeline and answer.
    exe = TARGET / ("phutloei-worker.exe" if sys.platform == "win32" else "phutloei-worker")
    config = {"model": "none", "vocabulary": {"โพสเกรส": "PostgreSQL"}, "text": {"spelling": True}}
    messages = [
        {"type": "configure", "id": 1, "config": config},
        {"type": "process", "id": 2, "text": "ต่อกับโพสเกรส"},
        {"type": "selftest", "id": 3},
    ]
    with tempfile.TemporaryDirectory() as models:
        result = subprocess.run(
            [exe, "--models-dir", models, "--catalog", ROOT / "models/manifests/catalog.json"],
            input="".join(json.dumps(m) + "\n" for m in messages).encode(),
            capture_output=True,
            timeout=120,
        )
    replies = {r["id"]: r for r in map(json.loads, result.stdout.splitlines()) if "id" in r}
    if replies.get(2, {}).get("result", {}).get("text") != "ต่อกับ PostgreSQL" or not replies[3]["ok"]:
        sys.exit(f"worker self-test failed\n{result.stdout.decode()}\n{result.stderr.decode()}")
    size = sum(f.stat().st_size for f in TARGET.rglob("*") if f.is_file())
    print(f"worker ready, {size / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
