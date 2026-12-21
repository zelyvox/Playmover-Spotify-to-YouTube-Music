//! Normalise and score YouTube Music candidates for a Spotify track.
//! Pure functions only (no I/O); unit tested at the bottom of this file.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;
use strsim::normalized_levenshtein;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::model::{Album, MatchResult, MatchStatus, Track, YtmAlbum, YtmSong};

/// Confidence at or above this is `Matched`.
pub const MATCHED: f32 = 0.80;
/// Confidence at or above this (and below `MATCHED`) is `Uncertain`; below is `NotFound`.
pub const UNCERTAIN: f32 = 0.55;

const W_TITLE: f32 = 0.50;
const W_ARTIST: f32 = 0.35;
const W_DURATION: f32 = 0.15;
const VERSION_PENALTY: f32 = 0.25;
/// Duration difference (seconds) with full credit / zero credit.
const DUR_FULL_SECS: f32 = 3.0;
/// A shorter candidate is likely an edit or another recording: strict.
const DUR_ZERO_SECS: f32 = 20.0;
/// A longer one may be the same song with an intro or outro (YouTube
/// uploads are often the music video): lenient, more so for a video title.
const DUR_ZERO_LONGER_SECS: f32 = 45.0;
const DUR_ZERO_VIDEO_SECS: f32 = 120.0;

// ---------------------------------------------------------------- regexes

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("valid regex"))
}

/// Decoration keywords that may appear anywhere inside a bracket / dash segment.
fn re_deco_any() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)\b(?:remaster(?:ed|s)?|live|radio edit|single version|album version|mono|stereo|deluxe|explicit|bonus track|soundtrack|motion picture|official|video|video ?clip|klip|lyrics?|visuali[sz]er|audio|hd|4k)\b",
    )
}

/// Marks of a music-video upload in a title ("Official Video", "Klip", "MV").
fn re_video() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)\b(?:official (?:music )?video|music video|video ?clip|videoclip|klip|mv|visuali[sz]er)\b",
    )
}

/// Decoration keywords that only count at the start of a segment.
fn re_deco_lead() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^\W*(?:feat|ft|featuring|with|from)\b")
}

fn re_bracket() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"[\(\[\{][^\)\]\}]*[\)\]\}]")
}

fn re_dash() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\s+[-\u{2013}\u{2014}]\s+")
}

fn re_feat_tail() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)\s+(?:feat|ft|featuring)\b\.?\s.*$")
}

fn re_artist_split() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)\s*[&,;/]\s*|\s+(?:x|and|ve|feat\.?|ft\.?|featuring|with)\s+",
    )
}

fn re_version() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)\b(remix|remixed|live|acoustic|instrumental|sped up|speed up|slowed|karaoke|cover|nightcore|8d)\b",
    )
}

// ---------------------------------------------------------------- helpers

/// Lowercase, strip combining marks, Turkish-safe (`İ`, `ı` -> `i`).
fn fold(s: &str) -> String {
    let mut pre = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{130}' | '\u{131}' => pre.push('i'),
            'ø' | 'Ø' => pre.push('o'),
            'đ' | 'Đ' => pre.push('d'),
            'ł' | 'Ł' => pre.push('l'),
            'æ' | 'Æ' => pre.push_str("ae"),
            'ß' => pre.push_str("ss"),
            _ => pre.push(c),
        }
    }
    pre.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}

fn is_decoration(seg: &str) -> bool {
    re_deco_lead().is_match(seg) || re_deco_any().is_match(seg)
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Remove "(feat. X)", "[Live]", "- 2011 Remaster", trailing "feat. X" etc.
/// Case-insensitive; leaves the rest of the text (case, accents) untouched.
fn strip_decorations(s: &str) -> String {
    // 1. bracketed groups that are decorations
    let no_brackets = re_bracket().replace_all(s, |caps: &regex::Captures| {
        let m = &caps[0];
        if is_decoration(m) {
            String::new()
        } else {
            m.to_string()
        }
    });
    // 2. dash-separated segments that are decorations
    let mut parts = re_dash().split(&no_brackets);
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        if !is_decoration(p) {
            out.push_str(" - ");
            out.push_str(p);
        }
    }
    // 3. trailing "feat. X"
    let out = re_feat_tail().replace(&out, "");
    collapse_ws(&out)
}

