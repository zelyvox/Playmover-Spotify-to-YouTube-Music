//! Spotify data export (zip or extracted folder) -> `ExportData`.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use serde_json::Value;

use super::report::{Play, build_report};
use crate::error::{AppError, AppResult};
use crate::model::{Album, ExportData, Library, Playlist, Track};

/// Largest single export file we read (zip entry or file in a folder).
/// Real files are far smaller (history comes in ~12 MB chunks); parsing
/// JSON costs many times the file size, so this also bounds memory.
const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
/// All recognised files together.
const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
/// Recognised files in one export.
const MAX_FILES: usize = 300;
/// How deep the folder walker goes below the selected folder.
const MAX_DEPTH: usize = 8;

/// Read at most `MAX_FILE_BYTES`; a larger file is an error, not a silent cut.
fn read_capped(r: impl Read, name: &str) -> AppResult<Vec<u8>> {
    read_limited(r, name, MAX_FILE_BYTES)
}

fn read_limited(r: impl Read, name: &str, limit: u64) -> AppResult<Vec<u8>> {
    let mut buf = Vec::new();
    r.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|_| AppError::Input(format!("could not read '{name}' from the export")))?;
    if buf.len() as u64 > limit {
        return Err(AppError::Input(format!(
            "'{name}' in the export is larger than {} MB; it was not read",
            limit / (1024 * 1024)
        )));
    }
    Ok(buf)
}

/// Symlink, junction or other reparse point: the walker never follows these.
fn is_link(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Library,
    Playlists,
    HistoryAccount,
    HistoryExtended,
}

fn classify(file_name: &str) -> Option<Kind> {
    let n = file_name.to_lowercase();
    if !n.ends_with(".json") {
        return None;
    }
    if n == "yourlibrary.json" {
        Some(Kind::Library)
    } else if n.starts_with("playlist") {
        Some(Kind::Playlists)
    } else if n.starts_with("streaming_history_audio_") {
        Some(Kind::HistoryExtended)
    } else if n.starts_with("streaminghistory") && !n.contains("podcast") {
        Some(Kind::HistoryAccount)
    } else {
        None
    }
}

fn base_name(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// Where a recognised file lives; read one at a time, never all at once.
enum Src {
    Zip(usize),
    File(PathBuf),
}

struct Found {
    zip: Option<zip::ZipArchive<File>>,
    files: Vec<(Kind, String, Src)>,
}

fn too_many() -> AppError {
    AppError::Input(format!(
        "the export has more than {MAX_FILES} Spotify files; it was not read"
    ))
}

fn too_large(name: &str) -> AppError {
    AppError::Input(format!(
        "'{name}' in the export is larger than {} MB; it was not read",
        MAX_FILE_BYTES / (1024 * 1024)
    ))
}

/// List every recognised file (kind, file name, location), sorted by name.
fn collect(path: &Path) -> AppResult<Found> {
    let mut files = Vec::new();
    let mut zip_archive = None;
    if path.is_dir() {
        walk(path, 0, &mut files)?;
    } else if path.is_file() {
        let file = File::open(path)?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|_| AppError::Input("the selected file is not a valid .zip archive".into()))?;
        for i in 0..zip.len() {
            let entry = match zip.by_index(i) {
                Ok(e) => e,
                Err(_) => continue,
            };
            // Only plain files: links and folders are never read.
            if entry.is_dir() || entry.is_symlink() {
                continue;
            }
            let name = match entry.name() {
                Ok(n) => n.to_string(),
                Err(_) => continue,
            };
            if name.starts_with("__MACOSX") {
                continue;
            }
            let base = base_name(&name).to_string();
            if let Some(kind) = classify(&base) {
                // The declared size can lie; `read_capped` still enforces the cap.
                if entry.size() > MAX_FILE_BYTES {
                    return Err(too_large(&base));
                }
                if files.len() >= MAX_FILES {
                    return Err(too_many());
                }
                files.push((kind, base, Src::Zip(i)));
            }
        }
        zip_archive = Some(zip);
    } else {
        return Err(AppError::Input("the selected path does not exist".into()));
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(Found {
        zip: zip_archive,
        files,
    })
}

impl Found {
    fn read(&mut self, name: &str, src: &Src) -> AppResult<Vec<u8>> {
        match src {
            Src::File(p) => read_capped(File::open(p)?, name),
            Src::Zip(i) => {
                let zip = self
                    .zip
                    .as_mut()
                    .ok_or_else(|| AppError::Input("the export archive is not open".into()))?;
                let entry = zip
                    .by_index(*i)
                    .map_err(|_| AppError::Input(format!("could not read '{name}' from the export")))?;
                read_capped(entry, name)
            }
        }
    }
}

/// Walk the folder without following links, at most `MAX_DEPTH` levels down.
fn walk(dir: &Path, depth: usize, out: &mut Vec<(Kind, String, Src)>) -> AppResult<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        let meta = std::fs::symlink_metadata(&p)?;
        if is_link(&meta) {
            continue;
        }
        if meta.is_dir() {
            if depth < MAX_DEPTH {
                walk(&p, depth + 1, out)?;
            }
        } else if meta.is_file()
            && let Some(name) = p.file_name().and_then(|n| n.to_str())
            && let Some(kind) = classify(name)
        {
            if meta.len() > MAX_FILE_BYTES {
                return Err(too_large(name));
            }
            if out.len() >= MAX_FILES {
                return Err(too_many());
            }
            out.push((kind, name.to_string(), Src::File(p.clone())));
        }
    }
    Ok(())
}

