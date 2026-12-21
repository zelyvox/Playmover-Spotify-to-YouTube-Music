//! YouTube Music InnerTube client: search, account check, playlist create,
//! add items, like. Our own retry/backoff and batching on top of the raw calls.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde_json::{Value, json};

use super::auth::{BrowserAuth, anonymous_headers, request_headers};
use crate::error::{AppError, AppResult};
use crate::model::{OwnPlaylist, Privacy, YtmAccount, YtmAlbum, YtmSong};

const BASE: &str = "https://music.youtube.com/youtubei/v1/";
/// Songs filter, no scope, spelling correction on.
const SONGS_PARAMS: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
/// Search filter: albums only.
const ALBUMS_PARAMS: &str = "EgWKAQIYAWoMEA4QChADEAQQCRAF";
/// Items per `browse/edit_playlist` call. The endpoint has no documented
/// limit; small batches keep a failure cheap to retry.
pub const ADD_BATCH: usize = 50;
const MAX_TRIES: u32 = 5;
/// Hard stop for one paged listing.
const MAX_PAGES: usize = 300;
/// Largest response body any request may read (16 MiB).
pub(crate) const MAX_BODY: usize = 16 * 1024 * 1024;

/// Accumulates body chunks and fails once the total passes `max`.
fn push_capped(buf: &mut Vec<u8>, chunk: &[u8], max: usize) -> AppResult<()> {
    if buf.len().saturating_add(chunk.len()) > max {
        return Err(AppError::Parse("response too large".into()));
    }
    buf.extend_from_slice(chunk);
    Ok(())
}

/// Reads a response body, refusing anything larger than `max` bytes.
pub(crate) async fn read_capped(mut resp: reqwest::Response, max: usize) -> AppResult<Vec<u8>> {
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(AppError::Parse("response too large".into()));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        push_capped(&mut buf, &chunk, max)?;
    }
    Ok(buf)
}

/// When a failed call may be sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retry {
    /// Repeating is harmless: retry on network errors, 429 and 5xx.
    Safe,
    /// Must not run twice (creates something): retry only when the request
    /// surely did no work — it never left (connect error) or the server
    /// refused it up front (429). Never on timeouts or 5xx.
    CreateOnce,
}

impl Retry {
    fn on_status(self, status: u16) -> bool {
        match self {
            Retry::Safe => status == 429 || (500..600).contains(&status),
            Retry::CreateOnce => status == 429,
        }
    }
    fn on_error(self, e: &reqwest::Error) -> bool {
        match self {
            Retry::Safe => true,
            Retry::CreateOnce => e.is_connect(),
        }
    }
}

#[derive(Clone)]
pub struct YtmClient {
    http: reqwest::Client,
    auth: Option<BrowserAuth>,
    hl: String,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The error for a non-2xx status other than 401/403. A 4xx is about this one
/// request (a removed video, say), not about the connection: `Rejected`.
fn status_error(endpoint: &str, code: u16) -> AppError {
    match code {
        429 => AppError::RateLimited(format!(
            "YouTube Music is limiting requests ({endpoint}: HTTP 429). Wait a while, then retry."
        )),
        400..=499 => AppError::Rejected(format!("YouTube Music {endpoint}: HTTP {code}")),
        _ => AppError::Network(format!("YouTube Music {endpoint}: HTTP {code}")),
    }
}

/// `1.YYYYMMDD.01.00` for today's UTC date, as the web client sends.
fn client_version() -> String {
    format!("1.{}.01.00", chrono::Utc::now().format("%Y%m%d"))
}

impl YtmClient {
    pub fn new(http: reqwest::Client, auth: Option<BrowserAuth>) -> Self {
        Self {
            http,
            auth,
            hl: "en".into(),
        }
    }

    pub fn has_auth(&self) -> bool {
        self.auth.is_some()
    }

    fn context(&self) -> Value {
        json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": client_version(), "hl": self.hl }, "user": {} })
    }