/// Replace punctuation by spaces (apostrophes vanish, `&` becomes "and"), collapse spaces.
fn clean_punct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\'' | '\u{2019}' | '`' => {}
            '&' => out.push_str(" and "),
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    collapse_ws(&out)
}

/// Set of version keywords (remix, live, ...) found in the raw title.
fn version_keywords(raw_title: &str) -> BTreeSet<String> {
    let f = fold(raw_title).replace('-', " ");
    re_version()
        .find_iter(&f)
        .map(|m| {
            let k = collapse_ws(m.as_str());
            match k.as_str() {
                "remixed" => "remix".to_string(),
                "speed up" => "sped up".to_string(),
                _ => k,
            }
        })
        .collect()
}

fn token_dice(a: &str, b: &str) -> f32 {
    let ta: BTreeSet<&str> = a.split_whitespace().collect();
    let tb: BTreeSet<&str> = b.split_whitespace().collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f32;
    2.0 * inter / (ta.len() + tb.len()) as f32
}

/// Better of normalised Levenshtein and token Dice overlap; inputs already normalised.
fn text_sim(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    (normalized_levenshtein(a, b) as f32).max(token_dice(a, b))
}

/// Normalised names for an artist string: the whole string plus its
/// "&" / "," / " x " / " and " / "feat." parts.
fn artist_names(raw: &str) -> Vec<String> {
    let mut names = vec![normalize_artist(raw)];
    for part in re_artist_split().split(raw) {
        let n = normalize_artist(part);
        if !n.is_empty() && !names.contains(&n) {
            names.push(n);
        }
    }
    names.retain(|n| !n.is_empty());
    names
}

fn artist_sim(src: &[String], cand: &[String]) -> f32 {
    let s: Vec<String> = src.iter().flat_map(|a| artist_names(a)).collect();
    let c: Vec<String> = cand.iter().flat_map(|a| artist_names(a)).collect();
    let mut best = 0.0f32;
    for a in &s {
        for b in &c {
            best = best.max(text_sim(a, b));
        }
    }
    best
}

// ------------------------------------------------------------- public API

/// Lowercase, strip accents/diacritics, drop decorations such as
/// "(feat. X)", "- Remastered 2011", "[Live]", punctuation; collapse spaces.
pub fn normalize_title(s: &str) -> String {
    clean_punct(&strip_decorations(&fold(s)))
}

/// Lowercase, strip diacritics, drop "the " prefix and punctuation.
pub fn normalize_artist(s: &str) -> String {
    let n = clean_punct(&fold(s));
    match n.strip_prefix("the ") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => n,
    }
}

/// The search query sent to YT Music for a track.
pub fn build_query(t: &Track) -> String {
    let title = strip_decorations(&t.title);
    let title = if title.is_empty() {
        collapse_ws(&t.title)
    } else {
        title
    };
    match t.artists.iter().find(|a| !a.trim().is_empty()) {
        Some(a) => format!("{} {}", a.trim(), title),
        None => title,
    }
}

/// 0.0 ..= 1.0 similarity between a source track and a candidate.
pub fn score(t: &Track, c: &YtmSong) -> f32 {
    let title = text_sim(&normalize_title(&t.title), &normalize_title(&c.title));
    let artist = artist_sim(&t.artists, &c.artists);

    let mut total = W_TITLE * title + W_ARTIST * artist;
    let mut weight = W_TITLE + W_ARTIST;
    let mut far_off = false;
    if let (Some(a), Some(b)) = (t.duration_ms, c.duration_ms) {
        let diff = (a as f32 - b as f32).abs() / 1000.0;
        let zero = if b <= a {
            DUR_ZERO_SECS
        } else if re_video().is_match(&fold(&c.title)) {
            DUR_ZERO_VIDEO_SECS
        } else {
            DUR_ZERO_LONGER_SECS
        };
        let d = if diff <= DUR_FULL_SECS {
            1.0
        } else if diff >= zero {
            far_off = true;
            0.0
        } else {
            1.0 - (diff - DUR_FULL_SECS) / (zero - DUR_FULL_SECS)
        };
        total += W_DURATION * d;
        weight += W_DURATION;
    }
    // Unknown duration: weight is redistributed proportionally to title/artist.
    let mut s = total / weight;

    if version_keywords(&t.title) != version_keywords(&c.title) {
        s -= VERSION_PENALTY;
    }
    // Same words but a very different length is a different recording:
    // never auto-accept it.
    if far_off {
        s = s.min(MATCHED - 0.01);
    }
    s.clamp(0.0, 1.0)
}

