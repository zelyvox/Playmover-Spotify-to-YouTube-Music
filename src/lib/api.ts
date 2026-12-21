// Typed wrappers for every Tauri command and event. Outside Tauri (plain
// browser during UI work) everything is served by the in-memory mock.
//
// Tauri 2 maps camelCase argument keys to the Rust snake_case parameters,
// so `clientId` reaches `client_id`, `jobId` reaches `job_id`, etc.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl as openerOpenUrl } from "@tauri-apps/plugin-opener";
import * as mock from "./mock";
import { t } from "./i18n/index.svelte";
import type {
  AppError,
  ExportData,
  Library,
  PublicPlaylist,
  MissingRow,
  SyncInfo,
  MatchProgress,
  MatchResult,
  OwnPlaylist,
  Playlist,
  SpotifyApiStatus,
  SpotifyWebAccount,
  Track,
  TransferPlan,
  TransferProgress,
  TransferReport,
  YtmAccount,
  YtmSong,
} from "./types";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Normalise whatever a command rejected with into `{kind, message}`. */
export function toAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "message" in e) {
    const o = e as { kind?: unknown; message?: unknown };
    return { kind: typeof o.kind === "string" ? o.kind : "unknown", message: String(o.message) };
  }
  if (typeof e === "string") return { kind: "unknown", message: e };
  return { kind: "unknown", message: t("error.unexpected") };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw toAppError(e);
  }
}

async function wrapMock<T>(p: Promise<T>): Promise<T> {
  try {
    return await p;
  } catch (e) {
    throw toAppError(e);
  }
}

// --- Spotify ---------------------------------------------------------------

/** Opens the file/folder dialog in the app core and reads the export; null if cancelled. */
export const spotifyLoadExport = (directory: boolean, title: string, filterName: string) =>
  isTauri
    ? call<ExportData | null>("spotify_load_export", { directory, title, filterName })
    : wrapMock(mock.spotifyLoadExport(directory));

export const spotifyLoadPublic = (url: string) =>
  isTauri ? call<PublicPlaylist>("spotify_load_public", { url }) : wrapMock(mock.spotifyLoadPublic(url));

export const spotifyApiStatus = () =>
  isTauri ? call<SpotifyApiStatus>("spotify_api_status") : wrapMock(mock.spotifyApiStatus());

export const spotifyApiLogin = (clientId: string) =>
  isTauri
    ? call<SpotifyApiStatus>("spotify_api_login", { clientId })
    : wrapMock(mock.spotifyApiLogin(clientId));

export const spotifyApiLoad = () =>
  isTauri ? call<Library>("spotify_api_load") : wrapMock(mock.spotifyApiLoad());

export const spotifyApiLogout = () =>
  isTauri ? call<void>("spotify_api_logout") : wrapMock(mock.spotifyApiLogout());

// Sign-in with the Spotify web player in a separate app window (prototype).
/** Resolves once the window holds a signed-in session; the token stays in the app core. */
export const spotifyWebLogin = () =>
  isTauri ? call<SpotifyWebAccount>("spotify_web_login") : wrapMock(mock.spotifyWebLogin());

export const spotifyWebCancel = () =>
  isTauri ? call<void>("spotify_web_cancel") : wrapMock(mock.spotifyWebCancel());

export const spotifyWebLoad = () =>
  isTauri ? call<Library>("spotify_web_load") : wrapMock(mock.spotifyWebLoad());

export const spotifyWebLogout = () =>
  isTauri ? call<void>("spotify_web_logout") : wrapMock(mock.spotifyWebLogout());

// --- YouTube Music ---------------------------------------------------------

export const ytmConnect = (rawHeaders: string) =>
  isTauri ? call<YtmAccount>("ytm_connect", { rawHeaders }) : wrapMock(mock.ytmConnect(rawHeaders));

