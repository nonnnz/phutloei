# Type only finished phrases

Status: accepted, 2026-12-27

## Context

Streaming models revise their output, and correcting text inside another app needs backspaces that can destroy the user's work.

## Decision

Live text is shown only in the bar. A phrase is typed once, after a pause, and never changed. A phrase that failed part-way is not retried.

## Consequences

Text arrives a phrase at a time. Nothing is ever deleted from the user's document.