/// Stable identity of a source track: the Spotify URI when known, otherwise
/// normalised title + first artist. Used by smart sync and manual choices.
pub fn track_key(t: &Track) -> String {
    match t.uri.as_deref() {
        Some(u) if u.starts_with("spotify:track:") => u.to_string(),
        _ => format!(
            "t:{}|{}",
            normalize_title(&t.title),
            t.artists
                .first()
                .map(|a| normalize_artist(a))
                .unwrap_or_default()
        ),
    }
}

/// Score all candidates, choose the best, set status from the thresholds,
/// keep up to 4 runners-up as alternatives (best first).
pub fn pick(t: &Track, candidates: Vec<YtmSong>) -> MatchResult {
    let mut scored: Vec<(f32, YtmSong)> =
        candidates.into_iter().map(|c| (score(t, &c), c)).collect();
    // Stable sort keeps the search engine's own order for ties.
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut it = scored.into_iter();
    match it.next() {
        None => MatchResult {
            key: track_key(t),
            source: t.clone(),
            best: None,
            confidence: 0.0,
            status: MatchStatus::NotFound,
            alternatives: Vec::new(),
            cached: false,
            manual: false,
            search_failed: false,
        },
        Some((conf, best)) => {
            let status = if conf >= MATCHED {
                MatchStatus::Matched
            } else if conf >= UNCERTAIN {
                MatchStatus::Uncertain
            } else {
                MatchStatus::NotFound
            };
            MatchResult {
                key: track_key(t),
                source: t.clone(),
                best: Some(best),
                confidence: conf,
                status,
                alternatives: it.take(4).map(|(_, c)| c).collect(),
                cached: false,
                manual: false,
                search_failed: false,
            }
        }
    }
}

/// Title, version words and artist names of a song, to tell whether another
/// upload is the same song.
pub struct Fingerprint {
    title: String,
    versions: BTreeSet<String>,
    artists: Vec<String>,
}

impl Fingerprint {
    pub fn new(title: &str, artists: &[String]) -> Self {
        Self {
            title: normalize_title(title),
            versions: version_keywords(title),
            artists: artists.iter().flat_map(|a| artist_names(a)).collect(),
        }
    }

    /// Exact on purpose: a near miss would leave a song out.
    pub fn same_song(&self, o: &Fingerprint) -> bool {
        !self.title.is_empty()
            && self.title == o.title
            && self.versions == o.versions
            && self.artists.iter().any(|a| o.artists.contains(a))
    }
}

// --- albums ------------------------------------------------------------

/// An album counts as found at or above this score.
pub const ALBUM_MATCH: f32 = 0.78;
const ALBUM_W_TITLE: f32 = 0.6;
const ALBUM_W_ARTIST: f32 = 0.4;

fn re_edition() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"(?i)\b(?:edition|anniversary|expanded|special|collector'?s|version|remaster(?:ed)?)\b",
    )
}

/// Album title without edition notes in brackets or after a dash
/// ("Karma (Deluxe Edition)", "OK Computer - 20th Anniversary").
fn album_title(s: &str) -> String {
    let folded = fold(s);
    let bracket = re_bracket();
    let without: String = bracket
        .replace_all(&folded, |c: &regex::Captures| {
            if re_edition().is_match(&c[0]) || is_decoration(&c[0]) {
                " ".to_string()
            } else {
                c[0].to_string()
            }
        })
        .into_owned();
    let head = match without.split_once(" - ") {
        Some((h, tail)) if re_edition().is_match(tail) || is_decoration(tail) => h.to_string(),
        _ => without,
    };
    clean_punct(&strip_decorations(&head))
}

