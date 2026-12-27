<div align="center">

<img src="assets/generated/app-icon.svg" width="92" alt="">

# Phutloei · พูดเลย

**Just speak. Your words appear.**

Voice typing on Windows and macOS, in the apps you already use.<br>
Made for Thai mixed with English. Runs on your computer, not in the cloud.

[![Latest release](https://img.shields.io/github/v/release/nonnnz/phutloei?label=release&color=3f7d6e)](https://github.com/nonnnz/phutloei/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/nonnnz/phutloei/ci.yml?branch=main&label=checks)](https://github.com/nonnnz/phutloei/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/licence-Apache--2.0-5d6864)](LICENSE)

[**Download for Windows**](https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-windows-x64-setup.exe)
 · [**Mac, Apple Silicon**](https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-macos-arm64.dmg)
 · [**Mac, Intel**](https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-macos-x64.dmg)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.webp">
  <img src="docs/images/demo-light.webp" width="760" alt="Animation: press the shortcut, speak Thai mixed with English, and each phrase is typed into a note when you pause. A wheel then offers copy, translate and edit.">
</picture>

<sub>Illustration of the flow. The bar and wheel look like this in the app.</sub>

</div>

**ภาษาไทย:** คลิกช่องข้อความใดก็ได้ กดคีย์ลัด แล้วพูด เมื่อเว้นจังหวะ ข้อความจะถูกพิมพ์ให้ทันที
รองรับไทยปนอังกฤษ และประมวลผลเสียงในเครื่องของคุณ

## Install

Use a download link above, or one command. Both scripts check the file's SHA-256 before installing.

**Windows 10 or 11**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/nonnnz/phutloei/main/install.ps1 | iex
```

**macOS 14 or later**, in Terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/nonnnz/phutloei/main/install.sh | bash
```

Run the same command again to update. You need no Python or other tools. The first time, choose a speech model
to download, from 45 MB.

> [!NOTE]
> Phutloei is new and its installers are not signed yet, so Windows or macOS may warn you about a downloaded
> file. The [installation guide](docs/user-guide/installation.md) shows what to do. On a Mac, also allow
> Accessibility, which lets Phutloei type into other apps.

## Use it

1. **Click** any text field.
2. **Press** <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>Space</kbd>, or <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>Space</kbd> on a Mac.
3. **Speak.** Pause for a moment and the phrase is typed. Keep going as long as you like.
4. **Press** the shortcut again to stop.

### Your keys, or your mouse

Click a shortcut in Settings and press what you want: <kbd>Ctrl</kbd> with any key, a function key, or the
**back or forward button on your mouse**. Phutloei takes over that button, so the page underneath does not go back.
Hold-to-talk works with both.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/shortcuts-dark.webp">
  <img src="docs/images/shortcuts-light.webp" width="760" alt="Shortcut settings, with the mouse back button set to push to talk.">
</picture>

## What it does

- **Types where you are.** Straight into the field you clicked, with no window to copy from.
- **Follows your pauses.** Text appears phrase by phrase. It is never typed twice or rewritten.
- **Stays careful.** It never presses Enter, skips password fields, and waits if you switch to another app.
- **Translates.** Turn Thai into English offline, or open the text in Google Translate.
- **Learns your words.** Add names and terms that the model spells wrong.
- **Speaks Thai too.** Settings are in English and Thai, light and dark.

## Private by design

- Your voice is processed in memory and never saved or sent anywhere.
- There is no account and no telemetry. History is off until you turn it on.
- The microphone is on only while you dictate or test it.
- Text leaves your computer only if you open Google Translate or connect a language server yourself.

## Speech models

Pick one in Settings. All run on an ordinary processor, without a graphics card.

| Model | Download | Memory | Best for |
| --- | --- | --- | --- |
| **VISAI Streaming, CTC** (default) | 268 MB | 560 MB | Everyday use |
| VISAI Streaming, decoder | 545 MB | 990 MB | Best accuracy in our test |
| Paxa PoopeyASR 50M | 57 MB | 320 MB | Older or smaller computers |
| Typhoon ASR Edge | 45 MB | not measured | Smallest download; no live text |
| Lomasub Open 166M | 487 MB | not measured | Whisper-based; no live text |

On an Apple M5 Pro, text lands about 0.55 seconds after you stop speaking. Other computers have not been
measured. See the [method and results](memories/BENCHMARKS.md).

## Good to know

This is an early version. It has been tested most on Apple Silicon, using recorded speech and a simple text
window. Some apps may refuse simulated typing; pasting is available as a setting. Windows and Intel Mac
builds are installed and started automatically for every change, but have had little use by people. English
technical terms inside Thai sentences are often misspelled. The full list is in
[known issues](memories/KNOWN_ISSUES.md). [Reports](https://github.com/nonnnz/phutloei/issues) are welcome, above all from Windows.

## More

| | |
| --- | --- |
| **Using it** | [User guide](docs/user-guide/using-phutloei.md) · [Installation](docs/user-guide/installation.md) · [Changelog](CHANGELOG.md) · [All releases](https://github.com/nonnnz/phutloei/releases) |
| **Building it** | [Development](docs/development/setup.md) · [Releasing](docs/development/releasing.md) · [Architecture](docs/architecture/overview.md) · [Decisions](docs/decisions/) |
| **Taking part** | [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code of conduct](CODE_OF_CONDUCT.md) |

The source code is [Apache-2.0](LICENSE). Models are downloaded separately and have
[their own licences](THIRD_PARTY.md).
