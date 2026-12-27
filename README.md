<p align="center"><img src="assets/generated/app-icon.svg" width="96" alt=""></p>
<h1 align="center">Phutloei · พูดเลย</h1>
<p align="center">Just speak. Your words appear.</p>

Phutloei is a voice dictation app for Windows and macOS. Click any text field, press a shortcut and talk.
Each time you pause, the phrase is typed where your cursor is. Speech is recognised on your computer.

It is built for Thai mixed with English, and it is open source.

> **Status: 0.1, early.** Used and tested on one Apple Silicon Mac. The Windows and Intel Mac builds are
> compiled and smoke tested in CI, but nobody has dictated with them yet. Installers are not signed.
> See [known issues](memories/KNOWN_ISSUES.md).

## How it works

1. Click a text field and press **Ctrl + Alt + Space** (**Control + Option + Space** on a Mac).
2. Speak. A small bar shows what is being heard.
3. Pause for 0.7 seconds and the phrase is typed. Keep talking for as long as you like.
4. Press the shortcut again to stop. A small wheel offers copy, translate, Google Translate and edit, then goes away.

Phutloei never presses Enter, never types into password fields, and holds the text if you switch to another app.

## Install

Read the [installation guide](docs/user-guide/installation.md). On first run you pick a speech model to download.

| Model | Download | Memory | Text while speaking |
| --- | --- | --- | --- |
| VISAI OpenSpeech Streaming, CTC (default) | 268 MB | 560 MB | yes |
| VISAI OpenSpeech Streaming, decoder | 545 MB | 990 MB | yes |
| Paxa PoopeyASR 50M | 57 MB | 320 MB | yes |
| Typhoon ASR Edge | 45 MB | not measured | no, per phrase |
| Lomasub Open 166M | 487 MB | not measured | no, per phrase |

Models are not part of this repository or the installer. Each has [its own licence](THIRD_PARTY.md).

## Privacy

- Audio is processed in memory and never saved.
- There is no telemetry and no account.
- The microphone is open only while you dictate or test it in Settings.
- History is off until you turn it on.
- Text leaves the computer only if you choose Google Translate, or set up a language server yourself.

## Speed

On an Apple M5 Pro, text is committed about 0.55 seconds after you stop talking, and that includes the pause
that ends the phrase. No other computer has been measured. Numbers and method: [benchmarks](memories/BENCHMARKS.md).

## Documentation

- [Installation](docs/user-guide/installation.md) and [user guide](docs/user-guide/using-phutloei.md)
- [Development](docs/development/setup.md) and [releasing](docs/development/releasing.md)
- [Architecture](docs/architecture/overview.md) and [decisions](docs/decisions/)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## Licence

The source code is [Apache-2.0](LICENSE). Model weights and bundled libraries keep their own licences.
