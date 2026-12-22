// App-wide state (Svelte 5 runes). One instance, imported as `app`.

import { t, type Key } from "./i18n/index.svelte";
import type {
  AppError,
  Library,
  ListeningReport,
  MatchResult,
  MissingRow,
  OwnPlaylist,
  Playlist,
  PlanItem,
  Privacy,
  SyncInfo,
  Track,
  TransferPlan,
  TransferReport,
  YtmAccount,
  YtmSong,
} from "./types";

export const STEPS: { id: string; label: Key; hint: Key }[] = [
  { id: "source", label: "step.source", hint: "step.source.hint" },
  { id: "target", label: "step.target", hint: "step.target.hint" },
  { id: "select", label: "step.select", hint: "step.select.hint" },
  { id: "match", label: "step.match", hint: "step.match.hint" },
  { id: "transfer", label: "step.transfer", hint: "step.transfer.hint" },
];

export type LikedMode = "like" | "playlist";
export type SourceKind = "" | "export" | "link" | "api" | "web";
export type View = "wizard" | "report";
export const LIKED_ID = "__liked__";
/** Selection id of the saved-albums row. */
export const ALBUMS_ID = "__albums__";
export const TOP100_ID = "__top100__";

export interface Toast {
  id: number;
  tone: "error" | "success" | "info";
  title: string;
  message: string;
}

/** Stable identity of a track for dedupe and decisions. */
export function trackKey(t: Track): string {
  if (t.uri) return t.uri;
  const norm = (s: string) => s.toLocaleLowerCase("tr").replace(/\s+/g, " ").trim();
  return `${norm(t.title)}|${t.artists.map(norm).join(",")}`;
}

export function errMessage(e: unknown): string {
  return e && typeof e === "object" && "message" in e ? String((e as AppError).message) : String(e ?? "");
}

/** Keys of the songs an item really sends: one per distinct video, in order. */
export function sentKeys(it: PlanItem): string[] {
  const seen = new Set<string>();
  return it.trackKeys.filter((_, i) => {
    const v = it.videoIds[i];
    return !seen.has(v) && !!seen.add(v);
  });
}

/** A list about to be created while the user has one with that name. */
export interface SameName {
  /** Position in the plan. */
  index: number;
  item: PlanItem;
  existing: OwnPlaylist;
  choice: "add" | "new" | "skip";
}

/** What the user decided for one track: a specific song, or skip (null). */
export type Decision = YtmSong | null;

class AppState {
  view = $state<View>("wizard");
  step = $state(0);
  /** Highest step the user has opened. */
  reached = $state(0);
  /** Title-bar search (filters the list on the step that has one). */
  search = $state("");
  /** Row shown in the selection step's detail pane. */
  focus = $state<string | null>(null);

  library = $state<Library | null>(null);
  source = $state<SourceKind>("");
  /** The way the source step should open with; it clears this once shown. */
  sourceRequest = $state<"export" | null>(null);

  ytm = $state<YtmAccount | null>(null);

  // listening report (export only)
  listening = $state<ListeningReport | null>(null);

  // selection
  selected = $state<Record<string, boolean>>({});
  privacy = $state<Record<string, Privacy>>({});
  likedMode = $state<LikedMode>("like");
  sync = $state<Record<string, SyncInfo>>({});
  onlyNew = $state<Record<string, boolean>>({});

  // matching
  /** Results by track key; survives selection changes, cleared with the library. */
  matchCache = $state<Record<string, MatchResult>>({});
  matchDone = $state(0);
  matchTotal = $state(0);
  matchJobId = $state<string | null>(null);
  decisions = $state<Record<string, Decision>>({});

  // transfer
  report = $state<TransferReport | null>(null);
  transferJobId = $state<string | null>(null);
  /** By position in the plan: two playlists may share a name. */
  transferProgress = $state<Record<number, { done: number; total: number; message: string }>>({});
  /** The selection `report` is about. */
  #reportFor = "";
  /** The plan of the running or finished transfer (the user may have skipped lists). */
  runPlan = $state.raw<TransferPlan | null>(null);
  /** Looking for same-named playlists before a transfer. */
  preparing = $state(false);
  /** Set by the transfer step while its plan can start; the footer's primary
   * action calls it so every step keeps its main action in the same place. */
  startTransfer = $state<(() => void) | null>(null);

  toasts = $state<Toast[]>([]);
  #toastSeq = 0;

