# Architecture

Two processes: a Tauri app that owns everything the user sees, and a Python worker that owns the models.

```mermaid
flowchart LR
  mic[Microphone] --> rec[Recorder<br>mono, 16 kHz]
  rec -- audio --> pipe([stdin])
  pipe --> vad[Silero VAD] --> end1[Endpointer] --> asr[Streaming ASR] --> text[Text pipeline]
  text -- segment --> ctl[Controller]
  ctl --> native[Native typing] --> app[Focused app]
  ctl --> ui[Bar, wheel, panel]
  subgraph Rust
    rec
    ctl
    native
  end
  subgraph Python worker
    vad
    end1
    asr
    text
  end
```

## The app, `apps/desktop`

- `controller.rs` is a single thread that owns the dictation session. Shortcuts, worker events and timers
  arrive as messages on one queue, so there are no locks around session state and nothing runs when idle.
- `session.rs` is the phrase state machine, with no I/O. Its tests cover duplicates, gaps, stale sessions and
  focus loss.
- `native/` types text, reads the focused control and detects password fields, per platform.
- `audio.rs` opens the microphone when dictation starts and closes it when it stops.
- `windows.rs` places the bar, wheel and panel. The bar and wheel never take focus.
- The frontend has four small pages. Capability files limit what each window may call.

## The worker, `engines/ai-worker`

- `endpoint.py` splits the stream into phrases. Every audio frame belongs to at most one phrase.
- `providers.py` adapts each model to one interface: `open_phrase`, `feed`, `finish`.
- `text.py` cleans up the text. Each step can be turned off.
- `models.py` downloads pinned files, resumes, and checks SHA-256.
- `translate.py` runs OPUS-MT, or calls a server that the user configured.

## The protocol

The app starts the worker and talks to it over stdin and stdout. There is no network port. Messages are JSON
lines. An `audio` line is followed by that many bytes of 16-bit samples. Audio and commands share one ordered
pipe, so `stop` can never overtake the last words. All messages are listed in
[messages.json](../../packages/contracts/messages.json), and both sides test against that file.

## How a phrase reaches the app

1. The endpointer sees 700 ms of silence and closes the phrase.
2. The provider returns the final text. The pipeline cleans it. The worker sends `segment` with a number.
3. The session accepts it only if the number is the next one, then marks it as sending.
4. The native layer checks that the same control still has focus and is not a password field, then types.
5. If focus moved before typing began, the phrase waits. If typing failed part-way, it is never retried,
   because repeated text in someone's document is worse than text they can paste.

## Failure

If the worker dies, the app keeps the finished phrases, restarts it and tells the user. After four exits in a
minute it stops trying. If the app dies, the worker's input closes and it exits.
