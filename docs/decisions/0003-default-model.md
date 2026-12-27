# VISAI Streaming CTC is the default model

Status: accepted, 2026-12-27

## Context

The product needs live text, Thai and English, and CPU-only operation.

## Decision

VISAI OpenSpeech Streaming INT8 with CTC is the default, as the product specification asks. The decoder variant is the quality choice and Paxa the light one.

## Consequences

In our measurements Paxa was as accurate, used 57% of the memory and is a fifth of the download. See BENCHMARKS.md. This is worth revisiting once there are results from real users and slower computers.