pub fn load_export(path: &Path) -> AppResult<ExportData> {
    let mut found = collect(path)?;
    if found.files.is_empty() {
        return Err(AppError::Input(
            "no Spotify export files found. Expected YourLibrary.json, Playlist1.json (Playlist*.json) \
             and/or StreamingHistory_music_*.json / Streaming_History_Audio_*.json"
                .into(),
        ));
    }

    let mut library = Library::default();
    let mut account_plays: Vec<Play> = Vec::new();
    let mut extended_plays: Vec<Play> = Vec::new();
    let mut ids = PlaylistIds::default();

    let files = std::mem::take(&mut found.files);
    let mut total: u64 = 0;
    for (kind, name, src) in &files {
        // One file in memory at a time: read, parse, drop.
        let bytes = found.read(name, src)?;
        total = total.saturating_add(bytes.len() as u64);
        if total > MAX_TOTAL_BYTES {
            return Err(AppError::Input(format!(
                "the export is larger than {} MB in total; it was not read",
                MAX_TOTAL_BYTES / (1024 * 1024)
            )));
        }
        let value: Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(_) => {
                // A single broken file is not fatal, but we count it.
                library.skipped += 1;
                let _ = name;
                continue;
            }
        };
        match kind {
            Kind::Library => parse_library(&value, &mut library),
            Kind::Playlists => parse_playlists(&value, &mut library, &mut ids),
            Kind::HistoryAccount => parse_account_history(&value, &mut account_plays),
            Kind::HistoryExtended => parse_extended_history(&value, &mut extended_plays),
        }
    }

    let plays = if extended_plays.is_empty() {
        account_plays
    } else {
        extended_plays
    };
    let report = build_report(&plays);

    if library.liked.is_empty()
        && library.playlists.is_empty()
        && library.albums.is_empty()
        && report.is_none()
    {
        return Err(AppError::Input(
            "the export files contained no liked songs, playlists or listening history".into(),
        ));
    }
    Ok(ExportData { library, report })
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(String::from)
}

