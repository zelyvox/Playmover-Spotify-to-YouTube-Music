// In-memory stand-in for the Rust core, used only when the UI runs in a plain
// browser (`npm run dev` without Tauri). Data is sample metadata.

import type {
  AppError,
  ExportData,
  PublicPlaylist,
  ListeningReport,
  MissingRow,
  OwnPlaylist,
  SyncInfo,
  Library,
  MatchProgress,
  MatchResult,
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

type Listener<T> = (payload: T) => void;
const listeners: Record<string, Set<Listener<any>>> = {};

export function mockListen<T>(event: string, cb: Listener<T>): () => void {
  (listeners[event] ??= new Set()).add(cb);
  return () => listeners[event]?.delete(cb);
}

function emit<T>(event: string, payload: T) {
  listeners[event]?.forEach((cb) => cb(payload));
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

function fail(kind: string, message: string): never {
  const err: AppError = { kind, message };
  throw err;
}

// --- sample data -----------------------------------------------------------

type Row = [title: string, artist: string, album: string, sec: number];

const ROWS: Row[] = [
  ["Gülpembe", "Barış Manço", "Sahibinden İhtiyaçtan", 252],
  ["Firuze", "Sezen Aksu", "Firuze", 215],
  ["Kuzu Kuzu", "Tarkan", "Karma", 238],
  ["Ele Güne Karşı", "MFÖ", "Ele Güne Karşı", 263],
  ["Bu Akşam", "Duman", "Belki Alışman Lazım", 248],
  ["Bir Kadın Çizeceksin", "maNga", "Şehr-i Hüzün", 260],
  ["İstanbul'da Sonbahar", "Teoman", "Onyedi", 289],
  ["Bir Derdim Var", "Mor ve Ötesi", "Dünya Yalan Söylüyor", 236],
  ["Islak Islak", "Cem Karaca", "Yoksulluk Kader Olamaz", 318],
  ["Cemalım", "Erkin Koray", "Elektronik Türküler", 241],
  ["Durma Yağmur Durma", "Gripin", "Hikayeler Anlatıldı", 222],
  ["Everyway That I Can", "Sertab Erener", "No Boundaries", 183],
  ["Bambaşka Biri", "Ajda Pekkan", "Ajda Pekkan", 205],
  ["Gel", "Mabel Matiz", "Maya", 231],
  ["Koca Yaşlı Şişko Dünya", "Adamlar", "Eksik Parça", 272],
  ["Değmesin Ellerimiz", "Model", "Diğer Taraf", 259],
  ["Sadece", "Kalben", "Kalben", 244],
  ["Geceler", "Ezhel", "Müptezhel", 196],
  ["Herkes Gibisin", "Athena", "Herşey Yolunda", 214],
  ["Unutulmuyor", "Pinhani", "Zaman Beklemez", 268],
  ["Yalnızlık Senfonisi", "Sertab Erener", "Sertab", 247],
  ["Aşk", "Sezen Aksu", "Deniz Yıldızı", 274],
  ["Kumralım", "Feridun Düzağaç", "Alfabe", 283],
  ["Dönence", "Barış Manço", "Darısı Başınıza", 390],
  ["Weird Fishes/Arpeggi", "Radiohead", "In Rainbows", 318],
  ["Instant Crush", "Daft Punk", "Random Access Memories", 337],
  ["Blinding Lights", "The Weeknd", "After Hours", 200],
  ["Do I Wanna Know?", "Arctic Monkeys", "AM", 272],
  ["The Less I Know the Better", "Tame Impala", "Currents", 216],
  ["Pink + White", "Frank Ocean", "Blonde", 184],
  ["Teardrop", "Massive Attack", "Mezzanine", 330],
  ["Roads", "Portishead", "Dummy", 305],
  ["Dreams", "Fleetwood Mac", "Rumours", 257],
  ["Bohemian Rhapsody", "Queen", "A Night at the Opera", 354],
  ["Birds of a Feather", "Billie Eilish", "Hit Me Hard and Soft", 210],
  ["Holocene", "Bon Iver", "Bon Iver, Bon Iver", 337],
  ["Motion Sickness", "Phoebe Bridgers", "Stranger in the Alps", 229],
  ["Money Trees", "Kendrick Lamar", "good kid, m.A.A.d city", 386],
  ["Chamber of Reflection", "Mac DeMarco", "Salad Days", 231],
  ["Space Song", "Beach House", "Depression Cherry", 320],
  ["Maria También", "Khruangbin", "Con Todo El Mundo", 197],
  ["Apocalypse", "Cigarettes After Sex", "Cigarettes After Sex", 290],
  ["Video Games", "Lana Del Rey", "Born to Die", 282],
  ["Nobody", "Mitski", "Be the Cowboy", 193],
  ["Bad Habit", "Steve Lacy", "Gemini Rights", 232],
  ["Kill Bill", "SZA", "SOS", 153],
  ["Midnight City", "M83", "Hurry Up, We're Dreaming", 244],
  ["Breathe (In the Air)", "Pink Floyd", "The Dark Side of the Moon", 169],
  ["Redbone", "Childish Gambino", "\"Awaken, My Love!\"", 327],
  ["Nights", "Frank Ocean", "Blonde", 307],
  ["Electric Feel", "MGMT", "Oracular Spectacular", 229],
  ["Sweater Weather", "The Neighbourhood", "I Love You.", 240],
  ["Little Dark Age", "MGMT", "Little Dark Age", 300],
  ["Lost in Yesterday", "Tame Impala", "The Slow Rush", 250],
  ["Ribs", "Lorde", "Pure Heroine", 258],
  ["Night Owl", "Galimatias", "Renaissance", 185],
  ["Sunset Lover", "Petit Biscuit", "Presence", 237],
  ["Intro", "The xx", "xx", 128],
  ["Says", "Nils Frahm", "Spaces", 529],
  ["Experience", "Ludovico Einaudi", "In a Time Lapse", 315],
  ["Nuvole Bianche", "Ludovico Einaudi", "Una Mattina", 357],
  ["Gymnopédie No. 1", "Erik Satie", "Gymnopédies", 194],
];

function slug(s: string) {
  return s
    .toLocaleLowerCase("tr")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/ı/g, "i")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

function hash(s: string) {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

const TRACKS: Track[] = ROWS.map(([title, artist, album, sec]) => ({
  title,
  artists: [artist],
  album,
  durationMs: sec * 1000,
  isrc: null,
  uri: `spotify:track:${slug(artist + " " + title).slice(0, 22)}`,
}));

const pick = (...idx: number[]) => idx.map((i) => TRACKS[i]).filter(Boolean);
const range = (a: number, b: number) => Array.from({ length: b - a }, (_, i) => a + i);

// `?demo=big` (browser preview only): a library the size of a real account,
// 1,174 liked songs and 44 lists with long Turkish names, for layout work.
const BIG = typeof location !== "undefined" && new URLSearchParams(location.search).get("demo") === "big";

const BIG_NAMES = [
  "Pazar Sabahı Kahvaltı Şarkıları", "Uzun Yol Gece Sürüşü İçin Seçtiklerim", "Türkçe Rock", "Gece Çalışma",
  "Yağmurlu Günlerin Hüzünlü Eşlikçileri", "Spor", "Lo-fi & Odak", "Eski Defterler (70'ler & 80'ler)",
  "Anadolu Rock Klasikleri ve Unutulmuş Plaklar", "Düğün", "Arabesk Gecesi", "Yaz 2019", "Yaz 2021", "Yaz 2024",
  "Sınav Haftası Sessiz Çalışma Listesi", "Mutfakta", "Bisiklet Turu", "Ankara Akşamları", "Karadeniz Türküleri",
  "Caz Kulübünde Bir Gece", "Uyku Öncesi", "Sevgiliye Mixtape (Düzeltilmiş Sürüm)", "Çocukluğumun Çizgi Film Şarkıları",
  "Haftasonu Temizliği", "Kampüs Radyosu Arşivi 2016–2018", "Akustik", "Elektronik Keşifler", "Film Müzikleri",
  "Kahve Molası", "Yeni Çıkanlar Haziran", "Babamın Kaset Koleksiyonundan Seçmeler", "Koşu 10K", "Hip-Hop Türkçe",
  "Klasik Müzik Başlangıç Rehberi", "Dans", "İstanbul'da Bir Gün", "Yol Şarkıları", "Sakin Pazar", "Parti",
  "Mezuniyet", "Kamp Ateşi Başında Gitarla Çalınacaklar", "Indie Keşif", "Hüzünlü", "Doğum Günü Partisi Hazırlığı",
];

/** Sample cover as an inline SVG (the preview never fetches remote images). */
function cover(i: number) {
  const hue = (i * 47) % 360;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><rect width="2" height="2" fill="hsl(${hue} 35% 45%)"/><rect width="1" height="1" fill="hsl(${hue + 40} 40% 60%)"/><rect x="1" y="1" width="1" height="1" fill="hsl(${hue + 80} 30% 35%)"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
const BROKEN_COVER = "data:image/png;base64,AAAA";

function bigLibrary(): Library {
  const liked = Array.from({ length: 1174 }, (_, i) => {
    const tr = TRACKS[i % TRACKS.length];
    return i < TRACKS.length ? tr : { ...tr, title: `${tr.title} (${Math.floor(i / TRACKS.length) + 1})`, uri: null };
  });
  const albums = Array.from({ length: 86 }, (_, i) => ({ title: `Albüm ${i + 1}`, artists: [TRACKS[i % TRACKS.length].artists[0]], uri: null }));
  const playlists: Playlist[] = BIG_NAMES.map((name, i) => ({
    id: i === 36 ? "37i9yol" : i === 2 ? "37i9rock" : `37i9big${i}`,
    name,
    owner: i % 7 === 3 ? "Spotify" : i % 5 === 4 ? "Deniz Yılmazoğlu" : "sen",
    tracks: pick(...range(0, TRACKS.length).filter((k) => (k * 7 + i * 3) % (3 + (i % 4)) === 0)),
    // A few local covers, and one that fails to load (falls back to initials).
    image: i === 1 ? BROKEN_COVER : i % 6 === 0 ? cover(i) : null,
  }));
  return { liked, albums, playlists, skipped: 3 };
}

function sampleLibrary(): Library {
  if (BIG) return bigLibrary();
  return {
    liked: pick(0, 1, 4, 6, 13, 16, 17, 24, 26, 27, 28, 29, 31, 34, 36, 39, 41, 42, 43, 44, 45, 49, 52, 53, 55, 58),
    albums: [
      { title: "Karma", artists: ["Tarkan"], uri: null },
      { title: "Gülümse", artists: ["Sezen Aksu"], uri: null },
      { title: "AM", artists: ["Arctic Monkeys"], uri: null },
      { title: "Kayıp Albüm (Demo)", artists: ["Bilinmeyen Grup"], uri: null },
    ],
    playlists: [
      { id: "37i9yol", name: "Yol Şarkıları", owner: "sen", tracks: pick(0, 3, 4, 9, 14, 23, 25, 26, 32, 33, 46, 50, 53) },
      { id: "37i9gece", name: "Gece Çalışma", owner: "sen", tracks: pick(24, 30, 31, 39, 41, 47, 55, 56, 57, 58, 59, 60, 61) },
      { id: "37i9rock", name: "Türkçe Rock", owner: "sen", tracks: pick(...range(4, 12), 15, 18, 19, 22) },
      { id: "37i9odak", name: "Lo-fi & Odak", owner: "sen", tracks: pick(38, 40, 44, 48, 51, 54, 56, 57, 59) },
      { id: "37i9eski", name: "Eski Defterler (70'ler & 80'ler)", owner: "sen", tracks: pick(0, 1, 2, 3, 8, 9, 12, 20, 21, 23, 32, 33, 47) },
    ],
    skipped: 3,
  };
}

// --- Spotify ---------------------------------------------------------------

let spotifyStatus: SpotifyApiStatus = { loggedIn: false, clientId: null, displayName: null };


export async function spotifyLoadExport(_directory: boolean): Promise<ExportData | null> {
  await sleep(900);
  return { library: sampleLibrary(), report: listeningReport() };
}

export async function spotifyLoadPublic(url: string): Promise<PublicPlaylist> {
  await sleep(700);
  const m = url.match(/open\.spotify\.com\/(?:intl-[a-z]+\/)?playlist\/([A-Za-z0-9]+)/);
  if (!m) fail("invalid_input", "Bu bir Spotify çalma listesi bağlantısına benzemiyor.");
  const id = m[1];
  const h = hash(id);
  const names = ["Haftanın Keşifleri", "Kahve Molası", "Pazar Sabahı", "Koşu Temposu", "Yağmurlu Günler"];
  const start = h % 30;
  const playlist: Playlist = {
    id,
    name: names[h % names.length],
    owner: "spotify",
    tracks: TRACKS.slice(start, start + 8 + (h % 10)),
  };
  // Every other link pretends to be a long list cut at the public cap.
  const truncated = h % 2 === 0;
  return { playlist, truncated, total: truncated ? 100 + (h % 300) : playlist.tracks.length };
}

export async function spotifyApiStatus(): Promise<SpotifyApiStatus> {
  await sleep(150);
  return spotifyStatus;
}

export async function spotifyApiLogin(clientId: string): Promise<SpotifyApiStatus> {
  await sleep(1400);
  if (!/^[a-f0-9]{32}$/i.test(clientId.trim()))
    fail("invalid_input", "Client ID 32 karakterlik bir onaltılık dizi olmalı.");
  spotifyStatus = { loggedIn: true, clientId: clientId.trim(), displayName: "Örnek Hesap" };
  return spotifyStatus;
}

export async function spotifyApiLoad(): Promise<Library> {
  await sleep(1100);
  if (!spotifyStatus.loggedIn) fail("auth", "Önce Spotify'a giriş yapmalısın.");
  return sampleLibrary();
}

export async function spotifyApiLogout(): Promise<void> {
  await sleep(200);
  spotifyStatus = { loggedIn: false, clientId: null, displayName: null };
}

// Spotify web player sign-in: a fake window that "signs in" after a moment.
let webTimer: ReturnType<typeof setTimeout> | null = null;
let webReject: ((e: AppError) => void) | null = null;
let webSignedIn = false;

export function spotifyWebLogin(): Promise<SpotifyWebAccount> {
  return new Promise((resolve, reject) => {
    webReject = reject;
    webTimer = setTimeout(() => {
      webTimer = null;
      webReject = null;
      webSignedIn = true;
      resolve({ displayName: "Örnek Hesap" });
    }, 2400);
  });
}

export async function spotifyWebCancel(): Promise<void> {
  if (webTimer) clearTimeout(webTimer);
  webTimer = null;
  webReject?.({ kind: "cancelled", message: "Login window closed." });
  webReject = null;
}

export async function spotifyWebLoad(): Promise<Library> {
  await sleep(4000);
  if (!webSignedIn) fail("auth", "Önce Spotify'a giriş yapmalısın.");
  return sampleLibrary();
}

export async function spotifyWebLogout(): Promise<void> {
  await sleep(200);
  webSignedIn = false;
}

// --- YouTube Music ---------------------------------------------------------

let ytm: YtmAccount | null = null;

export async function ytmConnect(rawHeaders: string): Promise<YtmAccount> {
  await sleep(1000);
  if (!/cookie\s*:/i.test(rawHeaders) || !/SAPISID/i.test(rawHeaders))
    fail("ytm_auth", "Başlıklarda Cookie satırı ya da SAPISID bulunamadı. İsteği yeniden kopyala.");
  ytm = { name: "Örnek Kullanıcı", handle: "@ornek-kullanici" };
  return ytm;
}

let loginTimer: ReturnType<typeof setTimeout> | null = null;
let loginReject: ((e: AppError) => void) | null = null;

export function ytmLoginWindow(): Promise<YtmAccount> {
  return new Promise((resolve, reject) => {
    loginReject = reject;
    loginTimer = setTimeout(() => {
      loginTimer = null;
      loginReject = null;
      ytm = { name: "Örnek Kullanıcı", handle: "@ornek-kullanici" };
      resolve(ytm);
    }, 2600);
  });
}

export async function ytmLoginCancel(): Promise<void> {
  if (loginTimer) clearTimeout(loginTimer);
  loginTimer = null;
  loginReject?.({ kind: "cancelled", message: "Login window closed." });
  loginReject = null;
}

export async function ytmStatus(): Promise<YtmAccount | null> {
  await sleep(150);
  return ytm;
}

export async function ytmDisconnect(): Promise<void> {
  await sleep(200);
  ytm = null;
}

// --- matching --------------------------------------------------------------

const cancelled = new Set<string>();

function vid(seed: string) {
  const abc = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
  let h = hash(seed);
  let out = "";
  for (let i = 0; i < 11; i++) {
    out += abc[h % 64];
    h = Math.imul(h ^ (h >>> 13), 2654435761) >>> 0;
  }
  return out;
}

function song(t: Track, suffix: string, artists = t.artists, dur = t.durationMs): YtmSong {
  const title = suffix ? `${t.title} ${suffix}` : t.title;
  return { videoId: vid(title + artists.join()), title, artists, album: t.album, durationMs: dur };
}

function mkey(t: Track) {
  return t.uri ?? `${t.title.toLowerCase()}|${t.artists.join(",").toLowerCase()}`;
}

function fakeMatch(t: Track): MatchResult {
  const key = mkey(t);
  const h = hash(t.title + t.artists.join());
  const roll = h % 100;
  const alts = [
    song(t, "(Live)", t.artists, (t.durationMs ?? 200000) + 23000),
    song(t, "(Remastered)"),
    song(t, "", ["Çeşitli Sanatçılar"]),
    song(t, "(Cover)", ["Akustik Kafe"]),
  ];
  if (roll < 8) return { key, source: t, best: null, confidence: 0, status: "not_found", alternatives: alts.slice(2), cached: false, manual: false };
  if (roll < 24)
    return {
      key,
      cached: false,
      manual: false,
      source: t,
      best: song(t, roll % 2 ? "(Live)" : "(Sped Up)", t.artists, (t.durationMs ?? 0) + 19000),
      confidence: 0.48 + (h % 20) / 100,
      status: "uncertain",
      alternatives: [song(t, ""), ...alts.slice(1, 3)],
    };
  return {
    key,
    cached: false,
    manual: false,
    source: t,
    best: song(t, ""),
    confidence: 0.86 + (h % 14) / 100,
    status: "matched",
    alternatives: alts.slice(0, 3),
  };
}

const matchedBefore = new Set<string>();
/** Manual choices by key (null = skip), like the core's remembered choices. */
const manual = new Map<string, YtmSong | null>();

export async function chooseMatch(key: string, song: YtmSong | null): Promise<void> {
  await sleep(60);
  manual.set(key, song);
}

export async function restoreMatch(r: MatchResult): Promise<void> {
  await sleep(60);
  manual.delete(mkey(r.source));
}

// `?demo=search-error`: every fifth search fails the first time.
const failOnce = new Set<string>();
const searchFails = (k: string) =>
  new URLSearchParams(location.search).get("demo") === "search-error" &&
  hash(k) % 5 === 0 &&
  !failOnce.has(k) &&
  !!failOnce.add(k);

export async function matchTracks(jobId: string, tracks: Track[]): Promise<MatchResult[]> {
  cancelled.delete(jobId);
  const out: MatchResult[] = [];
  for (let i = 0; i < tracks.length; i++) {
    if (cancelled.has(jobId)) fail("cancelled", "Matching cancelled.");
    const k = mkey(tracks[i]);
    // A few tracks pretend to come from an earlier run.
    const cached = matchedBefore.has(k) || hash(k) % 9 === 0;
    if (!cached) await sleep(45 + (hash(tracks[i].title) % 90));
    matchedBefore.add(k);
    const chosen = manual.get(k);
    const base = fakeMatch(tracks[i]);
    const result: MatchResult = chosen !== undefined
      ? { ...base, best: chosen, status: chosen ? "matched" : "not_found", confidence: chosen ? 1 : 0, manual: true, cached: true }
      : searchFails(k)
        ? { ...base, best: null, alternatives: [], confidence: 0, status: "not_found", cached: false, searchFailed: true }
        : { ...base, cached };
    out.push(result);
    emit<MatchProgress>("match-progress", { jobId, done: i + 1, total: tracks.length, index: i, result });
  }
  return out;
}

export async function searchAlternatives(query: string): Promise<YtmSong[]> {
  await sleep(600);
  const q = query.trim();
  if (!q) return [];
  const base: Track = { title: q, artists: ["Bilinmeyen Sanatçı"], album: null, durationMs: 214000, isrc: null, uri: null };
  return [song(base, ""), song(base, "(Official Audio)"), song(base, "(Live)"), song(base, "(Lyrics)")];
}

// --- transfer --------------------------------------------------------------

/** Two lists of the sample library exist already; `?demo=own-error` fails. */
export async function ytmOwnPlaylists(): Promise<OwnPlaylist[]> {
  await sleep(500);
  if (new URLSearchParams(location.search).get("demo") === "own-error") fail("parse", "unexpected playlist list from YouTube Music");
  return [
    { id: "PLgece", name: "gece çalışma ", tracks: 12 },
    { id: "PLodak", name: "Lo-fi & Odak", tracks: 9 },
    { id: "PLbaska", name: "Başka Liste", tracks: 40 },
  ];
}

export async function runTransfer(jobId: string, plan: TransferPlan): Promise<TransferReport> {
  cancelled.delete(jobId);
  const report: TransferReport = { items: [], cancelled: false };
  for (const [index, item] of plan.items.entries()) {
    if (item.kind === "albums") {
      const albums = item.albums ?? [];
      emit<TransferProgress>("transfer-progress", { jobId, index, item: item.name, done: 0, total: albums.length, message: "saving" });
      await sleep(700);
      const missing = albums.filter((a) => a.title.includes("Demo"));
      emit<TransferProgress>("transfer-progress", { jobId, index, item: item.name, done: albums.length, total: albums.length, message: "saving" });
      report.items.push({
        kind: "albums",
        name: item.name,
        playlistId: null,
        added: albums.length - missing.length,
        failed: missing.length,
        error: null,
        missingAlbums: missing,
      });
      continue;
    }
    const total = new Set(item.videoIds).size;
    let added = 0;
    let failed = 0;
    emit<TransferProgress>("transfer-progress", {
      jobId,
      index,
      item: item.name,
      done: 0,
      total,
      message: item.kind === "liked" ? "Beğeniler işleniyor" : "Çalma listesi oluşturuluyor",
    });
    await sleep(500);
    for (let i = 0; i < total; i += 5) {
      if (cancelled.has(jobId)) {
        report.cancelled = true;
        report.items.push({ kind: item.kind, name: item.name, playlistId: null, added, failed, error: "İptal edildi" });
        return report;
      }
      await sleep(260);
      const batch = Math.min(5, total - i);
      const bad = hash(item.name + i) % 23 === 0 ? 1 : 0;
      added += batch - bad;
      failed += bad;
      emit<TransferProgress>("transfer-progress", {
        jobId,
        index,
        item: item.name,
        done: i + batch,
        total,
        message: `${i + batch}/${total} şarkı eklendi`,
      });
    }
    report.items.push({
      kind: item.kind,
      name: item.name,
      playlistId: item.kind === "playlist" ? "PL" + vid(item.name) + vid(item.name + "x") : null,
      added,
      failed,
      error: failed ? `${failed} şarkı eklenemedi (video kullanılamıyor).` : null,
    });
  }
  return report;
}

export async function syncStatus(playlists: Playlist[]): Promise<Record<string, SyncInfo>> {
  await sleep(250);
  const out: Record<string, SyncInfo> = {};
  for (const { id } of playlists) {
    const before = id === "37i9yol" || id === "37i9rock";
    out[id] = {
      previouslyTransferred: before,
      ytPlaylistId: before ? "PL" + vid(id) + vid(id + "y") : null,
      newTracks: before ? 1 + (hash(id) % 4) : 0,
    };
  }
  return out;
}

export async function saveMissingReport(path: string, rows: MissingRow[]): Promise<string | null> {
  await sleep(300);
  console.info("[mock] missing report saved:", path, rows.length);
  return `C:\\Users\\ornek\\Documents\\${path}`;
}

function listeningReport(): ListeningReport {
  const topTracks = TRACKS.map((t) => {
    const h = hash(t.title);
    const plays = 6 + (h % 140);
    return {
      title: t.title,
      artist: t.artists[0],
      album: t.album,
      uri: t.uri,
      plays,
      minutes: Math.round((plays * (t.durationMs ?? 200000)) / 60000),
    };
  }).sort((a, b) => b.minutes - a.minutes);
  const artists = new Map<string, { name: string; minutes: number; plays: number }>();
  for (const t of topTracks) {
    const a = artists.get(t.artist) ?? { name: t.artist, minutes: 0, plays: 0 };
    a.minutes += t.minutes;
    a.plays += t.plays;
    artists.set(t.artist, a);
  }
  const byHour = Array.from({ length: 24 }, (_, h) =>
    Math.round(60 + 900 * Math.exp(-((h - 22) ** 2) / 18) + 520 * Math.exp(-((h - 9) ** 2) / 6) + (hash("h" + h) % 120)),
  );
  const byWeekday = [1180, 1260, 1105, 1320, 1490, 1710, 1380];
  const byMonth = Array.from({ length: 12 }, (_, i) => {
    const m = i + 1;
    return { month: `2026-${String(m).padStart(2, "0")}`, minutes: 1500 + (hash("m" + m) % 2400) };
  });
  const totalMinutes = byMonth.reduce((n, m) => n + m.minutes, 0);
  return {
    totalMinutes,
    totalPlays: topTracks.reduce((n, t) => n + t.plays, 0),
    firstDate: "2026-01-01",
    lastDate: "2026-12-14",
    topTracks: topTracks.slice(0, 100),
    topArtists: [...artists.values()].sort((a, b) => b.minutes - a.minutes).slice(0, 50),
    byHour,
    byWeekday,
    byMonth,
  };
}

export async function cancelJob(jobId: string): Promise<void> {
  cancelled.add(jobId);
}

export async function saveReportCsv(path: string, _report: TransferReport): Promise<string | null> {
  await sleep(300);
  console.info("[mock] rapor kaydedildi:", path);
  return `C:\\Users\\ornek\\Documents\\${path}`;
}
