# Security

Report vulnerabilities privately with **Report a vulnerability** on the repository's Security tab. If that
button is missing, open an issue that asks for a private contact and leaves out the details.

Only the latest release receives fixes.

## What Phutloei protects

- **Microphone.** Open only while dictating or while testing it in Settings. Audio is never written to disk.
- **Transcripts.** Held in memory. History is off by default. When on, it is an unencrypted SQLite file.
  Logs do not contain transcripts.
- **Keyboard.** Only registered shortcuts are observed. There is no keyboard hook.
- **Mouse.** Only if you assign a mouse button, a system hook watches the wheel and side buttons. It ignores
  movement and the left and right buttons, and records nothing.
- **Typing.** The target control is checked before each phrase. Password fields are refused when the system
  or the app reports them as such. An app that hides this from accessibility APIs cannot be detected.
- **Worker.** Reachable only through pipes held by the app. There is no port.
- **Models.** Fixed revisions with SHA-256 checks. Weights are ONNX or CTranslate2 data, never pickles, and no
  code from model repositories is run.
- **API key.** Stored in the system keychain.
- **Updates.** Installed only if signed with the key built into the app.

## Limits

Another program running as the same user can read the clipboard, the history file and the app's memory.
Paste mode puts text on the clipboard for a moment, where clipboard managers may record it.