    /// POST an InnerTube endpoint; `retry` says which failures are sent again.
    /// A 429 that outlasts every retry is `RateLimited`.
    async fn post(
        &self,
        endpoint: &str,
        mut body: Value,
        need_auth: bool,
        retry: Retry,
    ) -> AppResult<Value> {
        if need_auth && self.auth.is_none() {
            return Err(AppError::Auth("not signed in to YouTube Music".into()));
        }
        body["context"] = self.context();
        let url = format!("{BASE}{endpoint}?alt=json&prettyPrint=false");
        let mut delay = Duration::from_millis(800);
        let mut last = AppError::Network(format!("{endpoint}: no attempt made"));
        for attempt in 1..=MAX_TRIES {
            let headers = match &self.auth {
                Some(a) => request_headers(a, now_secs())?,
                None => anonymous_headers(),
            };
            let sent = self
                .http
                .post(&url)
                .headers(headers)
                .json(&body)
                .send()
                .await;
            match sent {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        match read_capped(resp, MAX_BODY).await {
                            Ok(bytes) => return Ok(serde_json::from_slice::<Value>(&bytes)?),
                            // The connection dropped halfway through the reply.
                            Err(e @ AppError::Network(_)) if retry == Retry::Safe => {
                                last = e;
                                if attempt < MAX_TRIES {
                                    tokio::time::sleep(delay).await;
                                    delay = (delay * 2).min(Duration::from_secs(30));
                                }
                                continue;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    if status.as_u16() == 401 || status.as_u16() == 403 {
                        return Err(AppError::Auth(
                            "YouTube Music rejected the session (signed out or expired). Sign in again.".into(),
                        ));
                    }
                    let code = status.as_u16();
                    last = status_error(endpoint, code);
                    if !retry.on_status(code) {
                        return Err(last);
                    }
                    if let Some(s) = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                    {
                        delay = Duration::from_secs(s.min(60));
                    }
                }
                Err(e) => {
                    let again = retry.on_error(&e);
                    last = e.into();
                    if !again {
                        return Err(last);
                    }
                }
            }
            if attempt < MAX_TRIES {
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(30));
            }
        }
        Err(last)
    }

    /// Song results for a query (works without sign-in).
    pub async fn search_songs(&self, query: &str) -> AppResult<Vec<YtmSong>> {
        let body = json!({ "query": query, "params": SONGS_PARAMS });
        let resp = self.post("search", body, false, Retry::Safe).await?;
        Ok(parse_search(&resp))
    }

    /// Who is signed in. Errors with `Auth` when the session is not valid.
    pub async fn account(&self) -> AppResult<YtmAccount> {
        let resp = self
            .post("account/account_menu", json!({}), true, Retry::Safe)
            .await?;
        parse_account(&resp).ok_or_else(|| {
            AppError::Auth(
                "YouTube Music did not accept this login (no account in response)".into(),
            )
        })
    }

    pub async fn create_playlist(
        &self,
        title: &str,
        description: &str,
        privacy: Privacy,
    ) -> AppResult<String> {
        let title: String = title.replace(['<', '>'], "").chars().take(150).collect();
        let description: String = description
            .replace(['<', '>'], "")
            .chars()
            .take(5000)
            .collect();
        let privacy = match privacy {
            Privacy::Private => "PRIVATE",
            Privacy::Unlisted => "UNLISTED",
            Privacy::Public => "PUBLIC",
        };
        let body = json!({ "title": title, "description": description, "privacyStatus": privacy });
        let resp = self
            .post("playlist/create", body, true, Retry::CreateOnce)
            .await?;
        match resp.get("playlistId").and_then(Value::as_str) {
            Some(id) => Ok(id.to_string()),
            None if is_gated(&resp) => Err(AppError::Auth(
                "YouTube Music asked for an extra confirmation before creating playlists. Open music.youtube.com once, then retry.".into(),
            )),
            None => Err(AppError::Parse("playlist/create returned no playlistId".into())),
        }
    }

    /// Playlists the user owns (saved ones of other people are left out).
    pub async fn own_playlists(&self) -> AppResult<Vec<OwnPlaylist>> {
        let mut page = self
            .post("browse", json!({ "browseId": "FEmusic_liked_playlists" }), true, Retry::Safe)
            .await?;
        let mut out = Vec::new();
        for _ in 0..MAX_PAGES {
            let grid = find_key(&page, "gridRenderer")
                .or_else(|| find_key(&page, "gridContinuation"))
                .ok_or_else(|| AppError::Parse("unexpected playlist list from YouTube Music".into()))?;
            let items = grid.get("items").and_then(Value::as_array);
            out.extend(items.into_iter().flatten().filter_map(parse_own_playlist));
            let Some(token) = next_token(grid, items) else {
                return Ok(out);
            };
            page = self
                .post("browse", json!({ "continuation": token }), true, Retry::Safe)
                .await?;
        }
        Err(AppError::Parse("the playlist list is too long".into()))
    }

