# Tauri app with a Python worker process

Status: accepted, 2026-12-27

## Context

The app needs native windows and input, and the best Thai speech models are published for Python.

## Decision

Tauri v2 with Rust for the app. A Python worker, packaged with PyInstaller, runs the models and is supervised by the app.

## Consequences

A model crash cannot take the app down. The worker adds about 155 MB to the install. A Rust-only engine would be smaller, but would mean porting five model front ends.