  get matching() {
    return this.matchJobId !== null;
  }
  get transferring() {
    return this.transferJobId !== null;
  }

  // --- navigation ----------------------------------------------------------

  go(step: number) {
    if (step < 0 || step >= STEPS.length) return;
    this.view = "wizard";
    // Coming back with another selection: the old result would hide the new plan.
    if (step === 4 && this.report && !this.transferring && this.#selectionId() !== this.#reportFor) this.report = null;
    this.step = step;
    if (step > this.reached) this.reached = step;
  }

  /** Open the source step on the data-file way. */
  goToExport() {
    this.sourceRequest = "export";
    this.go(0);
  }

  #selectionId(): string {
    const ids = Object.keys(this.selected).filter((k) => this.selected[k]);
    return JSON.stringify([ids.sort(), this.likedMode]);
  }

  /** Show the outcome of a transfer of the current selection. */
  setReport(r: TransferReport) {
    this.report = r;
    this.#reportFor = this.#selectionId();
  }

  /** Leave the finished transfer and pick what to move next. */
  newTransfer() {
    this.report = null;
    this.transferProgress = {};
    this.go(2);
  }

  /** Whether step `i` has everything it needs. */
  canEnter(i: number): boolean {
    if (i <= 0) return true;
    if (!this.canLeaveSource) return false;
    if (i === 1) return true;
    if (!this.ytm) return false;
    if (i === 2) return true;
    if (this.selectionCount === 0) return false;
    if (i === 3) return true;
    // Albums are matched during the transfer, so an albums-only selection can go on.
    return !this.matching && (this.matchRows.length > 0 || this.albumsSelected) && this.unmatchedTracks.length === 0;
  }

  get canLeaveSource() {
    return !!this.library && this.trackTotal > 0;
  }

  get trackTotal() {
    if (!this.library) return 0;
    return (
      this.library.liked.length +
      (this.library.albums?.length ?? 0) +
      this.library.playlists.reduce((n, p) => n + p.tracks.length, 0)
    );
  }

  // --- source --------------------------------------------------------------

  setLibrary(lib: Library, source: SourceKind, report: ListeningReport | null = null) {
    this.library = lib;
    this.source = source;
    this.listening = report;
    this.selected = { [LIKED_ID]: lib.liked.length > 0, [ALBUMS_ID]: (lib.albums?.length ?? 0) > 0 };
    this.privacy = { [LIKED_ID]: "PRIVATE" };
    for (const p of lib.playlists) {
      this.selected[p.id] = true;
      this.privacy[p.id] = "PRIVATE";
    }
    this.sync = {};
    this.onlyNew = {};
    this.resetMatching();
  }

  /** Add (or replace) one playlist without dropping earlier match results. */
  addPlaylist(p: Playlist, source: SourceKind = "link") {
    const lib = this.library ?? { liked: [], playlists: [], albums: [], skipped: 0 };
    const existing = lib.playlists.findIndex((x) => x.id === p.id);
    if (existing >= 0) lib.playlists[existing] = p;
    else lib.playlists.push(p);
    this.library = lib;
    if (!this.source) this.source = source;
    this.selected[p.id] = true;
    this.privacy[p.id] ??= "PRIVATE";
    this.report = null;
  }

  removePlaylist(id: string) {
    if (!this.library) return;
    this.library.playlists = this.library.playlists.filter((p) => p.id !== id);
    delete this.selected[id];
    if (this.trackTotal === 0) this.clearLibrary();
  }

  clearLibrary() {
    this.library = null;
    this.source = "";
    this.listening = null;
    this.selected = {};
    this.privacy = {};
    this.sync = {};
    this.onlyNew = {};
    this.resetMatching();
    this.reached = Math.min(this.reached, 1);
  }

  /** Put the listening report's top 100 into the library as a virtual playlist. */
  addTop100(name: string) {
    if (!this.listening) return;
    const tracks: Track[] = this.listening.topTracks.slice(0, 100).map((tt) => ({
      title: tt.title,
      artists: [tt.artist],
      album: tt.album,
      durationMs: null,
      isrc: null,
      uri: tt.uri,
    }));
    this.addPlaylist({ id: TOP100_ID, name, owner: null, tracks }, this.source || "export");
  }

  /** Transfer records belong to an account: after a change the selection step
   * reads them again before anything can be transferred. */
  accountChanged() {
    this.sync = {};
    this.onlyNew = {};
    this.report = null;
    this.transferProgress = {};
    this.reached = Math.min(this.reached, 1);
    this.step = Math.min(this.step, 1);
  }