    /// Every song in a playlist, as listed there (duration and album left out).
    pub async fn playlist_songs(&self, playlist_id: &str) -> AppResult<Vec<YtmSong>> {
        let id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let first = self
            .post("browse", json!({ "browseId": format!("VL{id}") }), true, Retry::Safe)
            .await?;
        // A deleted playlist answers 200 without a header.
        if find_key(&first, "musicResponsiveHeaderRenderer").is_none() {
            return Err(AppError::Rejected("the playlist was not found on YouTube Music".into()));
        }
        let mut out = Vec::new();
        // No shelf: an empty playlist.
        let Some(shelf) = find_key(&first, "musicPlaylistShelfRenderer") else {
            return Ok(out);
        };
        let items = shelf.get("contents").and_then(Value::as_array);
        out.extend(items.into_iter().flatten().filter_map(parse_listed_song));
        let mut token = next_token(shelf, items);
        for _ in 0..MAX_PAGES {
            let Some(t) = token else { return Ok(out) };
            let page = self
                .post("browse", json!({ "continuation": t }), true, Retry::Safe)
                .await?;
            let cont = find_key(&page, "musicPlaylistShelfContinuation");
            let items = cont
                .and_then(|c| c.get("contents"))
                .or_else(|| find_key(&page, "continuationItems"))
                .and_then(Value::as_array)
                .ok_or_else(|| AppError::Parse("unexpected playlist page from YouTube Music".into()))?;
            out.extend(items.iter().filter_map(parse_listed_song));
            token = next_token(cont.unwrap_or(&Value::Null), Some(items));
        }
        Err(AppError::Parse("the playlist is too long".into()))
    }

    /// Add one batch (≤ ADD_BATCH). `DEDUPE_OPTION_SKIP` skips the server's
    /// duplicate check, so a song already in the playlist is added again:
    /// callers send only what is not there yet.
    pub async fn add_batch(&self, playlist_id: &str, video_ids: &[String]) -> AppResult<()> {
        let pid = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let actions: Vec<Value> = video_ids
            .iter()
            .map(|v| json!({ "action": "ACTION_ADD_VIDEO", "addedVideoId": v, "dedupeOption": "DEDUPE_OPTION_SKIP" }))
            .collect();
        let resp = self
            .post(
                "browse/edit_playlist",
                json!({ "playlistId": pid, "actions": actions }),
                true,
                Retry::Safe,
            )
            .await?;
        let status = resp.get("status").and_then(Value::as_str).unwrap_or("");
        if status.contains("SUCCEEDED") {
            Ok(())
        } else if is_gated(&resp) {
            Err(AppError::Auth("YouTube Music asked for an extra confirmation. Open music.youtube.com once, then retry.".into()))
        } else {
            Err(AppError::Rejected(format!(
                "adding to playlist failed ({})",
                if status.is_empty() {
                    "no status"
                } else {
                    status
                }
            )))
        }
    }

    pub async fn search_albums(&self, query: &str) -> AppResult<Vec<YtmAlbum>> {
        let body = json!({ "query": query, "params": ALBUMS_PARAMS });
        let resp = self.post("search", body, false, Retry::Safe).await?;
        Ok(parse_album_search(&resp))
    }

    /// "Save album to library": the like endpoint on the album's playlist.
    pub async fn save_album(&self, playlist_id: &str) -> AppResult<()> {
        self.post(
            "like/like",
            json!({ "target": { "playlistId": playlist_id } }),
            true,
            Retry::Safe,
        )
        .await
        .map(|_| ())
    }

    pub async fn like(&self, video_id: &str) -> AppResult<()> {
        self.post(
            "like/like",
            json!({ "target": { "videoId": video_id } }),
            true,
            Retry::Safe,
        )
        .await
        .map(|_| ())
    }
}

/// HTTP 200 "the action was not performed, confirm first" reply.
fn is_gated(v: &Value) -> bool {
    v.pointer("/actions/0/showEngagementPanelEndpoint")
        .is_some()
}

/// The first value under `key`, anywhere in the reply.
fn find_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o
            .get(key)
            .or_else(|| o.values().find_map(|c| find_key(c, key))),
        Value::Array(a) => a.iter().find_map(|c| find_key(c, key)),
        _ => None,
    }
}

