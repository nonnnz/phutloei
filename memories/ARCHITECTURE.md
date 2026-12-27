# Architecture

The full description is [docs/architecture/overview.md](../docs/architecture/overview.md). What to remember:

- App and worker are separate processes joined by one ordered pipe. No port.
- One controller thread owns session state. Everything else sends it messages.
- `session.rs` and `endpoint.py` hold the ordering rules and are pure, so test changes there first.
- macOS uses non-activating panels. Windows uses `SW_SHOWNOACTIVATE`. Neither may take focus.
- Debug builds run the worker from the virtual environment. Release builds use the packaged copy.
- `phutloei --toggle` and similar flags control the running copy.
