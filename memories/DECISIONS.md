# Decisions

- [Tauri app with a Python worker process](../docs/decisions/0001-tauri-and-python-worker.md)
- [Private pipes instead of a local server](../docs/decisions/0002-private-pipes.md)
- [VISAI Streaming CTC is the default model](../docs/decisions/0003-default-model.md)
- [Type only finished phrases](../docs/decisions/0004-commit-on-pause.md)
- [Simulated typing first, paste as an option](../docs/decisions/0005-typing-method.md)
- [Use the PyThaiNLP build of Paxa](../docs/decisions/0006-paxa-mirror.md)
- [Updates need a signing key](../docs/decisions/0007-signed-updates.md)

Smaller choices:

- Update signing started with 0.1.1. 0.1.0 has no key built in and must be replaced by hand.
- Mouse buttons use a system hook, installed only while one is assigned. Web views do not report every button, so
  recording uses the hook too.
- `scripts/version.py` is the only way to change the version. CI fails if the files disagree.
- Python 3.12, because all model libraries have wheels for it on every platform.
- Intel Macs use the last ONNX Runtime and SentencePiece releases that still have x86_64 wheels.
- PyTorch is excluded. `silero-vad` is installed only for its ONNX weights.
- Paxa and the VISAI decoder get 240 ms of silence before each phrase, because it lowered their error rate.
