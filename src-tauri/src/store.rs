//! Smart-sync memory: remembered matches and what was transferred where.
//! A JSON file in the app data folder. No credentials in here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::matcher::track_key;
use crate::model::{MatchStatus, Playlist, SyncInfo, YtmSong};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMatch {
    /// None = the user skipped it, or nothing was found.
    pub song: Option<YtmSong>,
    pub status: MatchStatus,
    pub confidence: f32,
    pub manual: bool,
    #[serde(default)]
    pub alternatives: Vec<YtmSong>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaylistSync {
    pub yt_playlist_id: String,
    pub transferred: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncData {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub matches: BTreeMap<String, CachedMatch>,
    #[serde(default)]
    pub playlists: BTreeMap<String, PlaylistSync>,
    /// Track keys already liked on YT Music.
    #[serde(default)]
    pub liked: BTreeSet<String>,
}

pub struct Store {
    path: PathBuf,
    pub data: SyncData,
}

impl Store {
    /// Load, or start empty. Only a missing file means "empty"; a file we
    /// cannot read or parse is first copied aside as `sync.json.bak-{unix secs}`
    /// (older backups are never overwritten).
    pub fn open(path: &Path) -> Self {
        let data = match std::fs::read_to_string(path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| {
                backup(path);
                SyncData::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SyncData::default(),
            Err(_) => {
                backup(path);
                SyncData::default()
            }
        };
        Self {
            path: path.to_path_buf(),
            data,
        }
    }

    /// Atomic save (write temp, flush it to disk, then rename).
    pub fn save(&self) -> AppResult<()> {
        use std::io::Write;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        {
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(&self.data)?)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn sync_info(&self, p: &Playlist) -> SyncInfo {
        match self.data.playlists.get(&p.id) {
            Some(s) => SyncInfo {
                previously_transferred: true,
                yt_playlist_id: Some(s.yt_playlist_id.clone()),
                new_tracks: p
                    .tracks
                    .iter()
                    .filter(|t| !s.transferred.contains(&track_key(t)))
                    .count() as u32,
            },
            None => SyncInfo {
                previously_transferred: false,
                yt_playlist_id: None,
                new_tracks: p.tracks.len() as u32,
            },
        }
    }
}

/// Copy an unusable store file to a new `{name}.bak-{unix secs}[-n]`; best effort.
fn backup(path: &Path) -> Option<PathBuf> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path.file_name()?.to_string_lossy().into_owned();
    let mut src = std::fs::File::open(path).ok()?;
    for n in 0..100u32 {
        let candidate = if n == 0 {
            format!("{name}.bak-{secs}")
        } else {
            format!("{name}.bak-{secs}-{n}")
        };
        let dest = path.with_file_name(candidate);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)
        {
            Ok(mut out) => {
                return std::io::copy(&mut src, &mut out).ok().map(|_| dest);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn t(title: &str) -> Track {
        Track {
            title: title.into(),
            artists: vec!["A".into()],
            album: None,
            duration_ms: None,
            isrc: None,
            uri: None,
        }
    }

    #[test]
    fn roundtrip_and_sync_info() {
        let dir = std::env::temp_dir().join(format!("nakil-store-{}", std::process::id()));
        let path = dir.join("sync.json");
        let mut s = Store::open(&path);
        let p = Playlist {
            id: "p1".into(),
            name: "P".into(),
            owner: None,
            tracks: vec![t("x"), t("y")],
        };
        assert_eq!(s.sync_info(&p).new_tracks, 2);
        s.data.playlists.insert(
            "p1".into(),
            PlaylistSync {
                yt_playlist_id: "PL1".into(),
                transferred: [track_key(&t("x"))].into_iter().collect(),
            },
        );
        s.save().unwrap();
        let s2 = Store::open(&path);
        let info = s2.sync_info(&p);
        assert!(info.previously_transferred);
        assert_eq!(info.new_tracks, 1);
        assert_eq!(info.yt_playlist_id.as_deref(), Some("PL1"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_file_is_backed_up() {
        let dir = std::env::temp_dir().join(format!("nakil-store-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sync.json");
        std::fs::write(&path, "{not json").unwrap();
        let s = Store::open(&path);
        assert!(s.data.matches.is_empty());
        // Twice in the same second: the first backup is kept, a second one is added.
        std::fs::write(&path, "{still not json").unwrap();
        let _ = Store::open(&path);
        let mut baks: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with("sync.json.bak-"))
            .collect();
        baks.sort();
        assert_eq!(baks.len(), 2, "{baks:?}");
        let contents: Vec<String> = baks
            .iter()
            .map(|b| std::fs::read_to_string(dir.join(b)).unwrap())
            .collect();
        assert!(contents.contains(&"{not json".to_string()));
        assert!(contents.contains(&"{still not json".to_string()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_file_is_empty_without_backup() {
        let dir = std::env::temp_dir().join(format!("nakil-store-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::open(&dir.join("sync.json"));
        assert!(s.data.matches.is_empty());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unreadable_file_is_backed_up() {
        // Not UTF-8: a read error other than NotFound.
        let dir =
            std::env::temp_dir().join(format!("nakil-store-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sync.json");
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x7b]).unwrap();
        let s = Store::open(&path);
        assert!(s.data.playlists.is_empty());
        let baks = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with("sync.json.bak-"))
            .count();
        assert_eq!(baks, 1);
        s.save().unwrap();
        assert!(!dir.join("sync.json.tmp").exists());
        assert!(serde_json::from_str::<SyncData>(&std::fs::read_to_string(&path).unwrap()).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }
}
