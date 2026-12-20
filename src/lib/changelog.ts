// Release notes shown in the "What's new" dialog. Bundled with the app on
// purpose: nothing is fetched from the network (CSP, no telemetry).
// Newest first. Every item has Turkish and English text; keep them in step.

export type NoteKind = "feature" | "fix";

export interface Note {
  kind: NoteKind;
  tr: string;
  en: string;
}

export interface Release {
  version: string;
  /** ISO date, YYYY-MM-DD. */
  date: string;
  notes: Note[];
}

export const CHANGELOG: Release[] = [
  {
    version: "0.2.0",
    date: "2026-12-21",
    notes: [
      {
        kind: "feature",
        tr: "Liste seçme ekranı yenilendi: beğenilen şarkılar ve albümler üstte kendi kartlarında, toplamlarıyla birlikte.",
        en: "A new list picker: liked songs and saved albums sit at the top in their own cards, with their totals.",
      },
      {
        kind: "feature",
        tr: "Çalma listelerinde kapak görselleri: Spotify API ve liste bağlantısından gelir, veri dosyasında listenin baş harfleri görünür.",
        en: "Playlist covers: they come from the Spotify API and playlist links; with the data export each list shows its initials.",
      },
      {
        kind: "feature",
        tr: "Tüm listelerin gizliliği tek seçimle ayarlanır; her liste yine ayrı ayrı değiştirilebilir.",
        en: "Set the privacy of every list in one go; each list can still be changed on its own.",
      },
      {
        kind: "feature",
        tr: "Uzun kitaplıklarda arama ve tümünü seç kaydırırken üstte kalır; seçim özeti alt çubukta görünür.",
        en: "In long libraries, search and select all stay on top while you scroll; the selection summary sits in the bottom bar.",
      },
      {
        kind: "feature",
        tr: "Daha önce aktarılan listeler ve eklenecek yeni şarkılar daha belirgin gösterilir.",
        en: "Lists transferred before, and the new songs they will get, are easier to spot.",
      },
    ],
  },
  {
    version: "0.1.0",
    date: "2026-12-20",
    notes: [
      {
        kind: "feature",
        tr: "İlk sürüm: Spotify kitaplığını YouTube Music'e taşı.",
        en: "First release: move your Spotify library to YouTube Music.",
      },
      {
        kind: "feature",
        tr: "Üç kaynak: Spotify veri dosyası (Premium gerekmez), herkese açık liste bağlantısı ve kendi uygulamanla Spotify API.",
        en: "Three sources: the Spotify data export (no Premium needed), public playlist links, and the Spotify API with your own app.",
      },
      {
        kind: "feature",
        tr: "Beğenilen şarkılar, çalma listeleri ve beğenilen albümler aktarılır.",
        en: "Transfers liked songs, playlists and saved albums.",
      },
      {
        kind: "feature",
        tr: "Akıllı senkron: eşleşmeler hatırlanır, sonraki aktarımlar yalnız yeni şarkıları ekler.",
        en: "Smart sync: matches are remembered and later runs add only new tracks.",
      },
      {
        kind: "feature",
        tr: "Dinleme karnesi: dinleme geçmişinden özet ve tek tıkla Top 100 listesi.",
        en: "Listening report: a summary of your streaming history and a Top 100 list in one click.",
      },
      {
        kind: "feature",
        tr: "Eksikler raporu: bulunamayan şarkılar arama bağlantılarıyla, HTML ya da CSV olarak.",
        en: "Missing report: tracks that could not be found, with search links, as HTML or CSV.",
      },
      {
        kind: "feature",
        tr: "Güncellemeler sorarak gelir; Nakil hiçbir şeyi kendiliğinden kurmaz.",
        en: "Updates are offered, never installed without asking.",
      },
    ],
  },
];

export const LATEST = CHANGELOG[0];

/** Release page on GitHub for a version. */
export function releaseUrl(version: string): string {
  return `https://github.com/zelyvox/nakil/releases/tag/v${version}`;
}

/** Compare dotted versions numerically: <0 if a<b, 0 if equal, >0 if a>b. */
export function cmpVersion(a: string, b: string): number {
  const pa = a.split(".").map((x) => parseInt(x, 10) || 0);
  const pb = b.split(".").map((x) => parseInt(x, 10) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}