/// Stable smart-sync key of a saved album.
pub fn album_key(a: &Album) -> String {
    match a.uri.as_deref() {
        Some(u) if u.starts_with("spotify:album:") => u.to_string(),
        _ => format!(
            "a:{}|{}",
            album_title(&a.title),
            a.artists.first().map(|x| normalize_artist(x)).unwrap_or_default()
        ),
    }
}

pub fn album_query(a: &Album) -> String {
    format!("{} {}", a.title, a.artists.first().map(String::as_str).unwrap_or(""))
        .trim()
        .to_string()
}

pub fn album_score(a: &Album, c: &YtmAlbum) -> f32 {
    let title = text_sim(&album_title(&a.title), &album_title(&c.title));
    let artist = if c.artists.is_empty() {
        0.0
    } else {
        artist_sim(&a.artists, &c.artists)
    };
    ALBUM_W_TITLE * title + ALBUM_W_ARTIST * artist
}

/// Best candidate at or above `ALBUM_MATCH`, with its score.
pub fn pick_album(a: &Album, candidates: &[YtmAlbum]) -> Option<(YtmAlbum, f32)> {
    candidates
        .iter()
        .map(|c| (c, album_score(a, c)))
        .filter(|(_, s)| *s >= ALBUM_MATCH)
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(c, s)| (c.clone(), s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprints_tell_songs_apart() {
        let f = |t: &str, a: &str| Fingerprint::new(t, &[a.to_string()]);
        let song = f("Timber (feat. Kesha)", "Pitbull");
        assert!(song.same_song(&f("Timber", "Pitbull & Kesha")));
        assert!(!song.same_song(&f("Timber (Live)", "Pitbull")));
        assert!(!song.same_song(&f("Timber", "Someone Else")));
        assert!(!song.same_song(&f("Time", "Pitbull")));
        assert!(!f("", "A").same_song(&f("", "A")));
    }

    fn tr(title: &str, artists: &[&str], dur: Option<u64>) -> Track {
        Track {
            title: title.into(),
            artists: artists.iter().map(|s| s.to_string()).collect(),
            album: None,
            duration_ms: dur,
            isrc: None,
            uri: None,
        }
    }

    fn yt(id: &str, title: &str, artists: &[&str], dur: Option<u64>) -> YtmSong {
        YtmSong {
            video_id: id.into(),
            title: title.into(),
            artists: artists.iter().map(|s| s.to_string()).collect(),
            album: None,
            duration_ms: dur,
        }
    }

    #[test]
    fn normalize_title_strips_decorations() {
        assert_eq!(
            normalize_title("Fly Me to the Moon (feat. Foo) - 2011 Remaster"),
            "fly me to the moon"
        );
        assert_eq!(normalize_title("Song [Live at Wembley]"), "song");
        assert_eq!(normalize_title("Song - Radio Edit"), "song");
        assert_eq!(normalize_title("Song (Remastered 2009)"), "song");
        assert_eq!(normalize_title("Song feat. Someone"), "song");
        assert_eq!(normalize_title("Don't Stop"), "dont stop");
        assert_eq!(normalize_title("Let It Go (From \"Frozen\")"), "let it go");
    }

    #[test]
    fn normalize_title_keeps_version_words() {
        assert_eq!(normalize_title("Song (Remix)"), "song remix");
        assert_eq!(normalize_title("Song - Acoustic"), "song acoustic");
        assert_eq!(normalize_title("Song (Sped Up)"), "song sped up");
        // Non-decoration brackets keep their words.
        assert_eq!(normalize_title("Song (Pt. 2)"), "song pt 2");
    }

    #[test]
    fn normalize_turkish_and_accents() {
        assert_eq!(normalize_title("Gülümse"), "gulumse");
        assert_eq!(
            normalize_title("IŞIK İÇİNDE ığ ÇĞÖŞÜ"),
            "isik icinde ig cgosu"
        );
        assert_eq!(normalize_artist("Sezen Aksu"), "sezen aksu");
        assert_eq!(normalize_artist("Sigur Rós"), "sigur ros");
        assert_eq!(normalize_artist("Beyoncé"), "beyonce");
    }

    #[test]
    fn normalize_artist_drops_the() {
        assert_eq!(normalize_artist("The Beatles"), "beatles");
        assert_eq!(normalize_artist("AC/DC"), "ac dc");
        assert_eq!(normalize_artist("The"), "the");
    }

    #[test]
    fn exact_match_scores_one() {
        let t = tr("Yesterday", &["The Beatles"], Some(125_000));
        let c = yt("a", "Yesterday", &["The Beatles"], Some(125_000));
        assert!(score(&t, &c) >= 0.99);
    }

    #[test]
    fn feat_in_title_vs_artist_field() {
        let t = tr("Song (feat. Guest)", &["Main"], Some(200_000));
        let c = yt("a", "Song", &["Main", "Guest"], Some(201_000));
        assert!(score(&t, &c) >= 0.95, "{}", score(&t, &c));
        // and the reverse: feat only in the candidate title
        let t2 = tr("Song", &["Main"], Some(200_000));
        let c2 = yt("a", "Song (feat. Guest)", &["Main"], Some(200_000));
        assert!(score(&t2, &c2) >= 0.95);
    }

    #[test]
    fn remaster_suffix_is_ignored() {
        let t = tr("Yesterday - 2011 Remaster", &["The Beatles"], Some(125_000));
        let c = yt("a", "Yesterday", &["The Beatles"], Some(126_000));
        assert!(score(&t, &c) >= 0.95);
        let c2 = yt(
            "b",
            "Yesterday (Remastered 2009)",
            &["The Beatles"],
            Some(125_000),
        );
        assert!(score(&t, &c2) >= 0.95);
    }

    #[test]
    fn turkish_accents_match() {
        let t = tr("Gülümse", &["Sezen Aksu"], Some(240_000));
        let c = yt("a", "Gulumse", &["Sezen Aksu"], Some(240_000));
        assert!(score(&t, &c) >= 0.95);
    }

    #[test]
    fn remix_is_penalised() {
        let t = tr("Song", &["Artist"], Some(200_000));
        let orig = yt("a", "Song", &["Artist"], Some(200_000));
        let remix = yt("b", "Song - Remix", &["Artist"], Some(200_000));
        let (so, sr) = (score(&t, &orig), score(&t, &remix));
        assert!(so - sr > 0.2, "{so} {sr}");
        assert!(sr < MATCHED);
        // Source is the remix, candidate the original: also penalised.
        let t2 = tr("Song (Remix)", &["Artist"], Some(200_000));
        assert!(score(&t2, &orig) < MATCHED);
        assert!(score(&t2, &remix) >= 0.95);
    }

    #[test]
    fn live_vs_studio_is_penalised() {
        let t = tr("Song", &["Artist"], Some(200_000));
        let live = yt("a", "Song (Live)", &["Artist"], Some(200_000));
        let studio = yt("b", "Song", &["Artist"], Some(200_000));
        assert!(score(&t, &live) < MATCHED);
        assert!(score(&t, &studio) > score(&t, &live));
    }

    #[test]
    fn far_duration_lowers_status() {
        let t = tr("Song", &["Artist"], Some(200_000));
        let near = yt("a", "Song", &["Artist"], Some(202_000));
        let far = yt("b", "Song", &["Artist"], Some(290_000));
        assert!(score(&t, &far) < score(&t, &near));
        assert_eq!(pick(&t, vec![near]).status, MatchStatus::Matched);
        assert_ne!(pick(&t, vec![far]).status, MatchStatus::Matched);
        // mid range is linear: 11.5 s shorter is about half credit
        let mid = yt("c", "Song", &["Artist"], Some(188_500));
        let s = score(&t, &mid);
        assert!(s > 0.90 && s < 0.95, "{s}");
    }

    #[test]
    fn longer_candidate_is_judged_softer_than_shorter() {
        let t = tr("Song", &["Artist"], Some(200_000));
        let longer = yt("a", "Song", &["Artist"], Some(230_000));
        let shorter = yt("b", "Song", &["Artist"], Some(170_000));
        assert!(score(&t, &longer) > score(&t, &shorter));
        assert_eq!(pick(&t, vec![longer]).status, MatchStatus::Matched);
        assert_ne!(pick(&t, vec![shorter]).status, MatchStatus::Matched);
    }

    #[test]
    fn music_video_with_intro_still_matches() {
        let t = tr("Gülpembe", &["Barış Manço"], Some(252_000));
        let clip = yt("v", "Gülpembe (Official Video)", &["Barış Manço"], Some(330_000));
        let klip = yt("k", "Gülpembe - Klip", &["Barış Manço"], Some(310_000));
        assert_eq!(pick(&t, vec![clip]).status, MatchStatus::Matched);
        assert_eq!(pick(&t, vec![klip]).status, MatchStatus::Matched);
        // Far longer still is not auto-accepted.
        let long = yt("l", "Gülpembe (Official Video)", &["Barış Manço"], Some(420_000));
        assert_ne!(pick(&t, vec![long]).status, MatchStatus::Matched);
    }

    #[test]
    fn missing_duration_redistributes_weight() {
        let t = tr("Song", &["Artist"], None);
        let c = yt("a", "Song", &["Artist"], Some(200_000));
        assert!(score(&t, &c) >= 0.99);
        let t2 = tr("Song", &["Artist"], Some(200_000));
        let c2 = yt("a", "Song", &["Artist"], None);
        assert!(score(&t2, &c2) >= 0.99);
        // A wrong artist still fails without duration.
        let bad = yt("b", "Song", &["Metallica"], None);
        assert!(score(&t2, &bad) < MATCHED);
    }

    #[test]
    fn multi_artist_strings() {
        let t = tr("Song", &["Artist B"], Some(200_000));
        for joined in [
            "Artist A & Artist B",
            "Artist A, Artist B",
            "Artist A x Artist B",
            "Artist A and Artist B",
        ] {
            let c = yt("a", "Song", &[joined], Some(200_000));
            assert!(score(&t, &c) >= 0.95, "{joined}: {}", score(&t, &c));
        }
        // multiple source artists, any one is enough
        let t2 = tr("Song", &["Nobody", "Artist B"], Some(200_000));
        let c2 = yt("a", "Song", &["Artist B"], Some(200_000));
        assert!(score(&t2, &c2) >= 0.8);
        // a band whose name contains "and" still matches itself
        let t3 = tr("Song", &["Simon & Garfunkel"], Some(200_000));
        let c3 = yt("a", "Song", &["Simon and Garfunkel"], Some(200_000));
        assert!(score(&t3, &c3) >= 0.95);
    }

    #[test]
    fn same_title_wrong_artist_is_uncertain_or_worse() {
        let t = tr("Hello", &["Adele"], Some(295_000));
        let c = yt("a", "Hello", &["Metallica"], Some(295_000));
        let r = pick(&t, vec![c]);
        assert_ne!(r.status, MatchStatus::Matched);
        assert!(r.confidence < MATCHED);
    }

    #[test]
    fn unrelated_candidate_is_not_found() {
        let t = tr("Yesterday", &["The Beatles"], Some(125_000));
        let c = yt(
            "a",
            "Completely Different Thing",
            &["Someone Else"],
            Some(300_000),
        );
        let r = pick(&t, vec![c]);
        assert_eq!(r.status, MatchStatus::NotFound);
        assert!(r.best.is_some());
    }

    #[test]
    fn pick_empty_candidates() {
        let t = tr("Song", &["Artist"], None);
        let r = pick(&t, vec![]);
        assert_eq!(r.status, MatchStatus::NotFound);
        assert_eq!(r.confidence, 0.0);
        assert!(r.best.is_none());
        assert!(r.alternatives.is_empty());
    }

    #[test]
    fn pick_orders_and_caps_alternatives() {
        let t = tr("Song", &["Artist"], Some(200_000));
        let cands = vec![
            yt("remix", "Song - Remix", &["Artist"], Some(200_000)),
            yt("far", "Song", &["Artist"], Some(260_000)),
            yt("best", "Song", &["Artist"], Some(200_500)),
            yt("other", "Another Song", &["Artist"], Some(200_000)),
            yt("live", "Song (Live)", &["Artist"], Some(200_000)),
            yt("junk", "Zzz", &["Qqq"], Some(10_000)),
            yt("junk2", "Yyy", &["Www"], None),
        ];
        let r = pick(&t, cands);
        assert_eq!(r.best.as_ref().unwrap().video_id, "best");
        assert_eq!(r.status, MatchStatus::Matched);
        assert_eq!(r.alternatives.len(), 4);
        assert!(r.alternatives.iter().all(|a| a.video_id != "best"));
        // alternatives are best-first
        let scores: Vec<f32> = r.alternatives.iter().map(|a| score(&t, a)).collect();
        assert!(scores.windows(2).all(|w| w[0] >= w[1]), "{scores:?}");
    }

    #[test]
    fn scores_stay_in_range() {
        let t = tr("A", &["B"], Some(1));
        for c in [
            yt("1", "", &[], None),
            yt("2", "A (Live)", &["B"], Some(999_999_999)),
            yt("3", "A", &["B"], Some(1)),
        ] {
            let s = score(&t, &c);
            assert!((0.0..=1.0).contains(&s), "{s}");
        }
    }

    #[test]
    fn build_query_output() {
        let t = tr(
            "Yesterday - Remastered 2009",
            &["The Beatles", "Guest"],
            None,
        );
        assert_eq!(build_query(&t), "The Beatles Yesterday");
        let t = tr("Gülümse (feat. Biri) [Live]", &["Sezen Aksu"], None);
        assert_eq!(build_query(&t), "Sezen Aksu Gülümse");
        let t = tr("Song (Remix)", &[], None);
        assert_eq!(build_query(&t), "Song (Remix)");
        let t = tr("Song  feat. X", &["A"], None);
        assert_eq!(build_query(&t), "A Song");
    }

    fn alb(title: &str, artist: &str) -> Album {
        Album {
            title: title.into(),
            artists: vec![artist.into()],
            uri: None,
        }
    }

    fn yta(title: &str, artist: &str) -> YtmAlbum {
        YtmAlbum {
            browse_id: "MPREb_x".into(),
            playlist_id: "OLAK5uy_x".into(),
            title: title.into(),
            artists: vec![artist.into()],
            year: None,
        }
    }

    #[test]
    fn album_editions_match_the_plain_album() {
        let a = alb("Karma (Deluxe Edition)", "Tarkan");
        assert!(album_score(&a, &yta("Karma", "Tarkan")) > 0.95);
        let b = alb("OK Computer - 20th Anniversary Edition", "Radiohead");
        assert!(album_score(&b, &yta("OK Computer", "Radiohead")) > 0.95);
    }

    #[test]
    fn album_pick_rejects_wrong_artist_or_title() {
        let a = alb("Karma", "Tarkan");
        assert!(pick_album(&a, &[yta("Karma", "Arctic Monkeys")]).is_none());
        assert!(pick_album(&a, &[yta("Ölürüm Sana", "Tarkan")]).is_none());
        let picked = pick_album(&a, &[yta("Karma Police", "Radiohead"), yta("Karma", "Tarkan")]);
        assert_eq!(picked.unwrap().0.artists, vec!["Tarkan".to_string()]);
    }

    #[test]
    fn album_key_prefers_uri() {
        let mut a = alb("Karma", "Tarkan");
        assert!(album_key(&a).starts_with("a:"));
        a.uri = Some("spotify:album:abc".into());
        assert_eq!(album_key(&a), "spotify:album:abc");
    }
}
