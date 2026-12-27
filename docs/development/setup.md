# Development

You need Node 22, [pnpm](https://pnpm.io), [uv](https://docs.astral.sh/uv/) and stable Rust. On macOS also
install the Xcode command line tools and CMake. On Windows install the Visual Studio C++ build tools and WebView2.

```bash
pnpm install
```

```bash
uv sync --project engines/ai-worker
```

```bash
pnpm dev
```

A development build runs the worker from `engines/ai-worker/.venv`, so Python changes need only a restart.
On macOS, permissions belong to the program that starts the app, which is usually your terminal.

## Checks

```bash
pnpm check
```

```bash
(cd engines/ai-worker && uv run ruff check . && uv run mypy && uv run pytest)
```

```bash
(cd apps/desktop/src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --lib)
```

Tests that use real weights are separate. They download about 530 MB:

```bash
(cd engines/ai-worker && uv run pytest -m model)
```

## End-to-end test, macOS

`tests/e2e/run.py` starts a debug build, feeds it speech from a file and types into a small test window. It
refuses to type unless that window is in front. Do not use the computer while it runs, about 30 seconds.

```bash
swiftc tests/e2e/TextTarget.swift -o /tmp/TextTarget
```

```bash
python3 tests/e2e/run.py apps/desktop/src-tauri/target/debug/phutloei /tmp/TextTarget speech.pcm /tmp --scenario focus
```

`speech.pcm` is raw 16 kHz mono 16-bit audio. Never commit recordings.

## Building an installer

```bash
python3 scripts/build_worker.py
```

```bash
CI=true pnpm --filter desktop tauri build --bundles app,dmg
```

`CI=true` skips the step that arranges icons in the disk image. It controls Finder and fails without permission.
On Windows use `--bundles nsis`. The first command packages the worker and runs its self-test.

## Changing models

Edit `models/manifests/sources.json`, then run `python3 scripts/pin_models.py`. It pins the revision and
records the hash of every file. Check the licence first and update `THIRD_PARTY.md`.
