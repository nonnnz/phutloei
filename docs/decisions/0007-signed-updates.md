# Updates need a signing key

Status: accepted, 2026-12-27

## Context

An updater that installs unsigned files is a way to attack every user.

## Decision

The updater is compiled in, but works only in builds that contain a public key. Checking at start is off by default.

## Consequences

Until the maintainer creates a key, the app says that it cannot update itself.
