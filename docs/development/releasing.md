# Releasing

1. Update `CHANGELOG.md` and the version in `tauri.conf.json`, `Cargo.toml` and both `package.json` files.
2. Merge to `main`, then push a tag such as `v0.1.0`.
3. The release workflow builds the three installers and creates a **draft** release with checksums, an SBOM
   and build provenance.
4. Install each file on a real computer and dictate with it. Then publish the draft.

## Signing

The workflow signs when these exist in the GitHub environment named `release`. Without them it still builds
and prints a warning. Restrict that environment to version tags. Pull requests cannot read it.

| Purpose | Names | Where it comes from |
| --- | --- | --- |
| Updates | secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; variable `PHUTLOEI_UPDATER_PUBKEY` | `pnpm --filter desktop tauri signer generate` |
| macOS signing | secrets `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | Apple Developer Program, Developer ID Application certificate |
| macOS notarization | secrets `APPLE_ID`, `APPLE_PASSWORD` (app-specific), `APPLE_TEAM_ID` | the same account |

Keep an offline copy of the update key. If it is lost, installed copies cannot be updated.

Windows signing is not wired up. It needs a code-signing certificate or Azure Trusted Signing, and a
`signCommand` in `tauri.conf.json`.

Install the first signed macOS build on a clean Mac before publishing it. The hardened runtime is stricter
about the worker's libraries than the ad-hoc signature that CI uses.
