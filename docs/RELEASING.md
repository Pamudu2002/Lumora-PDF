# Releasing Lumora PDF

## Making a release

1. Set the new version in `Cargo.toml` (`[workspace.package]`), `package.json`,
   `apps/desktop/package.json` and `apps/desktop/src-tauri/tauri.conf.json`, and run a build so
   `Cargo.lock` follows. `node scripts/check-version.mjs v1.0.0` tells you if you missed one.
2. Merge to `master` with CI passing, then tag that commit: `git tag v1.0.0` and
   `git push origin v1.0.0`.
3. `.github/workflows/release.yml` runs every check, builds the installer and makes a **draft**
   release with the installer and its checksums.
4. Install it on a clean Windows 11 machine, go through the lists in `docs/qa/`, then publish the
   draft.

## Signing (needed before 1.0)

Windows warns about an "unknown publisher" when an installer isn't signed. The workflow signs the
app and the installer with [Azure Trusted Signing](https://learn.microsoft.com/azure/trusted-signing/)
once these are set in the repository settings (**Secrets and variables → Actions**):

| Kind | Name | What it is |
|---|---|---|
| Secret | `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | An app registration with the role "Trusted Signing Certificate Profile Signer" |
| Variable | `SIGNING_ENDPOINT` | The endpoint of your region, for example `https://weu.codesigning.azure.net` |
| Variable | `SIGNING_ACCOUNT` | The name of the signing account |
| Variable | `SIGNING_PROFILE` | The name of the certificate profile |

Without them the installer is still built, and the draft's title says that it isn't signed.

## Not there yet

- **Automatic updates** need `tauri-plugin-updater` and a key pair for the update manifest.
- **Opt-in crash reports** need a Sentry project and its address (DSN).

Both change what the app sends over the internet: update `docs/PRIVACY.md` and the texts under
`privacy` in `apps/desktop/src/i18n/en.ts` with them.
