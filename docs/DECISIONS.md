# Product decisions

Settled with the operator on 2026-12-20 (grill-me session). Change only with
the operator's say-so; add a dated line when something changes.

1. **Audience:** a public product (Zelyvox), not a personal script. Repo
   stays private until the operator decides to publish.
2. **YouTube Music login:** main path is an in-app login window
   (music.youtube.com in a separate app webview; the session cookies are
   taken from that webview). Fallback, under "Advanced": paste request
   headers. Never read cookies from the user's installed browsers
   (infostealer-like behaviour, AV flags). The official YouTube Data API is
   not used (≈200 inserts/day for the whole app).
3. **Spotify sources:** all three: data export (main, no Premium), public
   playlist link (≤100 tracks, embed), Web API with the user's own Dev Mode
   client ID (needs Premium).
4. **Our own features in v1:**
   - Listening report from the data export's streaming history, with
     "transfer my top 100".
   - Smart sync: remembers matches and transfers; re-runs add only new
     tracks and never search the same track twice. When a list is not in
     that memory but the account has a playlist with its name, the app asks
     first: add to it, create a new one or skip (2026-12-22).
   - Missing report: not-found/skipped tracks with YT Music search links,
     savable as HTML/CSV.
   - Later: duplicate cleaner.
5. **Platforms:** Windows first. Code stays cross-platform; macOS/Linux
   later as "experimental" builds via GitHub Actions.
6. **Languages:** Turkish + English from day one; default from the system
   language, switchable in settings.
7. **Matching:** review by default (uncertain ones shown for a choice);
   options "add best guess for uncertain" and "never ask".
8. **Distribution:** GitHub Releases + Tauri updater (signed with our own
   minisign key). The app asks before updating; never installs silently.
   Windows code signing (SignPath Foundation) once the repo is public.
9. **Name:** decided before the first release; "Nakil" is the working name.
10. **License:** AGPL-3.0-or-later.
11. **Privacy:** no telemetry at all. The app talks only to Spotify,
    YouTube Music and the update endpoint.