  // --- selection -----------------------------------------------------------

  /** Unique tracks of everything selected, in first-seen order. */
  readonly selectedTracks: Track[] = $derived.by(() => {
    const lib = this.library;
    if (!lib) return [];
    const seen = new Set<string>();
    const out: Track[] = [];
    const push = (ts: Track[]) => {
      for (const t of ts) {
        const k = trackKey(t);
        if (!seen.has(k)) {
          seen.add(k);
          out.push(t);
        }
      }
    };
    if (this.selected[LIKED_ID]) push(lib.liked);
    for (const p of lib.playlists) if (this.selected[p.id]) push(p.tracks);
    return out;
  });

  get selectionCount() {
    if (!this.library) return 0;
    return (
      (this.selected[LIKED_ID] && this.library.liked.length ? 1 : 0) +
      (this.albumsSelected ? 1 : 0) +
      this.library.playlists.filter((p) => this.selected[p.id]).length
    );
  }

  /** Saved albums are part of the selection. */
  get albumsSelected() {
    return !!this.selected[ALBUMS_ID] && (this.library?.albums?.length ?? 0) > 0;
  }

  // --- matching ------------------------------------------------------------

  resetMatching() {
    this.matchCache = {};
    this.matchDone = 0;
    this.matchTotal = 0;
    this.matchJobId = null;
    this.decisions = {};
    this.report = null;
    this.transferProgress = {};
    this.reached = Math.min(this.reached, 3);
  }

  /** Selected tracks that have no match result yet. */
  get unmatchedTracks(): Track[] {
    return this.selectedTracks.filter((t) => !(trackKey(t) in this.matchCache));
  }

  /** Selected tracks whose search failed and that the user did not settle by hand. */
  get failedTracks(): Track[] {
    return this.selectedTracks.filter((t) => {
      const k = trackKey(t);
      return !!this.matchCache[k]?.searchFailed && !(k in this.decisions);
    });
  }

  /** Match rows for the current selection, in order; result is null until matched. */
  readonly matchRows: { key: string; track: Track; result: MatchResult | null }[] = $derived(
    this.selectedTracks.map((t) => {
      const key = trackKey(t);
      return { key, track: t, result: this.matchCache[key] ?? null };
    }),
  );

  /** Final YT video for a track, or null when skipped / not found. */
  finalSong(r: MatchResult): YtmSong | null {
    const k = trackKey(r.source);
    if (k in this.decisions) return this.decisions[k];
    return r.status === "not_found" ? null : r.best;
  }

