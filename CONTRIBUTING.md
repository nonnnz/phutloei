# Contributing

Thank you for helping. Reports from Windows, Intel Macs and slower computers are the most useful right now.

1. [Set up the project](docs/development/setup.md) and work on a branch.
2. Add a test when you change behaviour. Phrase handling and insertion need one.
3. Run the checks from the development guide, then open a pull request.

Please keep these rules:

- Do not commit model weights, recordings, transcripts or keys.
- Do not log what the user said, even at debug level.
- Do not add a network request without an opt-in setting.
- A new model needs a licence that allows redistribution of the build we link to, and measured results.
- Mark numbers as measured or estimated, and name the computer.
- Record design choices in `docs/decisions` when they are hard to reverse.

Contributions are licensed under Apache-2.0. Everyone follows the [code of conduct](CODE_OF_CONDUCT.md).
