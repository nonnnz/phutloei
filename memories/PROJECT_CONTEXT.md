# Project context

Phutloei (พูดเลย, "just speak") is a system-wide, local-first dictation app for Windows and macOS. Primary
language: Thai mixed with English technical terms. Repository: https://github.com/nonnnz/phutloei, Apache-2.0.

The whole product: click an input, press a shortcut, speak, pause, watch the words appear, continue, stop. A
small wheel appears and disappears. Everything else is secondary.

- `apps/desktop`: Tauri v2 app in Rust and React
- `engines/ai-worker`: Python worker for speech, text and translation
- `packages/contracts`: protocol examples that both sides test
- `models/manifests`, `vocabulary`, `benchmarks`, `scripts`, `tests/e2e`, `assets`

See ARCHITECTURE.md, PRODUCT_REQUIREMENTS.md and DESIGN_SYSTEM.md in this folder.
