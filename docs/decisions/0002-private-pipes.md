# Private pipes instead of a local server

Status: accepted, 2026-12-27

## Context

The worker receives microphone audio and transcripts.

## Decision

JSON lines and raw audio on one stdin pipe, events on stdout.

## Consequences

There is no port to protect and no token to manage. One ordered pipe also guarantees that stop follows the last audio. Only the parent process can use the worker.
