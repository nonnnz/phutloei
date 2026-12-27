# Releasing

One version number is shared by the app, the worker and the installers. It follows
[semantic versioning](https://semver.org): a fix raises the last number, a feature the middle one.

1. Describe the changes under **Unreleased** in `CHANGELOG.md`.
2. Set the version. This updates every file and dates the changelog section.

   ```bash
   pnpm version:set 0.2.0
   ```

3. Merge that through a pull request, then tag `main`:

   ```bash
   git tag v0.2.0 && git push origin v0.2.0
   ```

The release workflow checks that the tag matches, builds and smoke tests the three installers, and publishes them
with notes from the changelog, checksums, an SBOM and build provenance. If any build fails, nothing is published.
A version such as `0.2.0-beta.1` becomes a pre-release, and the download links stay on the last full release.

## Signing

The workflow signs when these exist in the GitHub environment named `release`. Without them it still builds
and prints a warning. Restrict that environment to version tags. Pull requests cannot read it.

| Purpose | Names | Where it comes from |
| --- | --- | --- |
| Updates | secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; the public half is in `tauri.updater.json` | `pnpm --filter desktop tauri signer generate` |
| macOS signing | secrets `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | Apple Developer Program, Developer ID Application certificate |
| macOS notarization | secrets `APPLE_ID`, `APPLE_PASSWORD` (app-specific), `APPLE_TEAM_ID` | the same account |

The update key exists since 0.1.1. The maintainer keeps the private half outside the repository. If it is lost,
installed copies can no longer update themselves. If it leaks, someone else can publish updates they accept.

Windows signing is not wired up. It needs a code-signing certificate or Azure Trusted Signing, and a
`signCommand` in `tauri.conf.json`.

Install the first signed macOS build on a clean Mac before publishing it. The hardened runtime is stricter
about the worker's libraries than the ad-hoc signature that CI uses.