/** Opens a separate app window on music.youtube.com; resolves once the session is captured. */
export const ytmLoginWindow = () =>
  isTauri ? call<YtmAccount>("ytm_login_window") : wrapMock(mock.ytmLoginWindow());

export const ytmLoginCancel = () =>
  isTauri ? call<void>("ytm_login_cancel") : wrapMock(mock.ytmLoginCancel());

export const ytmStatus = () =>
  isTauri ? call<YtmAccount | null>("ytm_status") : wrapMock(mock.ytmStatus());

export const ytmDisconnect = () =>
  isTauri ? call<void>("ytm_disconnect") : wrapMock(mock.ytmDisconnect());

// --- jobs ------------------------------------------------------------------

export const matchTracks = (jobId: string, tracks: Track[]) =>
  isTauri
    ? call<MatchResult[]>("match_tracks", { jobId, tracks })
    : wrapMock(mock.matchTracks(jobId, tracks));

export const searchAlternatives = (query: string) =>
  isTauri
    ? call<YtmSong[]>("search_alternatives", { query })
    : wrapMock(mock.searchAlternatives(query));

/** The user's own YouTube Music playlists (to spot same-named ones). */
export const ytmOwnPlaylists = () =>
  isTauri ? call<OwnPlaylist[]>("ytm_own_playlists") : wrapMock(mock.ytmOwnPlaylists());

export const runTransfer = (jobId: string, plan: TransferPlan) =>
  isTauri
    ? call<TransferReport>("run_transfer", { jobId, plan })
    : wrapMock(mock.runTransfer(jobId, plan));

export const cancelJob = (jobId: string) =>
  isTauri ? call<void>("cancel_job", { jobId }) : wrapMock(mock.cancelJob(jobId));

/** Asks where to save (dialog in the app core); returns the saved path, or null if cancelled. */
export const saveReportCsv = (report: TransferReport, title: string, defaultName: string) =>
  isTauri
    ? call<string | null>("save_report_csv", { report, title, defaultName })
    : wrapMock(mock.saveReportCsv(defaultName, report));

/** Remember a manual pick (song) or skip (null) for the next runs. */
export const chooseMatch = (key: string, song: YtmSong | null) =>
  isTauri ? call<void>("choose_match", { key, song }) : wrapMock(mock.chooseMatch(key, song));

/** Take a manual pick back: remember the match as it was before it. */
export const restoreMatch = (result: MatchResult) =>
  isTauri ? call<void>("restore_match", { result }) : wrapMock(mock.restoreMatch(result));

export const syncStatus = (playlists: Playlist[]) =>
  isTauri
    ? call<Record<string, SyncInfo>>("sync_status", { playlists })
    : wrapMock(mock.syncStatus(playlists));

/** Same as saveReportCsv: dialog in the app core, HTML or CSV. */
export const saveMissingReport = (rows: MissingRow[], title: string, defaultName: string) =>
  isTauri
    ? call<string | null>("save_missing_report", { rows, title, defaultName })
    : wrapMock(mock.saveMissingReport(defaultName, rows));

// --- events ----------------------------------------------------------------

export type Unlisten = () => void;

async function on<T>(event: string, cb: (p: T) => void): Promise<Unlisten> {
  if (isTauri) return listen<T>(event, (e) => cb(e.payload));
  return mock.mockListen<T>(event, cb);
}

export const onMatchProgress = (cb: (p: MatchProgress) => void) => on("match-progress", cb);
export const onTransferProgress = (cb: (p: TransferProgress) => void) => on("transfer-progress", cb);
/** Spotify web sign-in: "learning" once signed in, while the library queries are learnt. */
export const onSpotifyWebStage = (cb: (stage: string) => void) => on("spotify-web-stage", cb);

// --- native helpers --------------------------------------------------------

/** Pick the Spotify export: a zip file or, with `directory`, its extracted folder. */
export async function openExternal(url: string) {
  if (isTauri) return openerOpenUrl(url);
  window.open(url, "_blank", "noopener");
}

export function newJobId() {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `job-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}