/// Where the next page of a listing starts: on the list itself, or in a
/// marker after its last item.
fn next_token(list: &Value, items: Option<&Vec<Value>>) -> Option<String> {
    list.pointer("/continuations/0/nextContinuationData/continuation")
        .or_else(|| {
            let marker = items?.last()?.get("continuationItemRenderer")?;
            find_key(marker, "token")
        })
        .and_then(Value::as_str)
        .map(String::from)
}

/// One tile of the library's playlists; only the user's own can be deleted.
fn parse_own_playlist(item: &Value) -> Option<OwnPlaylist> {
    let r = item.get("musicTwoRowItemRenderer")?;
    find_key(r, "deletePlaylistEndpoint")?;
    let id = r
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)?
        .strip_prefix("VL")?;
    let name: String = text_runs(r.get("title")?)
        .iter()
        .filter_map(|x| x.get("text").and_then(Value::as_str))
        .collect();
    // "Owner • 12 tracks": the count is in the last run.
    let tracks = r
        .get("subtitle")
        .map(text_runs)
        .filter(|runs| runs.len() > 1)
        .and_then(|runs| runs.last()?.get("text")?.as_str())
        .and_then(|s| {
            let n = s.split_whitespace().next()?.replace([',', '.'], "");
            n.parse().ok()
        });
    Some(OwnPlaylist {
        id: id.to_string(),
        name,
        tracks,
    })
}

/// One row of a playlist page (greyed-out ones included: they are in it).
fn parse_listed_song(item: &Value) -> Option<YtmSong> {
    let r = item.get("musicResponsiveListItemRenderer")?;
    let video_id = r
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)?;
    let col = |i: usize| -> String {
        r.pointer(&format!(
            "/flexColumns/{i}/musicResponsiveListItemFlexColumnRenderer/text"
        ))
        .map(text_runs)
        .unwrap_or_default()
        .iter()
        .filter_map(|x| x.get("text").and_then(Value::as_str))
        .collect()
    };
    Some(YtmSong {
        video_id: video_id.to_string(),
        title: col(0),
        artists: vec![col(1)],
        album: None,
        duration_ms: None,
    })
}

fn text_runs(v: &Value) -> Vec<&Value> {
    v.get("runs")
        .and_then(Value::as_array)
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn parse_account(v: &Value) -> Option<YtmAccount> {
    let header = v.pointer(
        "/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer",
    )?;
    let name = header
        .pointer("/accountName/runs/0/text")
        .and_then(Value::as_str)
        .map(String::from);
    let handle = header
        .pointer("/channelHandle/runs/0/text")
        .and_then(Value::as_str)
        .map(String::from);
    if name.is_none() && handle.is_none() {
        return None;
    }
    Some(YtmAccount { name, handle })
}

/// Walk every music shelf in a filtered search response.
pub fn parse_search(v: &Value) -> Vec<YtmSong> {
    let mut out = Vec::new();
    let Some(tabs) = v
        .pointer("/contents/tabbedSearchResultsRenderer/tabs")
        .and_then(Value::as_array)
    else {
        return out;
    };
    for tab in tabs {
        let Some(sections) = tab
            .pointer("/tabRenderer/content/sectionListRenderer/contents")
            .and_then(Value::as_array)
        else {
            continue;
        };
        for section in sections {
            let Some(items) = section
                .pointer("/musicShelfRenderer/contents")
                .and_then(Value::as_array)
            else {
                continue;
            };
            for item in items {
                if let Some(r) = item.get("musicResponsiveListItemRenderer")
                    && let Some(song) = parse_song(r)
                {
                    out.push(song);
                }
            }
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

/// Album results of a filtered (albums) search.
pub fn parse_album_search(v: &Value) -> Vec<YtmAlbum> {
    let mut out = Vec::new();
    let sections = v
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);
    for section in sections.into_iter().flatten() {
        let items = section
            .pointer("/musicShelfRenderer/contents")
            .and_then(Value::as_array);
        for item in items.into_iter().flatten() {
            if let Some(a) = item
                .get("musicResponsiveListItemRenderer")
                .and_then(parse_album)
            {
                out.push(a);
            }
        }
    }
    out
}

/// One album row: title, artists (artist-page runs), year, the `MPRE` browse
/// id and the `OLAK5uy_` playlist id that saving to the library needs.
pub fn parse_album(r: &Value) -> Option<YtmAlbum> {
    let browse_id = r
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("MPRE"))?
        .to_string();
    let playlist_id = r
        .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with("OLAK"))?
        .to_string();
    let col = |i: usize| {
        r.pointer(&format!(
            "/flexColumns/{i}/musicResponsiveListItemFlexColumnRenderer/text"
        ))
    };
    let title = col(0)
        .and_then(|t| t.pointer("/runs/0/text"))
        .and_then(Value::as_str)?
        .trim()
        .to_string();
    let mut artists = Vec::new();
    let mut year = None;
    for run in col(1).map(text_runs).unwrap_or_default() {
        let Some(text) = run.get("text").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        let is_artist = run
            .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
            .and_then(Value::as_str)
            == Some("MUSIC_PAGE_TYPE_ARTIST");
        if is_artist {
            artists.push(text.to_string());
        } else if text.len() == 4 && text.chars().all(|c| c.is_ascii_digit()) {
            year = Some(text.to_string());
        }
    }
    Some(YtmAlbum {
        browse_id,
        playlist_id,
        title,
        artists,
        year,
    })
}

fn duration_re() -> &'static Regex {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(\d+:)*\d+:\d+$").expect("valid regex"))
}

