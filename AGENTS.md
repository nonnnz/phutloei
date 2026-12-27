# Working on Phutloei

Read `memories/PROJECT_CONTEXT.md` first, then `memories/TODO.md` and `memories/KNOWN_ISSUES.md`.

- Commands are in `docs/development/setup.md`. Run the checks for the part you changed.
- The core loop matters most: click, shortcut, speak, pause, text appears. Do not add features that get in its way.
- Invariants: partial text is never typed. A phrase is typed at most once and in order. Never type into another
  app or a password field. Never send Enter. No windows, timers or microphone while idle.
- Protocol changes start in `packages/contracts/messages.json`.
- Never commit weights, recordings, transcripts or keys. Never log transcripts.
- Report only tests you ran, and only numbers you measured.
- Work on a branch, open a pull request, and do not force-push `main`.
- Update `memories/PROGRESS.md`, `TODO.md` and `SESSION_LOG.md` when you finish.
