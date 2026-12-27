# Simulated typing first, paste as an option

Status: accepted, 2026-12-27

## Context

Text can be inserted through accessibility APIs, simulated keys or the clipboard.

## Decision

Unicode key events are the default. Paste is a setting.

## Consequences

Typing leaves the clipboard alone and works in most apps. Some apps drop characters or refuse it, and those can use paste. Accessibility value setting was rejected because many apps ignore it or lose undo.