fn parse_library(root: &Value, lib: &mut Library) {
    let Some(items) = root.get("tracks").and_then(Value::as_array) else {
        return;
    };
    for it in items {
        match (s(it, "track"), s(it, "artist")) {
            (Some(title), Some(artist)) => lib.liked.push(Track {
                title,
                artists: vec![artist],
                album: s(it, "album"),
                duration_ms: None,
                isrc: None,
                uri: s(it, "uri"),
            }),
            _ => lib.skipped += 1,
        }
    }
    for it in root
        .get("albums")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match (s(it, "album"), s(it, "artist")) {
            (Some(title), Some(artist)) => lib.albums.push(Album {
                title,
                artists: vec![artist],
                uri: s(it, "uri"),
            }),
            _ => lib.skipped += 1,
        }
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Stable playlist ids for smart sync: `slug(name)`, then `slug(name)-2`,
/// `-3`… for repeats, in file order. They do not move when another playlist
/// is added or removed, only when same-named ones are reordered.
#[derive(Default)]
struct PlaylistIds {
    seen: HashMap<String, u32>,
    used: HashSet<String>,
}

impl PlaylistIds {
    fn next(&mut self, name: &str) -> String {
        let mut base = slug(name);
        if base.is_empty() {
            base = "playlist".into();
        }
        let n = self.seen.entry(base.clone()).or_insert(0);
        loop {
            *n += 1;
            let id = if *n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            // Guard against a name whose slug already looks like "x-2".
            if self.used.insert(id.clone()) {
                return id;
            }
        }
    }
}

fn parse_playlists(root: &Value, lib: &mut Library, ids: &mut PlaylistIds) {
    let Some(lists) = root.get("playlists").and_then(Value::as_array) else {
        return;
    };
    for pl in lists {
        let name = s(pl, "name").unwrap_or_else(|| "Untitled".into());
        let mut tracks = Vec::new();
        if let Some(items) = pl.get("items").and_then(Value::as_array) {
            for it in items {
                match it.get("track").filter(|t| t.is_object()) {
                    Some(t) => match (s(t, "trackName"), s(t, "artistName")) {
                        (Some(title), Some(artist)) => tracks.push(Track {
                            title,
                            artists: vec![artist],
                            album: s(t, "albumName"),
                            duration_ms: None,
                            isrc: None,
                            uri: s(t, "trackUri"),
                        }),
                        _ => lib.skipped += 1,
                    },
                    None => lib.skipped += 1,
                }
            }
        }
        lib.playlists.push(Playlist {
            id: ids.next(&name),
            name,
            owner: None,
            tracks,
            image: None,
        });
    }
}

/// Spotify writes play times in UTC; "busiest hour" means the user's clock.
fn to_zone<Tz: chrono::TimeZone>(utc: NaiveDateTime, tz: &Tz) -> NaiveDateTime {
    utc.and_utc().with_timezone(tz).naive_local()
}

fn parse_account_history(root: &Value, out: &mut Vec<Play>) {
    let Some(rows) = root.as_array() else { return };
    for r in rows {
        let (Some(artist), Some(title), Some(end)) =
            (s(r, "artistName"), s(r, "trackName"), s(r, "endTime"))
        else {
            continue;
        };
        let Ok(end) = NaiveDateTime::parse_from_str(&end, "%Y-%m-%d %H:%M") else {
            continue;
        };
        let ms = r.get("msPlayed").and_then(Value::as_u64).unwrap_or(0);
        out.push(Play {
            title,
            artist,
            album: None,
            uri: None,
            end: to_zone(end, &chrono::Local),
            ms,
        });
    }
}

fn parse_extended_history(root: &Value, out: &mut Vec<Play>) {
    let Some(rows) = root.as_array() else { return };
    for r in rows {
        let (Some(title), Some(ts)) = (s(r, "master_metadata_track_name"), s(r, "ts")) else {
            continue;
        };
        let artist = s(r, "master_metadata_album_artist_name").unwrap_or_default();
        let Ok(end) = NaiveDateTime::parse_from_str(&ts, "%Y-%m-%dT%H:%M:%SZ") else {
            continue;
        };
        let ms = r.get("ms_played").and_then(Value::as_u64).unwrap_or(0);
        out.push(Play {
            title,
            artist,
            album: s(r, "master_metadata_album_album_name"),
            uri: s(r, "spotify_track_uri"),
            end: to_zone(end, &chrono::Local),
            ms,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const LIB: &str = r#"{"tracks":[{"artist":"A","album":"Al","track":"T1","uri":"spotify:track:1"},{"artist":"","track":"bad"}],"albums":[]}"#;
    const PL: &str = r#"{"playlists":[{"name":"My List!","lastModifiedDate":"2024-01-01","items":[
        {"track":{"trackName":"S1","artistName":"B","albumName":"X","trackUri":"spotify:track:2"},"episode":null,"audiobook":null,"localTrack":null,"addedDate":"2024-01-01"},
        {"track":null,"episode":{"name":"pod"},"addedDate":"2024-01-01"},
        {"track":{"trackName":"S2"}}]}]}"#;
    const HIST: &str =
        r#"[{"endTime":"2024-01-31 22:15","artistName":"A","trackName":"T1","msPlayed":200000}]"#;
    const EXT: &str = r#"[{"ts":"2024-01-31T22:15:03Z","ms_played":100000,"master_metadata_track_name":"T1","master_metadata_album_artist_name":"A","master_metadata_album_album_name":"Al","spotify_track_uri":"spotify:track:1"},
        {"ts":"2024-02-01T10:00:00Z","ms_played":5000,"master_metadata_track_name":null,"episode_name":"pod"}]"#;

    #[test]
    fn play_times_move_to_the_users_zone() {
        let utc = NaiveDateTime::parse_from_str("2024-01-31 22:15", "%Y-%m-%d %H:%M").unwrap();
        let istanbul = chrono::FixedOffset::east_opt(3 * 3600).unwrap();
        assert_eq!(to_zone(utc, &istanbul).to_string(), "2024-02-01 01:15:00");
    }

    fn check(d: &ExportData) {
        assert_eq!(d.library.liked.len(), 1);
        assert_eq!(d.library.liked[0].title, "T1");
        assert_eq!(d.library.playlists.len(), 1);
        assert_eq!(d.library.playlists[0].id, "my-list");
        assert_eq!(d.library.playlists[0].tracks.len(), 1);
        // bad library row + episode + malformed item
        assert_eq!(d.library.skipped, 3);
        let r = d.report.as_ref().unwrap();
        assert_eq!(r.top_tracks.len(), 1);
    }

    #[test]
    fn zip_and_folder() {
        let dir = std::env::temp_dir().join(format!("nakil-export-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let top = dir.join("Spotify Account Data");
        std::fs::create_dir_all(&top).unwrap();
        for (n, c) in [
            ("YourLibrary.json", LIB),
            ("Playlist1.json", PL),
            ("StreamingHistory_music_0.json", HIST),
        ] {
            std::fs::write(top.join(n), c).unwrap();
        }
        std::fs::write(top.join("StreamingHistory_podcast_0.json"), "[]").unwrap();
        check(&load_export(&dir).unwrap());

        let zip_path = dir.join("export.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            for (n, c) in [
                ("Spotify Account Data/YourLibrary.json", LIB),
                ("Spotify Account Data/Playlist1.json", PL),
                (
                    "Spotify Account Data/Streaming_History_Audio_2024.json",
                    EXT,
                ),
                ("Spotify Account Data/StreamingHistory_music_0.json", HIST),
            ] {
                w.start_file(n, opts).unwrap();
                w.write_all(c.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        let d = load_export(&zip_path).unwrap();
        check(&d);
        // extended preferred: has album and uri
        assert!(d.report.unwrap().top_tracks[0].uri.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn playlist_ids_are_stable_slugs() {
        let pl = r#"{"playlists":[
            {"name":"Yolculuk Şarkıları","items":[]},
            {"name":"Chill","items":[]},
            {"name":"Yolculuk Şarkıları","items":[]},
            {"name":"İstanbul Gece","items":[]},
            {"name":"Chill","items":[]},
            {"name":"Yolculuk Şarkıları","items":[]},
            {"name":"!!!","items":[]}]}"#;
        let v: Value = serde_json::from_str(pl).unwrap();
        let mut lib = Library::default();
        parse_playlists(&v, &mut lib, &mut PlaylistIds::default());
        let ids: Vec<&str> = lib.playlists.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "yolculuk-şarkıları",
                "chill",
                "yolculuk-şarkıları-2",
                "i\u{307}stanbul-gece",
                "chill-2",
                "yolculuk-şarkıları-3",
                "playlist"
            ]
        );
        // Removing an unrelated playlist does not move the others.
        let v2: Value = serde_json::from_str(
            r#"{"playlists":[{"name":"Yolculuk Şarkıları"},{"name":"Yolculuk Şarkıları"}]}"#,
        )
        .unwrap();
        let mut lib2 = Library::default();
        parse_playlists(&v2, &mut lib2, &mut PlaylistIds::default());
        assert_eq!(lib2.playlists[1].id, "yolculuk-şarkıları-2");
        // A name whose slug already ends in "-2" never collides.
        let mut ids = PlaylistIds::default();
        assert_eq!(ids.next("Mix 2"), "mix-2");
        assert_eq!(ids.next("Mix"), "mix");
        assert_eq!(ids.next("Mix"), "mix-3");
    }

    #[test]
    fn size_cap() {
        assert_eq!(read_limited(&b"0123456789"[..], "f", 10).unwrap().len(), 10);
        let e = read_limited(&b"0123456789x"[..], "f", 10).unwrap_err();
        assert!(matches!(e, AppError::Input(m) if m.contains("larger than")));
    }

    #[test]
    fn library_albums() {
        let v: Value = serde_json::from_str(
            r#"{"tracks":[],"albums":[{"artist":"Tarkan","album":"Karma","uri":"spotify:album:1"},{"album":"No artist"}]}"#,
        )
        .unwrap();
        let mut lib = Library::default();
        parse_library(&v, &mut lib);
        assert_eq!(lib.albums.len(), 1);
        assert_eq!(lib.albums[0].title, "Karma");
        assert_eq!(lib.albums[0].uri.as_deref(), Some("spotify:album:1"));
        assert_eq!(lib.skipped, 1);
    }

    #[test]
    fn caps_on_file_size_and_count() {
        let dir = std::env::temp_dir().join(format!("nakil-export-caps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Oversized file: refused before reading (sparse, nothing is written).
        let big = File::create(dir.join("Playlist1.json")).unwrap();
        big.set_len(MAX_FILE_BYTES + 1).unwrap();
        drop(big);
        assert!(matches!(load_export(&dir), Err(AppError::Input(_))));
        std::fs::remove_file(dir.join("Playlist1.json")).unwrap();
        // Too many recognised files.
        for i in 0..=MAX_FILES {
            std::fs::write(dir.join(format!("Playlist{i}.json")), "[]").unwrap();
        }
        let mut out = Vec::new();
        assert!(matches!(walk(&dir, 0, &mut out), Err(AppError::Input(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn walker_depth_cap() {
        let dir = std::env::temp_dir().join(format!("nakil-export-deep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ok = dir.clone();
        for i in 0..MAX_DEPTH {
            ok = ok.join(format!("d{i}"));
        }
        let too_deep = ok.join("deeper");
        std::fs::create_dir_all(&too_deep).unwrap();
        std::fs::write(ok.join("YourLibrary.json"), LIB).unwrap();
        std::fs::write(too_deep.join("Playlist1.json"), PL).unwrap();
        let mut out = Vec::new();
        walk(&dir, 0, &mut out).unwrap();
        let names: Vec<&str> = out.iter().map(|(_, n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["YourLibrary.json"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn walker_skips_junctions() {
        let dir =
            std::env::temp_dir().join(format!("nakil-export-junction-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("target");
        let root = dir.join("root");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(target.join("Playlist1.json"), PL).unwrap();
        let link = root.join("link");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if made {
            let mut out = Vec::new();
            walk(&root, 0, &mut out).unwrap();
            assert!(out.is_empty(), "junction was followed");
        }
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_recognised() {
        let dir = std::env::temp_dir().join(format!("nakil-export-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("other.json"), "{}").unwrap();
        assert!(matches!(load_export(&dir), Err(AppError::Input(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
