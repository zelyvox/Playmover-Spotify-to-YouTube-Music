# Releasing

## Updates (how the app gets them)

- The app checks
  `https://github.com/zelyvox/Playmover-Spotify-to-YouTube-Music/releases/latest/download/latest.json`
  about 3 seconds after start, and again when the user picks
  Settings → Check for updates. A quiet check that fails says nothing.
- If a newer version exists the sidebar shows a card: "Update" or "Later".
  Nothing is downloaded before the user clicks Update (DECISIONS.md #8).
  While a match or transfer runs, Update is disabled.
- The installer is verified against the minisign public key in
  `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) before it runs.
  Windows installs in `passive` mode (progress bar, no questions).

**Caveat:** release assets of a private repo need a GitHub login, so the
in-app check only starts working once releases are public (public repo, or
a separate public releases repo). Until then it fails quietly.

## The signing key

- Private key: `%USERPROFILE%\.tauri\nakil-updater.key` (password
  protected), public key next to it (`.pub`), password in
  `nakil-updater.password.txt` in the same folder. Never commit any of them;
  keep the backup of the key and the password in different places.
- **Back it up** (password manager or an offline copy). If it is lost,
  installed copies can no longer verify updates and users must reinstall
  by hand.
- CI reads it from the repo secret `TAURI_SIGNING_PRIVATE_KEY` (the file
  contents) and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (the password).

## Cutting a release

1. Bump `version` in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`
   and `package.json` (same number; the lock files follow). New features
   raise the middle number (0.2.0), fixes only the last (0.2.1).
   Add the release at the top of `src/lib/changelog.ts`: what changed, in
   the user's words, Turkish and English in step. The What's new dialog
   shows it after the update. Ship version by version: each merged batch of
   work gets its own number and notes, not one large release.
2. Commit, tag `vX.Y.Z`, push the tag. `.github/workflows/release.yml`
   runs the tests, builds the NSIS installer, signs the updater artifacts
   and opens a **draft** release with `latest.json`.
3. Install the draft's `.exe` on a clean machine, smoke-test, then publish
   the draft. Only a published release is seen by the updater.

Local signed build (same as CI):

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\nakil-updater.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content "$env:USERPROFILE\.tauri\nakil-updater.password.txt" -Raw
npx tauri build
```

Output: `src-tauri/target/release/bundle/nsis/Playmover_<v>_x64-setup.exe` and
its `.sig`.
