# Nakil

Copy your Spotify library — liked songs and playlists — to YouTube Music.
Windows desktop app, Rust core, no telemetry. *(Working name.)*

## What it does

- **Three Spotify sources:** your Spotify data export (no Premium needed),
  public playlist links, or the Spotify Web API with your own developer app
  (Premium required by Spotify since 2026-02).
- **Sign in to YouTube Music inside the app** — no copying request headers
  from developer tools (that remains available under *Advanced*).
- **Careful matching:** every track is searched and scored by title, artist,
  duration and version (remix, live, …). Uncertain matches are shown for
  review; you can pick an alternative, search yourself or skip.
- **Listening report** from your data export's streaming history, with
  "transfer my top 100".
- **Smart sync:** remembers matches and transfers; run it again later and
  only new tracks are added.
- **Missing report:** tracks that could not be found, with search links,
  saved as HTML or CSV.

## Privacy

Credentials are kept only in Windows Credential Manager. The app talks to
Spotify, YouTube Music and the update endpoint — nothing else, and it sends
no telemetry.

## Development

Requirements: Rust (stable, MSVC), Visual Studio Build Tools (C++), Node 20+.

```
npm install
npm run tauri dev      # run the app
cd src-tauri && cargo test --lib
npm run check          # Svelte/TypeScript checks
npm run tauri build    # Windows installer (NSIS)
```

Design and decisions: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md),
[`docs/DECISIONS.md`](docs/DECISIONS.md).

## License

AGPL-3.0-or-later. Not affiliated with Spotify or YouTube.
