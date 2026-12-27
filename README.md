<div align="center">

<img src="assets/generated/app-icon.svg" width="92" alt="">

# Phutloei · พูดเลย

**Just speak. Your words appear.**

Voice typing on Windows and macOS, in the apps you already use.<br>
Made for Thai mixed with English. Runs on your computer, not in the cloud.

[![Latest release](https://badgen.net/github/release/nonnnz/phutloei?label=release&color=3f7d6e)](https://github.com/nonnnz/phutloei/releases/latest)
[![CI](https://github.com/nonnnz/phutloei/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nonnnz/phutloei/actions/workflows/ci.yml)
![Platform: Windows and macOS](docs/images/badges/platform.svg)
![Speech: Thai and English](docs/images/badges/language.svg)
![Voice stays on your device](docs/images/badges/privacy.svg)
[![Licence: Apache-2.0](docs/images/badges/licence.svg)](LICENSE)

<a href="https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-windows-x64-setup.exe"><img src="docs/images/badges/download-windows.svg" width="232" alt="Download for Windows"></a>
<a href="https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-macos-arm64.dmg"><img src="docs/images/badges/download-mac-arm64.svg" width="232" alt="Download for Mac with Apple Silicon"></a>
<a href="https://github.com/nonnnz/phutloei/releases/latest/download/Phutloei-macos-x64.dmg"><img src="docs/images/badges/download-mac-x64.svg" width="232" alt="Download for Mac with Intel"></a>

[Install](#install) · [Use it](#use-it) · [Features](#what-it-does) · [Privacy](#private-by-design) · [Models](#speech-models) · [How it works](#how-it-works) · [FAQ](#faq) · [ภาษาไทย](#ภาษาไทย)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.webp">
  <img src="docs/images/demo-light.webp" width="760" alt="Animation: press the shortcut, speak Thai mixed with English, and each phrase is typed into a note when you pause. A wheel then offers copy, translate and edit.">
</picture>

<sub>Illustration of the flow. The bar and wheel look like this in the app.</sub>

</div>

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

| Feature | What you get |
| --- | --- |
| **Types where you are** | Straight into the field you clicked, with no window to copy from. |
| **Follows your pauses** | Text appears phrase by phrase. It is never typed twice or rewritten. |
| **Stays careful** | It never presses Enter, skips password fields, and waits if you switch to another app. |
| **Translates** | Thai to English offline, or open the text in Google Translate. |
| **Learns your words** | Add names and terms that the model spells wrong. |
| **Speaks Thai too** | Settings are in English and Thai, light and dark. |

### After you stop

A wheel opens near the pointer and closes by itself after 3 seconds.

| Wheel position | Action |
| --- | --- |
| Top | Copy the transcript |
| Right | Translate to English |
| Bottom | Open in Google Translate |
| Left | Edit the transcript |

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

## How it works

A Tauri app owns everything you see. A Python worker owns the speech models. They talk over private pipes,
with no network port.

```mermaid
flowchart LR
  mic([Microphone]) --> vad[Detect speech<br>and pauses]
  vad --> asr[Streaming<br>speech model]
  asr --> clean[Clean up text]
  clean --> check{Same field,<br>not a password?}
  check -- yes --> type([Typed into your app])
```

If you move to another window, the phrase waits until you return. More in the
[architecture overview](docs/architecture/overview.md).

## Build from source

You need Node 22, [pnpm](https://pnpm.io), [uv](https://docs.astral.sh/uv/) and stable Rust, plus the
[platform tools](docs/development/setup.md).

```bash
pnpm install
uv sync --project engines/ai-worker
pnpm dev
```

## FAQ

<details>
<summary><b>Why does Windows or macOS warn me about the download?</b></summary>
<br>

The installers are not signed yet. Check the file's hash, then follow the
[installation guide](docs/user-guide/installation.md).
</details>

<details>
<summary><b>Nothing is typed on my Mac.</b></summary>
<br>

Allow Phutloei under **System Settings, Privacy & Security, Accessibility**. After an update you may need to
remove it from the list and add it again.
</details>

<details>
<summary><b>Some characters are missing in one app.</b></summary>
<br>

Set **Settings, General, Typing method** to **Paste**.
</details>

<details>
<summary><b>How do I update?</b></summary>
<br>

Use **Settings, General, Updates, Check now**, or run the install command again. Version 0.1.0 cannot update
itself, so install over it.
</details>

<details>
<summary><b>Can I use it without internet?</b></summary>
<br>

Yes, once a model is downloaded. You can also copy a model folder from another computer and use
**Settings, Models, Import model folder**.
</details>

## ภาษาไทย

**พูดเลย** พิมพ์ด้วยเสียงบน Windows และ macOS ในแอปที่คุณใช้อยู่แล้ว ออกแบบมาสำหรับภาษาไทยปนอังกฤษ
และประมวลผลเสียงในเครื่องของคุณ

1. คลิกช่องข้อความใดก็ได้
2. กด <kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>Space</kbd> (บน Mac คือ <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>Space</kbd>)
3. พูด เมื่อเว้นจังหวะ ข้อความจะถูกพิมพ์ให้ทันที
4. กดคีย์ลัดอีกครั้งเพื่อหยุด

- เสียงของคุณไม่ถูกบันทึกหรือส่งออกไปที่ใด ไม่ต้องสมัครบัญชี
- โปรแกรมไม่กด Enter ให้ และไม่พิมพ์ลงในช่องรหัสผ่าน
- โปรแกรมติดตั้งยังไม่ได้ลงลายเซ็นดิจิทัล ระบบอาจเตือนตอนเปิดครั้งแรก ดู[คู่มือติดตั้ง](docs/user-guide/installation.md)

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