  #videoByKey(): Map<string, { videoId: string; key: string }> {
    const m = new Map<string, { videoId: string; key: string }>();
    for (const [k, r] of Object.entries(this.matchCache)) {
      const s = this.finalSong(r);
      if (s) m.set(k, { videoId: s.videoId, key: r.key });
    }
    return m;
  }

  buildPlan(): TransferPlan {
    const lib = this.library;
    if (!lib) return { items: [] };
    const vids = this.#videoByKey();
    const ids = (ts: Track[]) => {
      const videoIds: string[] = [];
      const trackKeys: string[] = [];
      const seen = new Set<string>();
      for (const t of ts) {
        const k = trackKey(t);
        const v = vids.get(k);
        // Two tracks may share a video. Both go in, or smart sync would call
        // the second one new forever; the core sends the video once.
        if (v && !seen.has(k)) {
          seen.add(k);
          videoIds.push(v.videoId);
          trackKeys.push(v.key);
        }
      }
      return { videoIds, trackKeys };
    };
    const description = t("plan.description");
    const syncFields = (id: string | null) => {
      if (!id || id === TOP100_ID) return { sourceId: null, onlyNew: false };
      return { sourceId: id, onlyNew: this.isOnlyNew(id) };
    };
    const items: PlanItem[] = [];
    if (this.selected[LIKED_ID] && lib.liked.length) {
      items.push(
        this.likedMode === "like"
          ? {
              kind: "liked",
              name: t("liked.name"),
              description: null,
              privacy: "PRIVATE",
              ...ids(lib.liked),
              sourceId: null,
              // Songs liked by an earlier run are skipped (liking twice changes nothing).
              onlyNew: true,
            }
          : {
              kind: "playlist",
              name: t("liked.playlistName"),
              description,
              privacy: this.privacy[LIKED_ID] ?? "PRIVATE",
              ...ids(lib.liked),
              ...syncFields(null),
            },
      );
    }
    for (const p of lib.playlists) {
      if (!this.selected[p.id]) continue;
      items.push({
        kind: "playlist",
        name: p.name,
        description,
        privacy: this.privacy[p.id] ?? "PRIVATE",
        ...ids(p.tracks),
        ...syncFields(p.id),
      });
    }
    const out = items.filter((i) => i.videoIds.length > 0);
    if (this.albumsSelected) {
      out.push({
        kind: "albums",
        name: t("albums.name"),
        description: null,
        privacy: "PRIVATE",
        videoIds: [],
        trackKeys: [],
        sourceId: null,
        // Albums saved earlier are skipped (saving twice changes nothing).
        onlyNew: true,
        albums: lib.albums,
      });
    }
    return { items: out };
  }

  /** Whether an item of the plan would make a new playlist nobody asked about.
   * Turning "only add new" off is asking for a new one. */
  #makesPlaylist(it: PlanItem): boolean {
    return it.kind === "playlist" && !it.onlyNew && !(it.sourceId && this.sync[it.sourceId]?.previouslyTransferred);
  }
  makesPlaylists(plan: TransferPlan): boolean {
    return plan.items.some((it) => this.#makesPlaylist(it));
  }

  /** Lists of the plan that would become a second playlist with the same name. */
  sameNames(plan: TransferPlan, own: OwnPlaylist[]): SameName[] {
    const norm = (s: string) => s.normalize("NFC").replace(/[<>]/g, "").replace(/\s+/g, " ").trim().toLocaleLowerCase("tr");
    // Playlists that belong to another list of this library are taken.
    const linked = new Set(Object.values(this.sync).map((s) => s.ytPlaylistId));
    const free = own.filter((o) => !linked.has(o.id));
    const out: SameName[] = [];
    plan.items.forEach((item, index) => {
      if (!this.#makesPlaylist(item)) return;
      const n = sentKeys(item).length;
      const off = (o: OwnPlaylist) => Math.abs((o.tracks ?? 0) - n);
      const same = free.filter((o) => norm(o.name) === norm(item.name)).sort((a, b) => off(a) - off(b));
      if (!same.length) return;
      // One playlist takes one list, also when two lists share the name.
      free.splice(free.indexOf(same[0]), 1);
      out.push({ index, item, existing: same[0], choice: "add" });
    });
    return out;
  }

  /** Selected tracks that will not be transferred, with the lists they came from. */
  missingRows(): MissingRow[] {
    const lib = this.library;
    if (!lib) return [];
    const lists = new Map<string, string[]>();
    const note = (ts: Track[], name: string) => {
      for (const tr of ts) {
        const k = trackKey(tr);
        const arr = lists.get(k) ?? [];
        if (!arr.includes(name)) arr.push(name);
        lists.set(k, arr);
      }
    };
    if (this.selected[LIKED_ID]) note(lib.liked, t("liked.name"));
    for (const p of lib.playlists) if (this.selected[p.id]) note(p.tracks, p.name);
    const out: MissingRow[] = [];
    for (const row of this.matchRows) {
      if (!row.result || this.finalSong(row.result)) continue;
      const skipped = row.key in this.decisions || row.result.manual;
      out.push({
        title: row.track.title,
        artists: row.track.artists,
        playlist: (lists.get(row.key) ?? []).join(", "),
        reason: skipped ? "skipped" : row.result.searchFailed ? "failed" : "not_found",
      });
    }
    for (const it of this.report?.items ?? []) {
      for (const a of it.missingAlbums ?? []) {
        out.push({ title: a.title, artists: a.artists, playlist: t("albums.name"), reason: "not_found" });
      }
    }
    return out;
  }

  /** Smart sync toggle; on by default for lists transferred before. */
  isOnlyNew(id: string): boolean {
    return !!this.sync[id]?.previouslyTransferred && (this.onlyNew[id] ?? true);
  }

  // --- toasts --------------------------------------------------------------

  toast(tone: Toast["tone"], title: string, message = "", ttl = 6000) {
    const id = ++this.#toastSeq;
    this.toasts.push({ id, tone, title, message });
    if (ttl > 0) setTimeout(() => this.dismiss(id), ttl);
  }

  error(e: unknown, title?: string) {
    this.toast("error", title ?? t("toast.genericError"), errMessage(e), 9000);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((x) => x.id !== id);
  }
}

export const app = new AppState();
