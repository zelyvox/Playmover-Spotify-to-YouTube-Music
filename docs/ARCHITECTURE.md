# Nakil: architecture

Nakil copies a Spotify library (liked songs and playlists) to YouTube Music.
Desktop app: Tauri 2, Rust core, Svelte 5 (SvelteKit static) UI. Written from
scratch; no code is taken from other projects.

## Flow

1. **Source** (Spotify), three ways in:
   - *Data export*: the zip (or its extracted folder) from Spotify's
     "Download your data" → Account data. No login, no Premium.
   - *Public link*: a public playlist URL, read without login.
   - *API*: Spotify Web API with the user's own Dev Mode client ID
     (Authorization Code + PKCE, loopback redirect). Needs Premium on the
     client ID owner's account (Spotify rule since 2026-02).
2. **Target** (YouTube Music): the user signs in to Google in a separate
   in-app window (`ytmusic/login.rs`); Nakil takes that window's session
   cookies into the keyring and signs InnerTube calls with them. Fallback
   under "Advanced": paste request headers from a logged-in tab.
3. **Select**: the user picks playlists and/or liked songs.
4. **Match**: every track is searched on YT Music (songs filter), the best
   candidate is scored. Statuses: matched / uncertain / not_found. The user
   can review uncertain ones, pick an alternative or skip.
5. **Transfer**: create playlists (private by default) and add matched
   videos in batches; liked songs are rated LIKE. A report is shown and can
   be saved as CSV.
6. **Saved albums** (export and API): each album is searched on YT Music
   (albums filter), scored on title (edition notes ignored) and artist, and
   saved to the library (the like endpoint on its `OLAK5uy_` playlist).
   Albums not found go to the missing report.

## Rust modules (`src-tauri/src/`)

| Module | Owns |
|---|---|
| `model.rs` | Shared types (the contract below). No logic. |
| `error.rs` | `AppError` (thiserror), serialised to the UI as `{kind, message}`. |
| `spotify/export.rs` | Parse the data export (zip or folder) → `Library`. |
| `spotify/public.rs` | Public playlist URL → `Playlist` (no auth). |
| `spotify/api.rs` | PKCE login, token refresh, paging → `Library`. |
| `ytmusic/auth.rs` | Parse pasted headers, SAPISIDHASH, request headers. |
| `ytmusic/client.rs` | InnerTube calls: search, create playlist, add items, like, whoami. |
| `matcher.rs` | Normalise + score candidates. Pure functions, unit tested. |
| `transfer.rs` | Match and transfer jobs, progress events, cancellation, resume cache. |
| `secrets.rs` | Credentials in the OS keyring (Windows Credential Manager). |
| `lib.rs` | Tauri setup, state, `#[tauri::command]` wrappers only. |

## Security rules

- YT Music headers and Spotify tokens live only in the OS keyring, never in
  plain files, logs, events or error messages. Errors name the failing step,
  never a header or token value.
- Only HTTPS to `music.youtube.com`, `accounts.spotify.com`,
  `api.spotify.com`, `open.spotify.com`. No redirects followed for
  authenticated requests to another host.
- The webview loads images only from itself and Spotify's cover hosts
  (`i.scdn.co`, `mosaic.scdn.co`, `image-cdn-ak/fa.spotifycdn.com`; CSP
  `img-src`). The core passes a cover URL on only if it is https on one of
  those hosts (`spotify::cover_url`); covers load without a referrer and
  carry no token.
- The PKCE redirect listener binds `127.0.0.1` on a fixed port, accepts one
  request with a matching `state`, then closes.
- Playlists are created PRIVATE unless the user chooses otherwise.
- The user can disconnect each service; that deletes its keyring entries.
- The sign-in window may only open Google/YouTube sign-in hosts (exact
  list, regional hosts from Google's own `supported_domains`; youtube.com
  only on its sign-in paths), cannot download, and its profile is wiped
  when no saved session uses it. It matches no capability, so its pages
  cannot reach any command.
- File paths never come from the webview: open/save dialogs run in the
  Rust commands. The webview has no dialog permission and may open only a
  fixed list of URLs (`capabilities/default.json`).
- Untrusted input is bounded: export files 32 MB each, 1 GB and 300 files
  in total, read one at a time; HTTP bodies 16 MB; the PKCE listener gives
  up after 50 connections.
- Reports: CSV cells that a spreadsheet could run as a formula get a `'`
  prefix; the HTML report escapes every field.
- A sync history that cannot be read is never overwritten (read-only).

## Tauri command contract

All commands are async and return `Result<T, AppError>`.

| Command | Args | Returns |
|---|---|---|
| `spotify_load_export` | `path: String` | `Library` |
| `spotify_load_public` | `url: String` | `Playlist` |
| `spotify_api_status` | – | `SpotifyApiStatus` |
| `spotify_api_login` | `client_id: String` | `SpotifyApiStatus` |
| `spotify_api_load` | – | `Library` |
| `spotify_api_logout` | – | `()` |
| `ytm_connect` | `raw_headers: String` | `YtmAccount` |
| `ytm_status` | – | `Option<YtmAccount>` |
| `ytm_disconnect` | – | `()` |
| `match_tracks` | `job_id: String, tracks: Vec<Track>` | `Vec<MatchResult>` |
| `search_alternatives` | `query: String` | `Vec<YtmSong>` |
| `run_transfer` | `job_id: String, plan: TransferPlan` | `TransferReport` |
| `cancel_job` | `job_id: String` | `()` |
| `save_report_csv` | `path: String, report: TransferReport` | `()` |
| `ytm_login_window` | – | `YtmAccount` |
| `ytm_login_cancel` | – | `()` |
| `choose_match` | `key: String, song: Option<YtmSong>` | `()` |
| `sync_status` | `playlists: Vec<Playlist>` | `HashMap<String, SyncInfo>` |
| `save_missing_report` | `path: String, rows: Vec<MissingRow>` | `()` |

Events (emitted to the UI):

- `match-progress`: `MatchProgress { job_id, done, total, result }`
- `transfer-progress`: `TransferProgress { job_id, item, done, total, message }`

Field names cross the bridge in `camelCase` (`#[serde(rename_all = "camelCase")]`).

## Updates

Tauri updater plugin, signed with our own minisign key; the UI asks before
downloading. Details and the release steps: `docs/RELEASING.md`.
