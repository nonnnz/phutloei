#!/bin/bash
# Checks the Rust dependencies against the RustSec advisories.
set -euo pipefail
cd "$(dirname "$0")/../apps/desktop/src-tauri"

# RUSTSEC-2026-0724 is in zbus, which speaks D-Bus and is used on Linux only. Tauri's plugins and keyring
# still need zbus 5, and the fix is in 6.9. The exception holds only while no system we ship contains it.
for target in x86_64-pc-windows-msvc aarch64-apple-darwin x86_64-apple-darwin; do
  if [ -n "$(cargo tree --locked --target "$target" --edges normal,build --invert zbus 2>/dev/null)" ]; then
    echo "zbus is part of the $target build, so RUSTSEC-2026-0724 applies" >&2
    exit 1
  fi
done

command -v cargo-audit >/dev/null || cargo install cargo-audit --locked
cargo audit --ignore RUSTSEC-2026-0724