fn parse_duration_ms(s: &str) -> Option<u64> {
    let mut secs = 0u64;
    for part in s.split(':') {
        secs = secs * 60 + part.parse::<u64>().ok()?;
    }
    Some(secs * 1000)
}

/// One `musicResponsiveListItemRenderer` → song, or None if it is not playable.
pub fn parse_song(r: &Value) -> Option<YtmSong> {
    if r.get("musicItemRendererDisplayPolicy")
        .and_then(Value::as_str)
        == Some("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT")
    {
        return None;
    }
    let video_id = r
        .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
        .or_else(|| r.pointer("/playlistItemData/videoId"))
        .and_then(Value::as_str)?
        .to_string();
    let col = |i: usize| {
        r.pointer(&format!(
            "/flexColumns/{i}/musicResponsiveListItemFlexColumnRenderer/text"
        ))
    };
    let title = col(0)
        .and_then(|t| t.pointer("/runs/0/text"))
        .and_then(Value::as_str)?
        .to_string();

    let mut runs: Vec<&Value> = col(1).map(text_runs).unwrap_or_default();
    if let Some(extra) = col(2) {
        let more = text_runs(extra);
        if !more.is_empty() {
            runs.push(&Value::Null); // separator slot, keeps content runs on even indexes
            runs.extend(more);
        }
    }

    let mut artists = Vec::new();
    let mut album = None;
    let mut duration_ms = None;
    for (i, run) in runs.iter().enumerate() {
        if i % 2 == 1 {
            continue;
        }
        let Some(text) = run.get("text").and_then(Value::as_str) else {
            continue;
        };
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let browse_id = run
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str);
        match browse_id {
            Some(id) if id.starts_with("MPRE") || id.contains("release_detail") => {
                album = Some(text.to_string())
            }
            Some(_) => artists.push(text.to_string()),
            None => {
                if duration_re().is_match(text) {
                    duration_ms = parse_duration_ms(text);
                } else if i == 0 && matches!(text, "Song" | "Video" | "Şarkı") {
                    // result-type label
                } else if text.chars().all(|c| c.is_ascii_digit()) && text.len() == 4 {
                    // year
                } else if text.ends_with("views")
                    || text.ends_with("plays")
                    || text.ends_with("görüntüleme")
                {
                    // counters
                } else {
                    artists.push(text.to_string());
                }
            }
        }
    }
    Some(YtmSong {
        video_id,
        title,
        artists,
        album,
        duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_playlists_only() {
        let tile = |id: &str, own: bool| {
            json!({ "musicTwoRowItemRenderer": {
                "title": { "runs": [ run("Yol") ] },
                "subtitle": { "runs": [ run("Ben"), run(" • "), run("1,234 tracks") ] },
                "navigationEndpoint": { "browseEndpoint": { "browseId": id } },
                "menu": if own { json!([{ "deletePlaylistEndpoint": {} }]) } else { json!([]) },
            } })
        };
        let p = parse_own_playlist(&tile("VLPL1", true)).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.tracks), ("PL1", "Yol", Some(1234)));
        assert_eq!(parse_own_playlist(&tile("VLPL1", false)), None);
    }

    #[test]
    fn listed_songs_and_next_page() {
        let mut row = item("ignored", "Şarkı", vec![run("A"), run(" & "), run("B")]);
        row["musicResponsiveListItemRenderer"]["playlistItemData"] = json!({ "videoId": "v1" });
        let s = parse_listed_song(&row).unwrap();
        assert_eq!((s.video_id.as_str(), s.title.as_str()), ("v1", "Şarkı"));
        assert_eq!(s.artists, ["A & B"]);

        let marker = json!({ "continuationItemRenderer": { "continuationEndpoint": {
            "continuationCommand": { "token": "T2" } } } });
        assert_eq!(next_token(&Value::Null, Some(&vec![row.clone(), marker])).as_deref(), Some("T2"));
        assert_eq!(next_token(&Value::Null, Some(&vec![row])), None);
        let old = json!({ "continuations": [{ "nextContinuationData": { "continuation": "T1" } }] });
        assert_eq!(next_token(&old, None).as_deref(), Some("T1"));
    }

    /// Reads the signed-in account's own playlists; prints counts only.
    #[tokio::test]
    #[ignore]
    async fn account_own_playlists() {
        let raw = crate::secrets::get_large("ytm.auth").unwrap().expect("not signed in");
        let c = YtmClient::new(reqwest::Client::new(), Some(serde_json::from_str(&raw).unwrap()));
        let all = c.own_playlists().await.unwrap();
        println!("{} playlists, {} with a count", all.len(), all.iter().filter(|p| p.tracks.is_some()).count());
        let big = all.iter().max_by_key(|p| p.tracks).unwrap();
        let songs = c.playlist_songs(&big.id).await.unwrap();
        println!("largest: says {:?}, read {}", big.tracks, songs.len());
        assert_eq!(big.tracks, Some(songs.len() as u32));
    }

    #[test]
    fn client_errors_are_rejections() {
        assert!(matches!(status_error("like/like", 400), AppError::Rejected(_)));
        assert!(matches!(status_error("like/like", 404), AppError::Rejected(_)));
        assert!(matches!(status_error("like/like", 429), AppError::RateLimited(_)));
        assert!(matches!(status_error("like/like", 503), AppError::Network(_)));
    }

    #[test]
    fn push_capped_under_limit() {
        let mut buf = Vec::new();
        push_capped(&mut buf, b"abcd", 8).unwrap();
        push_capped(&mut buf, b"efgh", 8).unwrap();
        assert_eq!(buf, b"abcdefgh");
    }

    #[test]
    fn push_capped_over_limit() {
        let mut buf = Vec::new();
        push_capped(&mut buf, b"abcd", 8).unwrap();
        let err = push_capped(&mut buf, b"efghi", 8).unwrap_err();
        assert!(matches!(err, AppError::Parse(m) if m == "response too large"));
        assert_eq!(buf, b"abcd");
    }

    fn run(text: &str) -> Value {
        json!({ "text": text })
    }
    fn link(text: &str, id: &str) -> Value {
        json!({ "text": text, "navigationEndpoint": { "browseEndpoint": { "browseId": id } } })
    }
    fn item(vid: &str, title: &str, runs: Vec<Value>) -> Value {
        json!({ "musicResponsiveListItemRenderer": {
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                "playNavigationEndpoint": { "watchEndpoint": { "videoId": vid } } } } } },
            "flexColumns": [
                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [ run(title) ] } } },
                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } }
            ]
        }})
    }
    fn response(items: Vec<Value>) -> Value {
        json!({ "contents": { "tabbedSearchResultsRenderer": { "tabs": [ { "tabRenderer": { "content": {
            "sectionListRenderer": { "contents": [ { "musicShelfRenderer": { "contents": items } } ] } } } } ] } } })
    }

    #[test]
    fn parses_song_runs() {
        let r = response(vec![item(
            "abc123",
            "Gülümse",
            vec![
                link("Sezen Aksu", "UC1"),
                run(" • "),
                link("Gülümse", "MPREb_x"),
                run(" • "),
                run("4:05"),
            ],
        )]);
        let s = parse_search(&r);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].video_id, "abc123");
        assert_eq!(s[0].artists, vec!["Sezen Aksu"]);
        assert_eq!(s[0].album.as_deref(), Some("Gülümse"));
        assert_eq!(s[0].duration_ms, Some(245_000));
    }

    #[test]
    fn skips_type_label_and_keeps_multiple_artists() {
        let r = response(vec![item(
            "v1",
            "Song A",
            vec![
                run("Song"),
                run(" • "),
                link("A", "UC1"),
                run(" & "),
                link("B", "UC2"),
                run(" • "),
                run("1:02:03"),
            ],
        )]);
        let s = parse_search(&r);
        assert_eq!(s[0].artists, vec!["A", "B"]);
        assert_eq!(s[0].duration_ms, Some(3_723_000));
    }

    #[test]
    fn greyed_out_is_dropped_and_empty_is_empty() {
        let mut it = item("v", "t", vec![]);
        it["musicResponsiveListItemRenderer"]["musicItemRendererDisplayPolicy"] =
            json!("MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT");
        assert!(parse_search(&response(vec![it])).is_empty());
        assert!(parse_search(&json!({})).is_empty());
    }

    #[test]
    fn account_header() {
        let v = json!({ "actions": [ { "openPopupAction": { "popup": { "multiPageMenuRenderer": { "header": {
            "activeAccountHeaderRenderer": { "accountName": { "runs": [ { "text": "Ada" } ] },
                                              "channelHandle": { "runs": [ { "text": "@ada" } ] } } } } } } } ] });
        let a = parse_account(&v).unwrap();
        assert_eq!(a.name.as_deref(), Some("Ada"));
        assert!(parse_account(&json!({})).is_none());
    }

    #[test]
    fn gated_reply() {
        assert!(is_gated(
            &json!({ "actions": [ { "showEngagementPanelEndpoint": {} } ] })
        ));
        assert!(!is_gated(&json!({ "playlistId": "x" })));
    }

    #[test]
    fn retry_policy_by_status() {
        for s in [429, 500, 502, 503] {
            assert!(Retry::Safe.on_status(s), "{s}");
        }
        assert!(Retry::CreateOnce.on_status(429));
        for s in [500, 502, 503, 504] {
            assert!(!Retry::CreateOnce.on_status(s), "{s}");
        }
        for s in [400, 404, 409] {
            assert!(
                !Retry::Safe.on_status(s) && !Retry::CreateOnce.on_status(s),
                "{s}"
            );
        }
    }

    /// Local sockets only: a refused connection may be retried by CreateOnce,
    /// a timeout after the request went out may not.
    #[tokio::test]
    async fn retry_policy_by_error() {
        // Bind then drop to get a port nobody listens on. (Windows takes ~2 s to refuse.)
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let patient = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap();
        let refused = patient
            .post(format!("http://127.0.0.1:{port}/"))
            .send()
            .await
            .unwrap_err();
        assert!(refused.is_connect(), "{refused:?}");
        assert!(Retry::CreateOnce.on_error(&refused) && Retry::Safe.on_error(&refused));

        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = silent.local_addr().unwrap();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        let hold = tokio::spawn(async move {
            let (_sock, _) = silent.accept().await.unwrap();
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let timed_out = http
            .post(format!("http://{addr}/"))
            .body("x")
            .send()
            .await
            .unwrap_err();
        assert!(timed_out.is_timeout() && !timed_out.is_connect());
        assert!(!Retry::CreateOnce.on_error(&timed_out));
        assert!(Retry::Safe.on_error(&timed_out));
        hold.abort();
    }

    /// Live, read-only, no login: `cargo test -- --ignored live_album_search`.
    #[tokio::test]
    #[ignore]
    async fn live_album_search() {
        let c = YtmClient::new(reqwest::Client::new(), None);
        let found = c.search_albums("Karma Tarkan").await.unwrap();
        println!("{found:#?}");
        let a = crate::model::Album {
            title: "Karma (Deluxe Edition)".into(),
            artists: vec!["Tarkan".into()],
            uri: None,
        };
        let (best, score) = crate::matcher::pick_album(&a, &found).expect("Karma found");
        assert!(best.playlist_id.starts_with("OLAK") && best.browse_id.starts_with("MPRE"));
        assert!(score > 0.9, "{score}");
    }

    /// Live, read-only, no login: `cargo test -- --ignored live_search`.
    #[tokio::test]
    #[ignore]
    async fn live_search() {
        let c = YtmClient::new(reqwest::Client::new(), None);
        let s = c.search_songs("Sezen Aksu Gülümse").await.unwrap();
        println!("{s:#?}");
        assert!(!s.is_empty());
        assert!(
            s.iter()
                .any(|x| x.artists.iter().any(|a| a.contains("Sezen")))
        );
    }
}

