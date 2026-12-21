# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(Tauri 2 desktop app; the interface is a SvelteKit static build in a WebView2 window. Windows first, macOS/Linux later as experimental builds.)

## Users

People moving from Spotify to YouTube Music who want to copy their library
once (liked songs, playlists, saved albums) and get on with it. Mostly
non-technical; Windows first. Some come back later to sync new tracks.

## Product Purpose

Copy a Spotify library to YouTube Music carefully: every track is searched
and scored, uncertain matches are shown for review, and what could not be
found is reported. Success: the user's lists exist in YouTube Music, correct,
and they know exactly what is missing.

## Positioning

- Works without Spotify Premium through the Spotify data export.
- YouTube Music sign-in happens inside the app; no copying request headers.
- Smart sync remembers matches; re-runs add only new tracks.
- Listening report from the data export's streaming history.
- No telemetry, open source (AGPL-3.0-or-later).

## Operating Context

A single sitting at a desktop: request the Spotify export, wait for the
e-mail, pick the zip, sign in, review, transfer. Five steps: Source, Target,
Selection, Matching, Transfer, plus the listening report.

## Capabilities and Constraints

- Sources: data export (main), public playlist link (≤100 tracks), Spotify
  Web API with the user's own client ID (Spotify Premium).
- Talks only to Spotify, YouTube Music and the update endpoint. CSP allows
  no external fonts or images; fonts must be system or bundled.
- Updates are offered, never installed silently.
- Name: **Playmover** (operator, 2026-12-21; working name was "Nakil"). On GitHub: "Playmover: Spotify to YouTube Music". Internal ids (`com.zelyvox.nakil`, storage keys, the crate) keep the old name so settings and sessions carry over.

## Brand Commitments

- Publisher: Zelyvox (anonymous brand).
- Logo mark with the green→blue→violet→pink gradient; the gradient stays a
  brand mark only.
- Voice: plain, calm, sentence case; Turkish and English kept in step.

## Evidence on Hand

Sample data in `src/lib/mock.ts` (preview mode). Screenshots in
`docs/screenshots/`. No testimonials, user counts or press; do not invent any.

## Product Principles

1. Trust first: say what leaves the computer and what does not.
2. Careful over fast: show uncertain matches instead of guessing silently.
3. Quiet tool: people come to move their music and leave.
4. Nothing hidden: missing tracks are reported, never dropped.

## Accessibility & Inclusion

WCAG AA contrast for text, visible keyboard focus, reduced-motion support,
Turkish strings (longer words) must not clip.
