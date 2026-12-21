//! Shared types: the contract between the Rust core and the UI.
//! No logic here. Field names cross the bridge in camelCase.

use serde::{Deserialize, Serialize};

/// One song as read from a Spotify source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub isrc: Option<String>,
    /// `spotify:track:...` when known.
    pub uri: Option<String>,
}

/// A saved ("liked") album from a Spotify source.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub title: String,
    pub artists: Vec<String>,
    /// `spotify:album:...` when known.
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    /// Stable id inside this library (Spotify id when known, else a slug).
    pub id: String,
    pub name: String,
    pub owner: Option<String>,
    pub tracks: Vec<Track>,
    /// Cover image URL on a Spotify image host, when the source gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub liked: Vec<Track>,
    pub playlists: Vec<Playlist>,
    /// Saved albums.
    #[serde(default)]
    pub albums: Vec<Album>,
    /// Entries skipped while reading (local files, podcast episodes, broken rows).
    pub skipped: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyApiStatus {
    pub logged_in: bool,
    pub client_id: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YtmAccount {
    pub name: Option<String>,
    pub handle: Option<String>,
}

/// An album result from YouTube Music search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YtmAlbum {
    /// `MPREb_...`
    pub browse_id: String,
    /// `OLAK5uy_...`: what "save album to library" acts on.
    pub playlist_id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub year: Option<String>,
}

/// A song result from YouTube Music search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YtmSong {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    Matched,
    Uncertain,
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchResult {
    /// Stable key of the source track (smart sync / manual choices use it).
    pub key: String,
    pub source: Track,
    pub best: Option<YtmSong>,
    /// 0.0 ..= 1.0
    pub confidence: f32,
    pub status: MatchStatus,
    /// Other candidates, best first (at most 4).
    pub alternatives: Vec<YtmSong>,
    /// Came from the smart-sync cache instead of a new search.
    #[serde(default)]
    pub cached: bool,
    /// The user picked (or skipped) this one by hand.
    #[serde(default)]
    pub manual: bool,
    /// The search itself failed (network, rate limit): not "not found", the
    /// track can be searched again.
    #[serde(default)]
    pub search_failed: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlanKind {
    Playlist,
    Liked,
    /// Saved albums: each is found on YT Music and saved to the library.
    Albums,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Privacy {
    Private,
    Unlisted,
    Public,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub kind: PlanKind,
    pub name: String,
    pub description: Option<String>,
    pub privacy: Privacy,
    /// In order; duplicates are skipped.
    pub video_ids: Vec<String>,
    /// `MatchResult.key` for each entry of `video_ids` (same length), for smart sync.
    #[serde(default)]
    pub track_keys: Vec<String>,
    /// Source playlist id (`Playlist.id`); None for liked songs / virtual lists.
    #[serde(default)]
    pub source_id: Option<String>,
    /// Smart sync: append only tracks not transferred before, into the earlier YT playlist.
    #[serde(default)]
    pub only_new: bool,
    /// An existing playlist of the user to add to instead of creating one;
    /// songs already in it are not added again.
    #[serde(default)]
    pub target_id: Option<String>,
    /// `PlanKind::Albums` only: the albums to save.
    #[serde(default)]
    pub albums: Vec<Album>,
}

/// A playlist the signed-in user owns on YouTube Music.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OwnPlaylist {
    pub id: String,
    pub name: String,
    /// Number of songs, when the page says.
    pub tracks: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferPlan {
    pub items: Vec<PlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemReport {
    pub kind: PlanKind,
    pub name: String,
    pub playlist_id: Option<String>,
    pub added: u32,
    pub failed: u32,
    pub error: Option<String>,
    /// `PlanKind::Albums` only: albums not found on YT Music.
    #[serde(default)]
    pub missing_albums: Vec<Album>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferReport {
    pub items: Vec<ItemReport>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchProgress {
    pub job_id: String,
    pub done: u32,
    pub total: u32,
    /// Position in the `tracks` the job was started with.
    pub index: u32,
    pub result: MatchResult,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub job_id: String,
    /// Position in `TransferPlan.items` (names are not unique).
    pub index: u32,
    pub item: String,
    pub done: u32,
    pub total: u32,
    pub message: String,
}

/// Result of reading a public playlist link.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlaylist {
    pub playlist: Playlist,
    /// True when the page returned fewer tracks than the playlist has (embed cap: 100).
    pub truncated: bool,
    pub total: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopTrack {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub uri: Option<String>,
    pub minutes: f64,
    pub plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopArtist {
    pub name: String,
    pub minutes: f64,
    pub plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthMinutes {
    /// "YYYY-MM"
    pub month: String,
    pub minutes: f64,
}

/// Built from the data export's streaming history (music only, no podcasts).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningReport {
    pub total_minutes: f64,
    pub total_plays: u32,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    /// Up to 100, by minutes.
    pub top_tracks: Vec<TopTrack>,
    /// Up to 50, by minutes.
    pub top_artists: Vec<TopArtist>,
    /// Minutes per hour of day 0..24, in the computer's time zone.
    pub by_hour: Vec<f64>,
    /// Minutes per weekday, Monday first.
    pub by_weekday: Vec<f64>,
    pub by_month: Vec<MonthMinutes>,
}

/// What a data export contained.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportData {
    pub library: Library,
    /// None when the export has no streaming history files.
    pub report: Option<ListeningReport>,
}

/// Smart sync state for one source playlist.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncInfo {
    pub previously_transferred: bool,
    pub yt_playlist_id: Option<String>,
    pub new_tracks: u32,
}

/// One row of the missing report.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingRow {
    pub title: String,
    pub artists: Vec<String>,
    pub playlist: String,
    /// "not_found" | "skipped" | "failed"
    pub reason: String,
}
