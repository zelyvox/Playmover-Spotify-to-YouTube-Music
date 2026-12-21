# Playmover: Spotify to YouTube Music

Copy your Spotify library — liked songs and playlists — to YouTube Music.
Windows desktop app, Rust core, no telemetry.

![Transfer in progress](docs/screenshots/5-aktarim.png)

## Download

Get the Windows installer (`Playmover_<version>_x64-setup.exe`) from
[Releases](https://github.com/zelyvox/Playmover-Spotify-to-YouTube-Music/releases/latest).
The app tells you when a new version is out and installs it if you say so.

> **"Windows protected your PC"?** The installer is not code signed yet, so
> SmartScreen does not know it. Choose *More info → Run anyway*. Download it
> only from the Releases page above.
>
> **"Windows bilgisayarınızı korudu" uyarısı:** Kurulum dosyası henüz kod
> imzalı olmadığı için SmartScreen onu tanımıyor. *Ek bilgi → Yine de
> çalıştır* de. Dosyayı yalnız yukarıdaki Releases sayfasından indir.

## What it does

- **Four Spotify sources:** sign in to Spotify inside the app (unofficial,
  see below), your Spotify data export (no Premium needed), public playlist
  links, or the Spotify Web API with your own developer app (Premium
  required by Spotify since 2026-02).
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

## Screenshots

The interface is in Turkish or English (Settings). Shown with sample data.

| | |
| --- | --- |
| ![Choose a Spotify source](docs/screenshots/1-kaynak.png) | ![Connect YouTube Music](docs/screenshots/2-hedef.png) |
| Choose a Spotify source | Connect YouTube Music |
| ![Pick what to copy](docs/screenshots/3-secim.png) | ![Review uncertain matches](docs/screenshots/4-eslestirme.png) |
| Pick what to copy | Review uncertain matches |
| ![Transfer](docs/screenshots/5-aktarim.png) | ![Listening report](docs/screenshots/6-dinleme-karnesi.png) |
| Transfer | Listening report |

## Privacy

Saved sign-ins are kept in Windows Credential Manager. If you sign in to
YouTube Music inside the app, that window's browser data (Google's cookies)
also stays in the app's data folder on your computer, so the session can be
renewed; disconnecting YouTube Music in the app deletes both. The app talks to
Spotify, YouTube Music and the update endpoint — nothing else, and it sends
no telemetry.

**Spotify sign-in is unofficial.** It reads your library the way the
Spotify web player does, through endpoints Spotify does not document or
support, and it may stop working at any time; the data export always
works. Playmover's own requests only read, one at a time with pauses. Your password is
typed on Spotify's own page and never reaches Playmover; the player's token
stays in memory, and the sign-in window's browser data (Spotify's cookies)
is deleted when you sign out and whenever Playmover starts or closes. Playmover is
not affiliated with or endorsed by Spotify, YouTube or Google; their names are used only to say what Playmover works with, and no logos of theirs are used.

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
