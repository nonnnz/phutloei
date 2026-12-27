# Updates need a signing key

Status: accepted, 2026-12-27

## Context

An updater that installs unsigned files is a way to attack every user.

## Decision

The updater is compiled in, but works only in builds that contain a public key. Checking at start is off by default.

## Consequences

The key was created for 0.1.1. A build without it, such as 0.1.0 or a local build, says that it cannot update itself.
