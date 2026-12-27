# Product requirements

Must hold:

- Commit after about 700 ms of silence. Only finished phrases are typed.
- No duplicated, lost or reordered phrases. Stopping flushes the last phrase.
- Never type into a different app or a password field. Never send Enter. Leave the clipboard as it was.
- No window while idle. The bar never takes focus. The wheel closes by itself after about 3 seconds.
- CPU only is enough. No Python or developer tools for users. Models are not in the installer.
- No telemetry, no saved audio, history off, remote services opt-in.
- Google Translate only through the public website, after consent.

Modes: toggle, hold-to-talk, manual commit, review first, copy only, silent.

Latency goals are goals. Measured values are in BENCHMARKS.md.
