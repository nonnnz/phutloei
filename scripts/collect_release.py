#!/usr/bin/env python3
"""Gathers release files under stable names, then writes updater metadata for signed builds.

collect_release.py PLATFORM OUT       after a build, on each platform
collect_release.py --latest OUT TAG   once, after all platforms were gathered
"""

import json
import shutil
import sys
from datetime import UTC, datetime
from pathlib import Path

BUNDLE = Path("apps/desktop/src-tauri/target/release/bundle")
REPO = "https://github.com/nonnnz/phutloei"
KINDS = {".dmg": ".dmg", ".app.tar.gz": ".app.tar.gz", ".exe": "-setup.exe"}
UPDATER = {
    "windows-x86_64": "windows-x64-setup.exe",
    "darwin-aarch64": "macos-arm64.app.tar.gz",
    "darwin-x86_64": "macos-x64.app.tar.gz",
}


def collect(platform: str, out: Path) -> None:
    out.mkdir(exist_ok=True)
    found = 0
    for source in sorted(BUNDLE.glob("*/*")):
        for suffix, ending in KINDS.items():
            for extra in ("", ".sig"):
                if source.is_file() and source.name.endswith(suffix + extra):
                    shutil.copy2(source, out / f"Phutloei-{platform}{ending}{extra}")
                    found += 1
    if not found:
        sys.exit("no installers were built")


def latest(out: Path, tag: str) -> None:
    platforms = {}
    for target, ending in UPDATER.items():
        file = out / f"Phutloei-{ending}"
        signature = file.with_name(file.name + ".sig")
        if file.exists() and signature.exists():
            url = f"{REPO}/releases/download/{tag}/{file.name}"
            platforms[target] = {"signature": signature.read_text(), "url": url}
    if not platforms:
        print("no signed updater files; latest.json was not written")
        return
    date = datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")
    data = {"version": tag.removeprefix("v"), "pub_date": date, "platforms": platforms}
    (out / "latest.json").write_text(json.dumps(data, indent=2))


if __name__ == "__main__":
    if sys.argv[1] == "--latest":
        latest(Path(sys.argv[2]), sys.argv[3])
    else:
        collect(sys.argv[1], Path(sys.argv[2]))
