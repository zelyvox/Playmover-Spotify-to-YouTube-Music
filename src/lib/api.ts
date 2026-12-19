// Typed wrappers for every Tauri command and event. Outside Tauri (plain
// browser during UI work) everything is served by the in-memory mock.
//
// Tauri 2 maps camelCase argument keys to the Rust snake_case parameters,
// so `clientId` reaches `client_id`, `jobId` reaches `job_id`, etc.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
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
  Playlist,
  SpotifyApiStatus,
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

export const spotifyLoadExport = (path: string) =>
  isTauri ? call<ExportData>("spotify_load_export", { path }) : wrapMock(mock.spotifyLoadExport(path));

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

export const runTransfer = (jobId: string, plan: TransferPlan) =>
  isTauri
    ? call<TransferReport>("run_transfer", { jobId, plan })
    : wrapMock(mock.runTransfer(jobId, plan));

export const cancelJob = (jobId: string) =>
  isTauri ? call<void>("cancel_job", { jobId }) : wrapMock(mock.cancelJob(jobId));

export const saveReportCsv = (path: string, report: TransferReport) =>
  isTauri
    ? call<void>("save_report_csv", { path, report })
    : wrapMock(mock.saveReportCsv(path, report));

/** Remember a manual pick (song) or skip (null) for the next runs. */
export const chooseMatch = (key: string, song: YtmSong | null) =>
  isTauri ? call<void>("choose_match", { key, song }) : wrapMock(mock.chooseMatch(key, song));

export const syncStatus = (playlists: Playlist[]) =>
  isTauri
    ? call<Record<string, SyncInfo>>("sync_status", { playlists })
    : wrapMock(mock.syncStatus(playlists));

export const saveMissingReport = (path: string, rows: MissingRow[]) =>
  isTauri
    ? call<void>("save_missing_report", { path, rows })
    : wrapMock(mock.saveMissingReport(path, rows));

// --- events ----------------------------------------------------------------

export type Unlisten = () => void;

async function on<T>(event: string, cb: (p: T) => void): Promise<Unlisten> {
  if (isTauri) return listen<T>(event, (e) => cb(e.payload));
  return mock.mockListen<T>(event, cb);
}

export const onMatchProgress = (cb: (p: MatchProgress) => void) => on("match-progress", cb);
export const onTransferProgress = (cb: (p: TransferProgress) => void) => on("transfer-progress", cb);

// --- native helpers --------------------------------------------------------

/** Pick the Spotify export: a zip file or, with `directory`, its extracted folder. */
export async function pickExport(directory: boolean, title: string, filterName: string): Promise<string | null> {
  if (!isTauri) {
    await new Promise((r) => setTimeout(r, 200));
    return directory ? "C:\\Users\\ornek\\Downloads\\Spotify Account Data" : "C:\\Users\\ornek\\Downloads\\my_spotify_data.zip";
  }
  const res = await openDialog({
    multiple: false,
    directory,
    title,
    filters: directory ? undefined : [{ name: filterName, extensions: ["zip"] }],
  });
  return typeof res === "string" ? res : null;
}

export async function pickSavePath(
  defaultName: string,
  title: string,
  filters: { name: string; extensions: string[] }[],
): Promise<string | null> {
  if (!isTauri) return `C:\\Users\\ornek\\Documents\\${defaultName}`;
  return saveDialog({ title, defaultPath: defaultName, filters });
}

export async function openExternal(url: string) {
  if (isTauri) return openerOpenUrl(url);
  window.open(url, "_blank", "noopener");
}

export function newJobId() {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `job-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}
