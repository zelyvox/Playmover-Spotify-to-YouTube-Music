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
    version: "0.4.4",
    date: "2026-12-23",
    notes: [
      {
        kind: "feature",
        tr: "Sol alttaki YouTube Music'e tıklayınca hangi hesapta olduğunu görüyor, oradan hesap değiştirebiliyor ya da çıkış yapabiliyorsun.",
        en: "Click YouTube Music at the bottom left to see which account is in use, switch accounts or sign out.",
      },
      {
        kind: "fix",
        tr: "Uygulama ve kurulum dosyası artık Playmover'ın kendi simgesini taşıyor.",
        en: "The app and its installer now carry Playmover's own icon.",
      },
      {
        kind: "fix",
        tr: "Birden çok Google hesabın varsa Playmover artık giriş penceresinde açık olan hesabı kullanıyor, hep ilkini değil.",
        en: "If you have several Google accounts, Playmover now uses the one open in the sign-in window, not always the first.",
      },
      {
        kind: "fix",
        tr: "Dinleme karnesindeki \"Veri dosyası yükle\" düğmesi artık doğrudan veri dosyası seçeneğini açıyor.",
        en: "The button for loading a data file in the listening report now opens the data file option directly.",
      },
      {
        kind: "fix",
        tr: "Playmover'ı uygulama verileriyle birlikte kaldırınca Windows'ta saklanan giriş bilgileri de siliniyor.",
        en: "Uninstalling Playmover together with its app data now also removes the sign-ins stored in Windows.",
      },
    ],
  },
  {
    version: "0.4.2",
    date: "2026-12-22",
    notes: [
      {
        kind: "feature",
        tr: "YouTube Music hesabında aynı adlı bir liste varsa Playmover artık ikincisini oluşturmadan önce soruyor: var olana ekle, yeni oluştur ya da atla.",
        en: "If your YouTube Music account already has a playlist with the same name, Playmover now asks before making a second one: add to it, create a new one or skip.",
      },
      {
        kind: "fix",
        tr: "Bağlantı kopunca ya da YouTube Music istekleri sınırlayınca aranamayan şarkılar artık \"bulunamadı\" diye kalmıyor; \"Yeniden ara\" ile tekrar denenebiliyor.",
        en: "Songs that could not be searched because the connection dropped or YouTube Music limited requests no longer stay \"not found\"; try them again with \"Search again\".",
      },
      {
        kind: "fix",
        tr: "YouTube Music'in kabul etmediği tek bir video artık beğenilenlerin aktarımını durdurmuyor; atlanıp devam ediliyor.",
        en: "A single video YouTube Music refuses no longer stops the transfer of your liked songs; it is skipped.",
      },
      {
        kind: "fix",
        tr: "Daha önce aktarılan beğeniler yeniden gönderilmiyor ve aktarım kayıtları her YouTube Music hesabı için ayrı tutuluyor.",
        en: "Likes moved earlier are not sent again, and transfer records are kept separately for each YouTube Music account.",
      },
      {
        kind: "fix",
        tr: "Aktarım bitince \"Yeni aktarım\" ile hemen yenisine geçilebiliyor; hatayla biten aktarım artık \"tamamlandı\" görünmüyor.",
        en: "Start the next one with \"New transfer\" when a transfer ends; one that ended with an error no longer says \"complete\".",
      },
      {
        kind: "fix",
        tr: "Aynı adlı listelerin ilerlemesi ve sonucu birbirine karışmıyor.",
        en: "Playlists with the same name no longer mix up their progress and results.",
      },
      {
        kind: "fix",
        tr: "Eşleştirmede \"Otomatik seçime dön\" kalıcı oldu ve elle seçince ilk öneri adaylardan kaybolmuyor.",
        en: "\"Back to automatic pick\" is now remembered, and the first suggestion stays among the candidates after a manual pick.",
      },
      {
        kind: "fix",
        tr: "Spotify kitaplığı okunurken kısa bir bağlantı kopması artık listelerin eksik gelmesine yol açmıyor.",
        en: "A short connection drop while reading your Spotify library no longer leaves playlists out.",
      },
      {
        kind: "fix",
        tr: "Dinleme karnesi saatleri bilgisayarının saatiyle gösteriyor; CSV dosyaları Excel'de Türkçe harfleri doğru açıyor.",
        en: "The listening report uses your computer's time zone, and CSV files show accented letters correctly in Excel.",
      },
    ],
  },
  {
    version: "0.4.1",
    date: "2026-12-21",
    notes: [
      {
        kind: "fix",
        tr: "Gelişmiş Spotify girişi (kendi geliştirici uygulamanla) artık bilgisayardaki başka bir programın ya da sayfanın gereksiz istekleriyle yarıda kesilmiyor.",
        en: "The advanced Spotify sign-in (with your own developer app) can no longer be cut short by stray requests from another program or page on your computer.",
      },
    ],
  },
  {
    version: "0.4.0",
    date: "2026-12-21",
    notes: [
      {
        kind: "feature",
        tr: "Playmover'ın kendi dünyası: arka planda notalar ve plaklar Spotify yeşilinden YouTube kırmızısına akıyor; kitaplık yüklenince, bir şarkıyı onaylayınca ve aktarım bitince patlıyorlar.",
        en: "Playmover's own world: notes and vinyl drift from Spotify green to YouTube red behind the app, and burst when a library loads, a song is confirmed and a transfer finishes.",
      },
      {
        kind: "feature",
        tr: "Aktarım sahnesi: şarkılar gerçek adlarıyla Spotify'dan YouTube Music'e uçuyor, sayaçlar canlı artıyor.",
        en: "The transfer stage: songs fly from Spotify to YouTube Music with their real names while the counters climb.",
      },
      {
        kind: "feature",
        tr: "Kaynak ekranı yeniden çizildi: üstte yolculuk sahnesi, kaynaklar kendi animasyonlu çizimleriyle, notlar açılır çiplerde.",
        en: "A redrawn source step: a journey scene on top, each way with its own animated drawing, notes in chips that open.",
      },
      {
        kind: "feature",
        tr: "Dönen plak yükleme işareti, iş sürerken ekolayzer ve canlanan logo; eşleştirmede güven artık ekolayzer çubuğu.",
        en: "A spinning vinyl while loading, an equalizer and a lively logo while working; match confidence is an equalizer meter.",
      },
      {
        kind: "feature",
        tr: "Eşleştirmeyi elle onayla: \"Bu eşleşme doğru\", numaralı adaylar, tablodan tek tıkla onay ve Enter / 1–9 / S tuşları.",
        en: "Review matches by hand: \"This match is right\", numbered candidates, one-click confirm in the table, and the Enter / 1–9 / S keys.",
      },
      {
        kind: "feature",
        tr: "Klip sürümleri artık daha iyi eşleşiyor: girişi ya da sonu olan uzun videolar daha az puan kaybediyor.",
        en: "Music videos match better: longer uploads with an intro or outro lose less credit.",
      },
      {
        kind: "feature",
        tr: "Eşleştirme ve aktarımda kalan tahmini süre; iş sürerken geri dönmek önce sorar.",
        en: "Time left while matching and transferring; leaving a running job asks first.",
      },
      {
        kind: "feature",
        tr: "Koyu tema varsayılan; açık tema ayarlarda.",
        en: "Dark is the default theme; light is in settings.",
      },
    ],
  },
  {
    version: "0.3.0",
    date: "2026-12-21",
    notes: [
      {
        kind: "feature",
        tr: "Yeni ad: Nakil artık Playmover.",
        en: "A new name: Nakil is now Playmover.",
      },
      {
        kind: "feature",
        tr: "Yeni görünüm: Playmover artık bir Windows 11 uygulaması gibi. Sistem yazı tipi, sade gri yüzeyler, açık ve koyu temada Windows mavisi.",
        en: "A new look: Playmover now feels like a Windows 11 app. The system font, calm grey surfaces and the Windows blue, in light and dark.",
      },
      {
        kind: "feature",
        tr: "Adımlar üstte sekme oldu; hesapların ve sürüm alttaki durum çubuğunda, ileri ve geri düğmeleriyle birlikte.",
        en: "The steps are tabs at the top; your accounts and the version sit in the status bar at the bottom, next to Back and Next.",
      },
      {
        kind: "feature",
        tr: "Seçim, eşleştirme ve aktarım ekranları pencerenin tamamını kullanıyor: üstte özet kutuları, gruplu tablolar ve seçtiğin satırın ayrıntılarını gösteren yan panel.",
        en: "The select, match and transfer steps use the whole window: summary tiles on top, grouped tables and a side pane with the details of the row you pick.",
      },
      {
        kind: "feature",
        tr: "Başlık çubuğunda arama: Ctrl+F ile listelerde, şarkılarda ve sanatçılarda ara.",
        en: "Search in the title bar: press Ctrl+F to search playlists, songs and artists.",
      },
      {
        kind: "feature",
        tr: "Spotify hesabınla giriş (resmî olmayan yol): kitaplığın birkaç saniyede gelir, Premium gerekmez. Oturum Playmover kapanınca silinir.",
        en: "Sign in with your Spotify account (unofficial): your library arrives in seconds, no Premium needed. The session is removed when Playmover closes.",
      },
    ],
  },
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
        tr: "Güncellemeler sorarak gelir; Playmover hiçbir şeyi kendiliğinden kurmaz.",
        en: "Updates are offered, never installed without asking.",
      },
    ],
  },
];

export const LATEST = CHANGELOG[0];

/** Release page on GitHub for a version. */
export function releaseUrl(version: string): string {
  return `https://github.com/zelyvox/Playmover-Spotify-to-YouTube-Music/releases/tag/v${version}`;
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
