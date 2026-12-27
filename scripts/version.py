#!/usr/bin/env python3
"""Keeps one version number in every file that needs it.

version.py            print the version, and fail if the files disagree
version.py 0.2.0      set a new version and start its section in CHANGELOG.md
version.py --notes    print the release notes of the current version
"""

import re
import sys
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCKED = r'(name = "{}"\nversion = ")([^"]+)'
FILES = {
    "package.json": r'("version": ")([^"]+)',
    "apps/desktop/package.json": r'("version": ")([^"]+)',
    "apps/desktop/src-tauri/tauri.conf.json": r'("version": ")([^"]+)',
    "apps/desktop/src-tauri/Cargo.toml": r'(?m)(^version = ")([^"]+)',
    "apps/desktop/src-tauri/Cargo.lock": LOCKED.format("phutloei"),
    "engines/ai-worker/pyproject.toml": r'(?m)(^version = ")([^"]+)',
    "engines/ai-worker/uv.lock": LOCKED.format("phutloei-worker"),
    "engines/ai-worker/src/phutloei_worker/__init__.py": r'(__version__ = ")([^"]+)',
}
CHANGELOG = ROOT / "CHANGELOG.md"


def read(name: str) -> str:
    return (ROOT / name).read_text("utf-8")


def current() -> str:
    found = {}
    for name, pattern in FILES.items():
        match = re.search(pattern, read(name))
        found[name] = match[2] if match else "missing"
    if len(set(found.values())) != 1:
        sys.exit("versions differ:\n" + "\n".join(f"  {v}  {k}" for k, v in found.items()))
    return next(iter(found.values()))


def bump(new: str) -> None:
    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", new):
        sys.exit("expected a version such as 0.2.0 or 0.2.0-beta.1")
    log = read("CHANGELOG.md")
    if f"## {new} " in log or not re.search(r"## Unreleased\s+[^#\s]", log):
        sys.exit("describe the changes under '## Unreleased' in CHANGELOG.md first")
    for name, pattern in FILES.items():
        text = re.sub(pattern, lambda m: m[1] + new, read(name), count=1)
        (ROOT / name).write_text(text, "utf-8")
    heading = f"## Unreleased\n\n## {new} - {date.today().isoformat()}"
    CHANGELOG.write_text(log.replace("## Unreleased", heading, 1), "utf-8")


def notes(version: str) -> str:
    match = re.search(rf"(?ms)^## {re.escape(version)} .*?\n(.*?)(?=^## |\Z)", read("CHANGELOG.md"))
    if not match or not match[1].strip():
        sys.exit(f"CHANGELOG.md has no notes for {version}")
    return f"""## Download

| Your computer | File |
| --- | --- |
| Windows 10 or 11, 64-bit | `Phutloei-windows-x64-setup.exe` |
| Mac with Apple Silicon, macOS 14 or later | `Phutloei-macos-arm64.dmg` |
| Mac with Intel, macOS 14 or later | `Phutloei-macos-x64.dmg` |

The [installation guide](https://github.com/nonnnz/phutloei/blob/v{version}/docs/user-guide/installation.md) \
explains the warnings that your system may show.

## Changes

{match[1].strip()}
"""


if __name__ == "__main__":
    argument = sys.argv[1] if len(sys.argv) > 1 else ""
    version = current()
    if argument == "--notes":
        sys.stdout.reconfigure(encoding="utf-8")
        print(notes(version))
    elif argument:
        bump(argument)
        print(f"{version} -> {current()}")
    else:
        print(version)
