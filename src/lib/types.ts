// Mirrors src-tauri/src/model.rs. Fields cross the bridge in camelCase.

export interface Track {
  title: string;
  artists: string[];
  album: string | null;
  durationMs: number | null;
  isrc: string | null;
  /** `spotify:track:...` when known. */
  uri: string | null;
}

export interface Playlist {
  id: string;
  name: string;
  owner: string | null;
  tracks: Track[];
  /** Cover image URL on a Spotify image host (Web API and public links; never the data export). */
  image?: string | null;
}

/** A saved ("liked") album. */
export interface Album {
  title: string;
  artists: string[];
  /** `spotify:album:...` when known. */
  uri: string | null;
}

export interface Library {
  liked: Track[];
  playlists: Playlist[];
  /** Saved albums (data export and API only). */
  albums: Album[];
  skipped: number;
}

export interface SpotifyApiStatus {
  loggedIn: boolean;
  clientId: string | null;
  displayName: string | null;
}

export interface SpotifyWebAccount {
  displayName: string | null;
}

export interface YtmAccount {
  name: string | null;
  handle: string | null;
}

export interface YtmSong {
  videoId: string;
  title: string;
  artists: string[];
  album: string | null;
  durationMs: number | null;
}

export type MatchStatus = "matched" | "uncertain" | "not_found";

export interface MatchResult {
  /** Stable key of the source track (smart sync / manual choices use it). */
  key: string;
  source: Track;
  best: YtmSong | null;
  /** 0.0 ..= 1.0 */
  confidence: number;
  status: MatchStatus;
  /** Other candidates, best first (at most 4). */
  alternatives: YtmSong[];
  /** Came from the smart-sync cache instead of a new search. */
  cached: boolean;
  /** The user picked (or skipped) this one by hand. */
  manual: boolean;
  /** The search itself failed (network, rate limit); it can be tried again. */
  searchFailed?: boolean;
}

export type PlanKind = "playlist" | "liked" | "albums";
export type Privacy = "PRIVATE" | "UNLISTED" | "PUBLIC";

export interface PlanItem {
  kind: PlanKind;
  name: string;
  description: string | null;
  privacy: Privacy;
  videoIds: string[];
  /** `MatchResult.key` for each entry of `videoIds` (same length). A video may
   * repeat with another key: it is sent once, but every key counts as moved. */
  trackKeys: string[];
  /** Source `Playlist.id`; omitted for liked songs and virtual lists. */
  sourceId?: string | null;
  /** Smart sync: append only tracks not transferred before, into the earlier YT playlist. */
  onlyNew: boolean;
  /** An existing playlist of the user to add to instead of creating one. */
  targetId?: string | null;
  /** `kind: "albums"` only: albums to save to the YT Music library. */
  albums?: Album[];
}

/** A playlist the signed-in user owns on YouTube Music. */
export interface OwnPlaylist {
  id: string;
  name: string;
  tracks: number | null;
}

export interface TransferPlan {
  items: PlanItem[];
}

export interface ItemReport {
  kind: PlanKind;
  name: string;
  playlistId: string | null;
  added: number;
  failed: number;
  error: string | null;
  /** `kind: "albums"` only: albums not found on YT Music. */
  missingAlbums?: Album[];
}

export interface TransferReport {
  items: ItemReport[];
  cancelled: boolean;
}

export interface MatchProgress {
  jobId: string;
  done: number;
  total: number;
  index: number;
  result: MatchResult;
}

export interface TransferProgress {
  jobId: string;
  /** Position in `TransferPlan.items` (names are not unique). */
  index: number;
  item: string;
  done: number;
  total: number;
  message: string;
}

export interface PublicPlaylist {
  playlist: Playlist;
  /** True when the page returned fewer tracks than the playlist has (cap: 100). */
  truncated: boolean;
  total: number | null;
}

export interface TopTrack {
  title: string;
  artist: string;
  album: string | null;
  uri: string | null;
  minutes: number;
  plays: number;
}

export interface TopArtist {
  name: string;
  minutes: number;
  plays: number;
}

export interface MonthMinutes {
  /** "YYYY-MM" */
  month: string;
  minutes: number;
}

/** Built from the data export's streaming history (music only). */
export interface ListeningReport {
  totalMinutes: number;
  totalPlays: number;
  firstDate: string | null;
  lastDate: string | null;
  /** Up to 100, by minutes. */
  topTracks: TopTrack[];
  /** Up to 50, by minutes. */
  topArtists: TopArtist[];
  /** 24 entries, minutes per hour of day. */
  byHour: number[];
  /** 7 entries, Monday first. */
  byWeekday: number[];
  byMonth: MonthMinutes[];
}

/** What a data export contained. */
export interface ExportData {
  library: Library;
  /** null when the export has no streaming history files. */
  report: ListeningReport | null;
}

/** Smart sync state for one source playlist. */
export interface SyncInfo {
  previouslyTransferred: boolean;
  ytPlaylistId: string | null;
  newTracks: number;
}

export type MissingReason = "not_found" | "skipped" | "failed";

/** One row of the missing report. */
export interface MissingRow {
  title: string;
  artists: string[];
  playlist: string;
  reason: MissingReason;
}

/** Error shape returned by every command (`AppError` serialised). */
export interface AppError {
  kind: string;
  message: string;
}
