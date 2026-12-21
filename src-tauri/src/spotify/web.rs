//! "Sign in with Spotify": the web player in an app window (prototype).
//!
//! A separate app window shows open.spotify.com with its own WebView2 profile
//! (`spotify-webview` in the app's local data folder). The user signs in
//! there normally. The web player then mints its own access token (it does
//! the TOTP dance itself, so we never copy Spotify's rotating secret); a
//! start-up script in that window keeps the token it sees, and we read it
//! with `eval_with_callback`.
//!
//! api.spotify.com refuses that token outright (every call 429, tested
//! 2026-12-21), so the library is read the way the web player reads it: its
//! GraphQL endpoint (`pathfinder`) with persisted queries. The query hashes
//! and the player's request headers are learnt from the same window at
//! sign-in (it is sent to the liked-songs page and to one playlist), never
//! hard-coded. Everything stays in memory; when the token runs out the same
//! profile is opened in a hidden window for a fresh one.
//! We never read cookies, and never from the user's own browsers.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rand::RngExt;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::error::{AppError, AppResult};
use crate::model::{Album, Library, Playlist, Track};
use crate::ytmusic::client::{MAX_BODY, read_capped};
use crate::ytmusic::google_domains::REGIONAL_SIGN_IN;
use crate::ytmusic::login::webview_user_agent;

pub const LOGIN_LABEL: &str = "spotify-login";
const HIDDEN_PREFIX: &str = "spotify-refresh";
const START: &str = "https://open.spotify.com/";
const PATHFINDER: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const POLL: Duration = Duration::from_millis(1500);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// How long one page of the player may take to show the query we wait for.
const LEARN_TIMEOUT: Duration = Duration::from_secs(12);
/// How long a hidden window may take to mint a fresh token.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(25);
const STALE_WAIT: Duration = Duration::from_secs(2);
/// One call at a time, a short pause between calls, Retry-After honoured.
const PACE: Duration = Duration::from_millis(200);
const MAX_RETRIES: u32 = 6;
/// Dropped connections forgiven per query: one hiccup must not lose a list.
const MAX_NET_RETRIES: u32 = 3;
/// Renew a token that has less than this left before using it.
const EXPIRY_MARGIN_MS: u64 = 60_000;
const PAGE: u64 = 50;
const PLAYLIST_PAGE: u64 = 100;
/// Hard stop for one list, whatever total Spotify reports.
const MAX_PAGES: u32 = 1000;
/// Folder-name prefix of the sign-in window's browser profiles.
const PROFILE_PREFIX: &str = "spotify-webview";

/// Query names the reader needs.
const OP_LIBRARY: &str = "libraryV3";
const OP_LIKED: &str = "fetchLibraryTracks";
/// The player's liked-songs page.
const LIKED_PATH: &str = "collection/tracks";
const OP_PROFILE: &str = "profileAttributes";
/// The playlist page sends one of these (all share one persisted document).
const OP_PLAYLIST: &[&str] = &["fetchPlaylistContents", "fetchPlaylist"];
/// Request headers copied from the player (never `authorization` or cookies).
const KEEP_HEADERS: &[&str] = &[
    "accept",
    "accept-language",
    "app-platform",
    "client-token",
    "content-type",
    "spotify-app-version",
];

/// Status lines for debug builds only; never a token, cookie or body.
macro_rules! dlog {
    ($($t:tt)*) => {
        #[cfg(debug_assertions)]
        eprintln!("[spotify-web] {}", format!($($t)*));
    };
}

static HIDDEN_SEQ: AtomicU64 = AtomicU64::new(0);
/// This run's profile folder name: a fresh one every run, so a profile an
/// earlier run could not delete is never signed in again.
static RUN_PROFILE: OnceLock<String> = OnceLock::new();
static PROFILE_USED: AtomicBool = AtomicBool::new(false);
static LOGIN_SEQ: AtomicU64 = AtomicU64::new(0);

/// Exact hosts the window may navigate to (top level, https, default port).
const ALLOWED_HOSTS: &[&str] = &[
    "open.spotify.com",
    "accounts.spotify.com",
    "challenge.spotify.com",
    "www.spotify.com",
    "accounts.google.com",
    "appleid.apple.com",
];
/// Facebook sign-in: only its login and OAuth dialog paths.
const FACEBOOK_HOSTS: &[&str] = &["www.facebook.com", "m.facebook.com"];

pub(crate) fn allowed_host(url: &url::Url) -> bool {
    if url.scheme() != "https" || url.port().is_some() {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    if ALLOWED_HOSTS.contains(&host) || REGIONAL_SIGN_IN.contains(&host) {
        return true;
    }
    if FACEBOOK_HOSTS.contains(&host) {
        let p = url.path();
        return p.starts_with("/login")
            || p.starts_with("/dialog/")
            || (p.starts_with("/v") && p.contains("/dialog/"));
    }
    false
}

/// Runs in the window's main frame before Spotify's own scripts. Keeps the
/// last signed-in token the web player fetched from `/api/token`, the headers
/// of its last GraphQL call, and per GraphQL operation the persisted-query
/// hash and variables. Exposed only through a non-enumerable function we
/// call from Rust.
const CAPTURE_SCRIPT: &str = r#"(() => {
  if (location.hostname !== "open.spotify.com" || window.__nakilSpotify) return;
  let api = null, ph = null;
  const ops = {};
  // The web player's own GraphQL calls: per operation its persisted-query
  // hash, first and latest variables, the page path, and the request headers
  // (never `authorization`; Rust keeps only a fixed list of them).
  const pathfinder = (url, init, input, hs) => {
    if (url.hostname !== "api-partner.spotify.com" || !url.pathname.startsWith("/pathfinder/")) return;
    const at = location.pathname;
    const body = init && typeof init.body === "string" ? Promise.resolve(init.body)
      : input instanceof Request ? input.clone().text() : Promise.resolve("");
    body.then((b) => {
      let q = null;
      const s = url.searchParams;
      if (s.get("operationName")) {
        q = { operationName: s.get("operationName"), variables: JSON.parse(s.get("variables") || "{}"),
              extensions: JSON.parse(s.get("extensions") || "{}") };
      } else if (b) q = JSON.parse(b);
      if (!q || !q.operationName) return;
      const keep = {};
      hs.forEach((v, k) => { if (k !== "authorization") keep[k] = v; });
      ph = keep;
      const pq = q.extensions && q.extensions.persistedQuery;
      const rec = ops[q.operationName] || (ops[q.operationName] = { hash: pq && pq.sha256Hash, vars: q.variables });
      rec.last = q.variables;
      rec.at = at;
    }).catch(() => {});
  };
  const of = window.fetch;
  window.fetch = function (input, init) {
    const p = of.apply(this, arguments);
    try {
      const raw = (typeof input === "string" ? input : input instanceof URL ? input.href : input && input.url) || "";
      const url = new URL(raw, location.href);
      if (url.hostname === "spotify.com" || url.hostname.endsWith(".spotify.com")) {
        const hs = new Headers((init && init.headers) || (input instanceof Request ? input.headers : undefined));
        pathfinder(url, init, input, hs);
        if (/\/(api\/token|get_access_token)\b/.test(url.pathname)) {
          p.then((r) => r.clone().json()).then((j) => {
            if (j && j.isAnonymous === false && typeof j.accessToken === "string") {
              api = { t: j.accessToken, e: Number(j.accessTokenExpirationTimestampMs) || 0 };
            }
          }).catch(() => {});
        }
      }
    } catch (_) {}
    return p;
  };
  Object.defineProperty(window, "__nakilSpotify", {
    value: () => ({ api, ph, ops }), enumerable: false, configurable: false, writable: false,
  });
})();"#;

const READ_CAPTURE: &str = "(window.__nakilSpotify ? window.__nakilSpotify() : null)";

/// The web player's access token. Never written to disk or logs.
#[derive(Clone)]
pub struct WebToken {
    access: String,
    /// Unix ms; 0 when unknown.
    expires_ms: u64,
}

impl std::fmt::Debug for WebToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebToken")
            .field("access", &"<redacted>")
            .field("expires_ms", &self.expires_ms)
            .finish()
    }
}

impl WebToken {
    fn fresh(&self) -> bool {
        self.expires_ms == 0 || self.expires_ms > now_ms() + EXPIRY_MARGIN_MS
    }
}

/// One persisted GraphQL query as the player sent it.
#[derive(Debug, Clone)]
struct Op {
    hash: String,
    vars: Value,
    /// Variables of its latest call, and the page path it was made on.
    last: Value,
    at: String,
}

/// Everything needed to read the library the way the player does. Memory only.
#[derive(Clone)]
pub struct WebSession {
    token: WebToken,
    headers: Vec<(String, String)>,
    ops: HashMap<String, Op>,
    /// Liked songs as the player loads them now: a playlist uri.
    liked: Option<String>,
}

impl std::fmt::Debug for WebSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebSession")
            .field("token", &self.token)
            .field(
                "headers",
                &self.headers.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .field("ops", &self.ops.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl WebSession {
    fn merge(&mut self, cap: Capture) {
        if let Some(t) = cap.api {
            self.token = t;
        }
        if !cap.headers.is_empty() {
            self.headers = cap.headers;
        }
        self.ops.extend(cap.ops);
    }

    fn op(&self, names: &[&str]) -> Option<(String, Op)> {
        names
            .iter()
            .find_map(|n| self.ops.get(*n).map(|o| (n.to_string(), o.clone())))
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyWebAccount {
    pub display_name: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// What the capture script holds right now.
#[derive(Default)]
struct Capture {
    api: Option<WebToken>,
    headers: Vec<(String, String)>,
    ops: HashMap<String, Op>,
    /// First `spotify:playlist:` id seen anywhere in the capture.
    playlist: Option<String>,
}

fn parse_capture(raw: &str) -> Capture {
    let v: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let api = v.get("api").and_then(|a| {
        let t = a.get("t").and_then(Value::as_str)?;
        Some(WebToken {
            access: t.to_string(),
            expires_ms: a.get("e").and_then(Value::as_u64).unwrap_or(0),
        })
    });
    let headers = v
        .get("ph")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter(|(k, _)| KEEP_HEADERS.contains(&k.as_str()))
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let ops = v
        .get("ops")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(name, rec)| {
                    let hash = rec.get("hash").and_then(Value::as_str)?;
                    let ok = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
                    ok.then(|| {
                        (
                            name.clone(),
                            Op {
                                hash: hash.to_string(),
                                vars: rec.get("vars").cloned().unwrap_or_else(|| json!({})),
                                last: rec.get("last").cloned().unwrap_or(Value::Null),
                                at: rec
                                    .get("at")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string(),
                            },
                        )
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let playlist = regex::Regex::new(r"spotify:playlist:([A-Za-z0-9]{22})")
        .ok()
        .and_then(|re| re.captures(raw).map(|c| c[1].to_string()));
    Capture {
        api,
        headers,
        ops,
        playlist,
    }
}

fn hidden_label() -> String {
    format!(
        "{HIDDEN_PREFIX}-{}",
        HIDDEN_SEQ.fetch_add(1, Ordering::SeqCst)
    )
}

fn data_root(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| AppError::Storage("no app data folder".into()))
}

fn profile_dir(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    let name = RUN_PROFILE.get_or_init(|| {
        format!(
            "{PROFILE_PREFIX}-{:016x}",
            rand::rng().random_range(0..u64::MAX)
        )
    });
    let dir = data_root(app)?.join(name);
    std::fs::create_dir_all(&dir)?;
    PROFILE_USED.store(true, Ordering::SeqCst);
    Ok(dir)
}

/// Whether this run opened a Spotify window (and so has a profile to clear).
pub fn profile_used() -> bool {
    PROFILE_USED.load(Ordering::SeqCst)
}

/// Deletes every sign-in profile folder (Spotify's cookies) it can. At
/// start-up nothing uses them yet, so this removes whatever an earlier run
/// left (a crash, a restart, a folder the web view still held at exit). On
/// exit it is best effort; the profile was cleared through the web view
/// before (see `sign_out`), and a folder still locked is swept next start.
pub fn sweep_profiles(app: &AppHandle) {
    let Ok(root) = data_root(app) else { return };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return;
    };
    for e in entries.flatten() {
        let is_profile = e
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(PROFILE_PREFIX));
        if is_profile
            && e.file_type().is_ok_and(|t| t.is_dir())
            && let Err(_e) = std::fs::remove_dir_all(e.path())
        {
            dlog!("could not remove a sign-in profile: {_e}");
        }
    }
}

fn player_url(path: &str) -> AppResult<url::Url> {
    url::Url::parse(START)
        .and_then(|u| u.join(path))
        .map_err(|_| AppError::Input("bad player url".into()))
}

fn build_window(
    app: &AppHandle,
    label: &str,
    visible: bool,
    start: url::Url,
) -> AppResult<WebviewWindow> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::External(start))
        .title("Spotify")
        .inner_size(980.0, 760.0)
        .visible(visible)
        .data_directory(profile_dir(app)?)
        .user_agent(&webview_user_agent())
        .initialization_script(CAPTURE_SCRIPT)
        .on_navigation(|u| u.as_str() == "about:blank" || allowed_host(u))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()
        .map_err(|e| AppError::Storage(format!("could not open the sign-in window ({e})")))
}

async fn read_raw(win: &WebviewWindow) -> String {
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    let tx = std::sync::Mutex::new(Some(tx));
    let sent = win.eval_with_callback(READ_CAPTURE, move |s| {
        if let Some(tx) = tx.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(s);
        }
    });
    if sent.is_err() {
        return String::new();
    }
    match tokio::time::timeout(Duration::from_secs(3), rx).await {
        Ok(Ok(s)) => s,
        _ => String::new(),
    }
}

/// Reads only from the Spotify player itself: another allowed page (a
/// Google, Apple or Facebook sign-in step) could define the same function.
async fn read_capture(win: &WebviewWindow) -> Capture {
    if !on_player(win) {
        return Capture::default();
    }
    parse_capture(&read_raw(win).await)
}

async fn wait_gone(app: &AppHandle, label: &str) -> AppResult<()> {
    let started = Instant::now();
    while app.get_webview_window(label).is_some() {
        if started.elapsed() > STALE_WAIT {
            return Err(AppError::Storage(
                "the previous sign-in window did not close".into(),
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(())
}

fn on_player(win: &WebviewWindow) -> bool {
    win.url()
        .ok()
        .and_then(|u| u.host_str().map(String::from))
        .as_deref()
        == Some("open.spotify.com")
}

/// Merge captures until `done` holds, the page gives up or the window is
/// gone. Returns whether `done` holds.
async fn wait_for(
    app: &AppHandle,
    win: &WebviewWindow,
    s: &mut WebSession,
    done: impl Fn(&WebSession) -> bool,
    playlist: &mut Option<String>,
) -> bool {
    let started = Instant::now();
    loop {
        if done(s) {
            return true;
        }
        if started.elapsed() > LEARN_TIMEOUT || app.get_webview_window(win.label()).is_none() {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let cap = read_capture(win).await;
        if playlist.is_none() {
            playlist.clone_from(&cap.playlist);
        }
        s.merge(cap);
    }
}

/// Show the player the pages whose queries we need (liked songs, one
/// playlist) and keep what it sends.
async fn learn(app: &AppHandle, win: &WebviewWindow, s: &mut WebSession) {
    let mut playlist = None;
    // The liked-songs page loads them either with their own query or, as
    // since late 2026, as a playlist; then its uri is the one asked for on
    // that page.
    if let Ok(u) = player_url(LIKED_PATH)
        && win.navigate(u).is_ok()
    {
        let _ok = wait_for(
            app,
            win,
            s,
            |s| s.ops.contains_key(OP_LIKED) || liked_uri(s).is_some(),
            &mut playlist,
        )
        .await;
        s.liked = liked_uri(s);
        dlog!("learn liked: {_ok} (as playlist: {})", s.liked.is_some());
    }
    wait_for(
        app,
        win,
        s,
        |s| s.ops.contains_key(OP_LIBRARY),
        &mut playlist,
    )
    .await;
    if s.op(OP_PLAYLIST).is_none()
        && let Some(id) = playlist
        && let Ok(u) = player_url(&format!("playlist/{id}"))
        && win.navigate(u).is_ok()
    {
        let _ok = wait_for(app, win, s, |s| s.op(OP_PLAYLIST).is_some(), &mut None).await;
        dlog!("learn playlist: {_ok}");
    }
    dlog!("learnt {:?}", s);
}

/// The playlist uri the player asked for on the liked-songs page, if any.
fn liked_uri(s: &WebSession) -> Option<String> {
    OP_PLAYLIST.iter().find_map(|n| {
        let op = s.ops.get(*n)?;
        (op.at.trim_end_matches('/') == format!("/{LIKED_PATH}"))
            .then(|| op.last.get("uri").and_then(Value::as_str).map(String::from))
            .flatten()
    })
}

/// Open the sign-in window, wait until the web player holds a signed-in
/// token, learn its library queries, close the window.
pub async fn login(
    app: &AppHandle,
    http: &reqwest::Client,
) -> AppResult<(WebSession, SpotifyWebAccount)> {
    let seq = LOGIN_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(stale) = app.get_webview_window(LOGIN_LABEL) {
        let _ = stale.destroy();
        wait_gone(app, LOGIN_LABEL).await?;
    }
    let win = build_window(app, LOGIN_LABEL, true, player_url("")?)?;
    let started = Instant::now();
    let mut session = loop {
        if LOGIN_SEQ.load(Ordering::SeqCst) != seq || app.get_webview_window(LOGIN_LABEL).is_none()
        {
            return Err(AppError::Cancelled);
        }
        if started.elapsed() > LOGIN_TIMEOUT {
            let _ = win.destroy();
            return Err(AppError::Auth("sign-in timed out".into()));
        }
        if on_player(&win) {
            let cap = read_capture(&win).await;
            if let Some(token) = cap.api.clone() {
                let mut s = WebSession {
                    token,
                    headers: Vec::new(),
                    ops: HashMap::new(),
                    liked: None,
                };
                s.merge(cap);
                break s;
            }
        }
        tokio::time::sleep(POLL).await;
    };
    // Signed in: tell the main window, which shows "getting your library ready".
    let _ = app.emit_to("main", "spotify-web-stage", "learning");
    learn(app, &win, &mut session).await;
    // Closed or replaced meanwhile: what was learnt is not complete.
    if LOGIN_SEQ.load(Ordering::SeqCst) != seq || app.get_webview_window(LOGIN_LABEL).is_none() {
        return Err(AppError::Cancelled);
    }
    let _ = win.destroy();
    let mut r = PathReader::new(app, http, session);
    let display_name = r.display_name().await;
    Ok((r.s, SpotifyWebAccount { display_name }))
}

pub fn cancel(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LOGIN_LABEL) {
        let _ = w.destroy();
    }
}

/// A fresh token (and player headers) from the saved profile, in a hidden
/// window. None when the profile is no longer signed in.
async fn refresh(app: &AppHandle) -> AppResult<Option<Capture>> {
    let win = build_window(app, &hidden_label(), false, player_url("")?)?;
    let started = Instant::now();
    let mut found = None;
    while started.elapsed() < REFRESH_TIMEOUT {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let cap = read_capture(&win).await;
        if cap.api.is_some() {
            found = Some(cap);
            break;
        }
    }
    let _ = win.destroy();
    Ok(found)
}

/// Sign the in-app profile out (clear all of its browsing data).
pub async fn sign_out(app: &AppHandle) -> AppResult<()> {
    cancel(app);
    let blank = "about:blank"
        .parse()
        .map_err(|_| AppError::Input("bad url".into()))?;
    let win = build_window(app, &hidden_label(), false, blank)?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let w = win.clone();
    let cleared = tokio::task::spawn_blocking(move || w.clear_all_browsing_data()).await;
    let _ = win.destroy();
    match cleared {
        Ok(Ok(())) => Ok(()),
        _ => Err(AppError::Storage(
            "could not clear the Spotify sign-in data".into(),
        )),
    }
}

/// Seconds to wait after a 429: Retry-After within [2, 45], plus up to 1.5 s jitter.
fn backoff(retry_after: Option<u64>) -> Duration {
    let base = retry_after.unwrap_or(2).clamp(2, 45);
    Duration::from_millis(base * 1000 + rand::rng().random_range(0..1500))
}

/// Sends the player's persisted queries, one at a time.
struct PathReader<'a> {
    app: &'a AppHandle,
    http: &'a reqwest::Client,
    s: WebSession,
    last: Option<Instant>,
}

impl<'a> PathReader<'a> {
    fn new(app: &'a AppHandle, http: &'a reqwest::Client, s: WebSession) -> Self {
        PathReader {
            app,
            http,
            s,
            last: None,
        }
    }

    async fn renew(&mut self) -> AppResult<()> {
        match refresh(self.app).await? {
            Some(cap) => {
                self.s.merge(cap);
                Ok(())
            }
            None => Err(AppError::Auth(
                "Spotify sign-in expired; please sign in again".into(),
            )),
        }
    }

    async fn pace(&mut self) {
        if let Some(t) = self.last {
            let left = PACE.saturating_sub(t.elapsed());
            if !left.is_zero() {
                tokio::time::sleep(left).await;
            }
        }
        self.last = Some(Instant::now());
    }

    async fn query(&mut self, name: &str, op: &Op, vars: Value) -> AppResult<Value> {
        if !self.s.token.fresh() {
            self.renew().await?;
        }
        let body = json!({
            "variables": vars,
            "operationName": name,
            "extensions": { "persistedQuery": { "version": 1, "sha256Hash": op.hash } },
        })
        .to_string();
        let mut retries = 0;
        let mut net_retries = 0;
        let mut renewed = false;
        loop {
            self.pace().await;
            let mut req = self
                .http
                .post(PATHFINDER)
                .bearer_auth(&self.s.token.access)
                .header("origin", "https://open.spotify.com")
                .header("referer", START)
                .header("user-agent", webview_user_agent());
            for (k, v) in &self.s.headers {
                req = req.header(k.as_str(), v.as_str());
            }
            if !self.s.headers.iter().any(|(k, _)| k == "content-type") {
                req = req.header("content-type", "application/json;charset=UTF-8");
            }
            let resp = match req.body(body.clone()).send().await {
                Ok(r) => r,
                Err(_) if net_retries < MAX_NET_RETRIES => {
                    net_retries += 1;
                    tokio::time::sleep(backoff(None)).await;
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            let status = resp.status().as_u16();
            dlog!("{name} -> {status}");
            if status == 401 && !renewed {
                renewed = true;
                self.renew().await?;
                continue;
            }
            if status == 429 || status >= 500 {
                if retries >= MAX_RETRIES {
                    return Err(AppError::RateLimited(
                        "Spotify is rate limiting requests; try again later".into(),
                    ));
                }
                retries += 1;
                let after = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                tokio::time::sleep(backoff(after)).await;
                continue;
            }
            if status == 401 || status == 403 {
                return Err(AppError::Auth(
                    "Spotify denied access; please sign in again".into(),
                ));
            }
            if !(200..300).contains(&status) {
                return Err(AppError::Rejected(format!(
                    "Spotify returned HTTP {status} ({name})"
                )));
            }
            let bytes = match read_capped(resp, MAX_BODY).await {
                Ok(b) => b,
                Err(AppError::Network(_)) if net_retries < MAX_NET_RETRIES => {
                    net_retries += 1;
                    tokio::time::sleep(backoff(None)).await;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
            if v.get("data").is_none_or(Value::is_null) {
                return Err(AppError::Parse(format!("Spotify gave no data for {name}")));
            }
            return Ok(v);
        }
    }

    async fn display_name(&mut self) -> Option<String> {
        let (name, op) = self.s.op(&[OP_PROFILE])?;
        let v = self.query(&name, &op, json!({})).await.ok()?;
        v.pointer("/data/me/profile/name")
            .and_then(Value::as_str)
            .map(String::from)
    }

    /// Every page of one listing. `vars` is the player's own template; only
    /// the paging (and `more`) is changed.
    async fn pages(
        &mut self,
        name: &str,
        op: &Op,
        more: &[(&str, Value)],
        page: u64,
        mut each: impl FnMut(&Value),
    ) -> AppResult<()> {
        let mut offset = 0u64;
        let mut last_first: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut vars = op.vars.clone();
            if !vars.is_object() {
                vars = json!({});
            }
            if let Some(o) = vars.as_object_mut() {
                for (k, v) in more {
                    o.insert((*k).to_string(), v.clone());
                }
                o.insert("offset".into(), json!(offset));
                o.insert("limit".into(), json!(page));
            }
            let v = self.query(name, op, vars).await?;
            let Some((items, total)) = list_of(&v) else {
                return Err(AppError::Parse(format!(
                    "unexpected reply from Spotify ({name})"
                )));
            };
            // The same page again means paging is not honoured: stop
            // rather than add the same tracks over and over.
            let first = items.first().map(Value::to_string);
            if first.is_some() && first == last_first {
                return Ok(());
            }
            last_first = first;
            items.iter().for_each(&mut each);
            offset += items.len() as u64;
            let more = match total {
                Some(t) => offset < t,
                // No total: a full page may have a next one.
                None => items.len() as u64 >= page,
            };
            if items.is_empty() || !more {
                return Ok(());
            }
        }
        Err(AppError::Parse(format!("list too long ({name})")))
    }
}

/// The main listing of a reply: the shallowest object with an `items` array
/// and a `totalCount` (or `pagingInfo`). Returns the items and the total.
fn list_of(v: &Value) -> Option<(&Vec<Value>, Option<u64>)> {
    let mut queue = std::collections::VecDeque::from([v]);
    while let Some(cur) = queue.pop_front() {
        match cur {
            Value::Object(o) => {
                if let Some(items) = o.get("items").and_then(Value::as_array)
                    && (o.contains_key("totalCount") || o.contains_key("pagingInfo"))
                {
                    return Some((items, o.get("totalCount").and_then(Value::as_u64)));
                }
                queue.extend(o.values());
            }
            Value::Array(a) => queue.extend(a.iter()),
            _ => {}
        }
    }
    None
}

fn artist_names(v: Option<&Value>) -> Vec<String> {
    v.and_then(|a| a.get("items"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| {
            x.pointer("/profile/name")
                .or_else(|| x.get("name"))
                .and_then(Value::as_str)
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The track inside one listing item (liked songs or playlist), or None for
/// episodes, local files and other non-tracks.
fn track_in(item: &Value) -> Option<Track> {
    find_track(item, None)
}

fn find_track(v: &Value, uri_hint: Option<&str>) -> Option<Track> {
    match v {
        Value::Object(o) => {
            let own = o
                .get("uri")
                .or_else(|| o.get("_uri"))
                .and_then(Value::as_str);
            let uri = own.or(uri_hint);
            if let (Some(name), Some(_)) = (
                o.get("name").and_then(Value::as_str),
                o.get("artists").and_then(|a| a.get("items")),
            ) {
                if uri.is_some_and(|u| !u.starts_with("spotify:track:")) {
                    return None;
                }
                let title = name.trim();
                if title.is_empty() {
                    return None;
                }
                return Some(Track {
                    title: title.to_string(),
                    artists: artist_names(o.get("artists")),
                    album: o
                        .get("albumOfTrack")
                        .and_then(|a| a.get("name"))
                        .and_then(Value::as_str)
                        .map(String::from),
                    duration_ms: o
                        .get("trackDuration")
                        .and_then(|d| d.get("totalMilliseconds"))
                        .or_else(|| o.get("duration").and_then(|d| d.get("totalMilliseconds")))
                        .and_then(Value::as_u64),
                    isrc: None,
                    uri: uri.map(String::from),
                });
            }
            for (k, child) in o {
                if matches!(k.as_str(), "albumOfTrack" | "addedBy" | "itemV3") {
                    continue;
                }
                if let Some(t) = find_track(child, uri) {
                    return Some(t);
                }
            }
            None
        }
        Value::Array(a) => a.iter().find_map(|x| find_track(x, uri_hint)),
        _ => None,
    }
}

enum LibItem {
    Playlist {
        id: String,
        name: String,
        owner: Option<String>,
        image: Option<String>,
    },
    Album(Album),
    Other,
}

/// A Spotify base-62 id (22 characters).
fn is_spotify_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// One entry of `libraryV3`.
fn lib_item(it: &Value) -> LibItem {
    let item = it.get("item").unwrap_or(it);
    let data = item.get("data").unwrap_or(&Value::Null);
    let Some(uri) = item
        .get("_uri")
        .or_else(|| data.get("uri"))
        .and_then(Value::as_str)
    else {
        return LibItem::Other;
    };
    let name = data
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(id) = uri.strip_prefix("spotify:playlist:") {
        if !is_spotify_id(id) {
            return LibItem::Other;
        }
        return LibItem::Playlist {
            id: id.to_string(),
            name: name.unwrap_or("Untitled").to_string(),
            owner: data
                .pointer("/ownerV2/data/name")
                .and_then(Value::as_str)
                .map(String::from),
            image: super::cover_url(data.pointer("/images/items/0/sources")),
        };
    }
    if uri.starts_with("spotify:album:") {
        let artists = artist_names(data.get("artists"));
        if let Some(title) = name
            && !artists.is_empty()
        {
            return LibItem::Album(Album {
                title: title.to_string(),
                artists,
                uri: Some(uri.to_string()),
            });
        }
    }
    LibItem::Other
}

/// Liked songs, saved albums and every playlist (with its tracks); returns
/// the session in use at the end (its token may have been renewed).
pub async fn load_library(
    app: &AppHandle,
    http: &reqwest::Client,
    session: WebSession,
) -> AppResult<(Library, WebSession)> {
    let mut r = PathReader::new(app, http, session);
    let mut lib = Library::default();
    let missing = || {
        AppError::Auth("Playmover could not learn how to read the library; please sign in again".into())
    };

    let (lname, lop) = r.s.op(&[OP_LIBRARY]).ok_or_else(missing)?;
    let mut metas: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
    let flat = [
        ("flatten", json!(true)),
        ("includeFoldersWhenFlattening", json!(false)),
        ("folderUri", Value::Null),
        ("textFilter", json!("")),
    ];
    r.pages(&lname, &lop, &flat, PAGE, |it| match lib_item(it) {
        LibItem::Playlist {
            id,
            name,
            owner,
            image,
        } => metas.push((id, name, owner, image)),
        LibItem::Album(a) => lib.albums.push(a),
        LibItem::Other => {}
    })
    .await?;

    let mut skipped = 0;
    let liked_id =
        r.s.liked
            .as_deref()
            .and_then(|u| u.strip_prefix("spotify:playlist:"))
            .map(String::from);
    if let Some((tname, top)) = r.s.op(&[OP_LIKED]) {
        r.pages(&tname, &top, &[], PAGE, |it| match track_in(it) {
            Some(t) => lib.liked.push(t),
            None => skipped += 1,
        })
        .await?;
    } else if let Some(uri) = r.s.liked.clone() {
        let (pname, pop) = r.s.op(OP_PLAYLIST).ok_or_else(missing)?;
        let more = [("uri", json!(uri))];
        r.pages(&pname, &pop, &more, PLAYLIST_PAGE, |it| {
            match track_in(it) {
                Some(t) => lib.liked.push(t),
                None => skipped += 1,
            }
        })
        .await?;
    } else {
        return Err(missing());
    }
    // The liked-songs playlist is not a playlist of its own here.
    metas.retain(|(id, ..)| Some(id) != liked_id.as_ref());
    lib.skipped += skipped;

    if !metas.is_empty() {
        let (pname, pop) = r.s.op(OP_PLAYLIST).ok_or_else(missing)?;
        for (id, name, owner, image) in metas {
            let mut tracks = Vec::new();
            let mut skipped = 0;
            let uri = [("uri", json!(format!("spotify:playlist:{id}")))];
            let read = r
                .pages(&pname, &pop, &uri, PLAYLIST_PAGE, |it| match track_in(it) {
                    Some(t) => tracks.push(t),
                    None => skipped += 1,
                })
                .await;
            match read {
                Ok(()) => {
                    lib.skipped += skipped;
                    lib.playlists.push(Playlist {
                        id,
                        name,
                        owner,
                        image,
                        tracks,
                    });
                }
                // Offline counts too: a list must not go missing without a word.
                Err(e @ (AppError::Auth(_) | AppError::RateLimited(_) | AppError::Network(_))) => {
                    return Err(e);
                }
                Err(_) => lib.skipped += 1,
            }
        }
    }
    dlog!(
        "read: {} liked, {} playlists, {} albums, {} skipped",
        lib.liked.len(),
        lib.playlists.len(),
        lib.albums.len(),
        lib.skipped
    );
    Ok((lib, r.s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(u: &str) -> bool {
        allowed_host(&url::Url::parse(u).unwrap())
    }

    #[test]
    fn navigation_allow_list() {
        for u in [
            "https://open.spotify.com/",
            "https://open.spotify.com/collection/tracks",
            "https://accounts.spotify.com/tr/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
            "https://challenge.spotify.com/c/x",
            "https://www.spotify.com/tr/signup",
            "https://accounts.google.com/o/oauth2/v2/auth",
            "https://accounts.google.com.tr/",
            "https://appleid.apple.com/auth/authorize",
            "https://www.facebook.com/login.php",
            "https://www.facebook.com/v19.0/dialog/oauth",
            "https://m.facebook.com/dialog/oauth",
        ] {
            assert!(ok(u), "{u} should be allowed");
        }
        for u in [
            "http://open.spotify.com/",
            "https://open.spotify.com:8443/",
            "https://evil.spotify.com.example/",
            "https://spotify.com.evil.example/",
            "https://community.spotify.com/",
            "https://www.facebook.com/someone",
            "https://www.facebook.com/l.php?u=https://evil.example/",
            "https://accounts.google.com.de/",
            "https://example.com/",
            "file:///C:/Windows/",
        ] {
            assert!(!ok(u), "{u} should be blocked");
        }
    }

    const HASH: &str = "83c39c86ce0bd2f045ba068154ef1bf7a75483951fa1c7f1bf28a77b9540f38c";

    #[test]
    fn capture_parsing() {
        let raw = json!({
            "api": {"t": "AAA", "e": 1_700_000_000_000u64},
            "ph": {"client-token": "CT", "app-platform": "WebPlayer", "cookie": "no", "x-other": "no"},
            "ops": {
                "libraryV3": {"hash": HASH, "vars": {"limit": 50}, "last": {"uri": "spotify:playlist:6GgvRxgn3xG7RwiteQBHUt"}},
                "bad": {"hash": "not-a-hash"},
                "nohash": {}
            }
        })
        .to_string();
        let c = parse_capture(&raw);
        let a = c.api.unwrap();
        assert_eq!(a.access, "AAA");
        assert_eq!(a.expires_ms, 1_700_000_000_000);
        let mut h = c.headers.clone();
        h.sort();
        assert_eq!(
            h,
            vec![
                ("app-platform".to_string(), "WebPlayer".to_string()),
                ("client-token".to_string(), "CT".to_string())
            ]
        );
        assert_eq!(c.ops.len(), 1);
        assert_eq!(c.ops["libraryV3"].hash, HASH);
        assert_eq!(c.playlist.as_deref(), Some("6GgvRxgn3xG7RwiteQBHUt"));

        for raw in ["null", "not json", r#"{"api":null}"#] {
            let c = parse_capture(raw);
            assert!(c.api.is_none() && c.ops.is_empty() && c.headers.is_empty());
        }
    }

    #[test]
    fn token_freshness_and_redaction() {
        let t = WebToken {
            access: "secret-value".into(),
            expires_ms: now_ms() + 10 * 60_000,
        };
        assert!(t.fresh());
        assert!(!format!("{t:?}").contains("secret-value"));
        let s = WebSession {
            token: t,
            headers: vec![("client-token".into(), "secret-ct".into())],
            ops: HashMap::new(),
            liked: None,
        };
        let dbg = format!("{s:?}");
        assert!(!dbg.contains("secret-value") && !dbg.contains("secret-ct"));
        let old = WebToken {
            access: "x".into(),
            expires_ms: now_ms() + 1_000,
        };
        assert!(!old.fresh());
    }

    #[test]
    fn liked_songs_as_a_playlist() {
        let mut s = WebSession {
            token: WebToken {
                access: "x".into(),
                expires_ms: 0,
            },
            headers: Vec::new(),
            ops: HashMap::new(),
            liked: None,
        };
        let op = |at: &str, uri: &str| Op {
            hash: HASH.into(),
            vars: json!({}),
            last: json!({"uri": uri}),
            at: at.into(),
        };
        s.ops.insert(
            "fetchPlaylist".into(),
            op("/playlist/P1", "spotify:playlist:P1"),
        );
        assert_eq!(liked_uri(&s), None);
        s.ops.insert(
            "fetchPlaylistContents".into(),
            op("/collection/tracks", "spotify:playlist:LIKED"),
        );
        assert_eq!(liked_uri(&s).as_deref(), Some("spotify:playlist:LIKED"));
    }

    #[test]
    fn backoff_bounds() {
        assert!(backoff(None) >= Duration::from_secs(2));
        assert!(backoff(Some(0)) >= Duration::from_secs(2));
        assert!(backoff(Some(999)) < Duration::from_secs(47));
    }

    #[test]
    fn playlist_item_track() {
        let it = json!({
            "addedAt": {"isoString": "2024-01-01T00:00:00Z"},
            "addedBy": {"data": {"name": "someone", "uri": "spotify:user:x"}},
            "itemV2": {"__typename": "TrackResponseWrapper", "data": {
                "albumOfTrack": {"name": "Album", "artists": {"items": [{"profile": {"name": "AA"}}]}, "uri": "spotify:album:1"},
                "artists": {"items": [{"profile": {"name": "Artist One"}}, {"profile": {"name": "Two"}}]},
                "name": "Song",
                "trackDuration": {"totalMilliseconds": 106105},
                "uri": "spotify:track:3USULTYXtx9vdFAgG6KfnY"
            }},
            "itemV3": {"data": {"identityTrait": {"name": "Song"}}}
        });
        let t = track_in(&it).unwrap();
        assert_eq!(t.title, "Song");
        assert_eq!(t.artists, vec!["Artist One", "Two"]);
        assert_eq!(t.album.as_deref(), Some("Album"));
        assert_eq!(t.duration_ms, Some(106105));
        assert_eq!(
            t.uri.as_deref(),
            Some("spotify:track:3USULTYXtx9vdFAgG6KfnY")
        );
    }

    #[test]
    fn liked_item_track_with_wrapper_uri() {
        let it = json!({
            "addedAt": {"isoString": "x"},
            "track": {"_uri": "spotify:track:abc", "data": {
                "name": "Liked",
                "artists": {"items": [{"profile": {"name": "Somebody"}}]},
                "albumOfTrack": {"name": "LP"},
                "duration": {"totalMilliseconds": 2000}
            }}
        });
        let t = track_in(&it).unwrap();
        assert_eq!(t.title, "Liked");
        assert_eq!(t.uri.as_deref(), Some("spotify:track:abc"));
        assert_eq!(t.duration_ms, Some(2000));
    }

    #[test]
    fn non_tracks_are_skipped() {
        let episode = json!({"itemV2": {"data": {"uri": "spotify:episode:1", "name": "Ep",
            "artists": {"items": []}}}});
        assert!(track_in(&episode).is_none());
        let local = json!({"itemV2": {"data": {"uri": "spotify:local:a:b:c:1", "name": "L",
            "artists": {"items": [{"profile": {"name": "X"}}]}}}});
        assert!(track_in(&local).is_none());
        assert!(track_in(&json!({"itemV2": null})).is_none());
    }

    #[test]
    fn listing_and_library_items() {
        let reply = json!({"data": {"me": {"libraryV3": {
            "availableFilters": [{"id": "a"}],
            "items": [
                {"item": {"_uri": "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "data": {"name": "Mine", "ownerV2": {"data": {"name": "Me"}}}}},
                {"item": {"_uri": "spotify:album:A1", "data": {"name": "Rec", "artists": {"items": [{"profile": {"name": "Band"}}]}}}},
                {"item": {"_uri": "spotify:artist:X", "data": {"name": "Artist"}}},
                {"item": {"_uri": "spotify:collection:tracks", "data": {}}}
            ],
            "pagingInfo": {"limit": 50, "offset": 0},
            "totalCount": 4
        }}}});
        let (items, total) = list_of(&reply).unwrap();
        assert_eq!(total, Some(4));
        assert_eq!(items.len(), 4);
        assert!(matches!(lib_item(&items[0]),
            LibItem::Playlist { ref id, ref name, ref owner, .. } if id == "37i9dQZF1DXcBWIGoYBM5M" && name == "Mine" && owner.as_deref() == Some("Me")));
        assert!(matches!(lib_item(&items[1]),
            LibItem::Album(ref a) if a.title == "Rec" && a.artists == vec!["Band".to_string()]));
        assert!(matches!(lib_item(&items[2]), LibItem::Other));
        assert!(matches!(lib_item(&items[3]), LibItem::Other));
        assert!(list_of(&json!({"data": {"x": 1}})).is_none());
    }

    #[test]
    fn playlist_ids_must_be_spotify_ids() {
        assert!(is_spotify_id("37i9dQZF1DXcBWIGoYBM5M"));
        for bad in [
            "P1",
            "__proto__",
            "37i9dQZF1DXcBWIGoYBM5",
            "37i9dQZF1DXcBWIGoYBM5M/x",
            "37i9dQZF1DXcBWIGoYBM-M",
        ] {
            assert!(!is_spotify_id(bad), "{bad}");
            let it =
                json!({"item": {"_uri": format!("spotify:playlist:{bad}"), "data": {"name": "X"}}});
            assert!(matches!(lib_item(&it), LibItem::Other), "{bad}");
        }
    }

    #[test]
    fn playlist_cover_only_from_spotify_hosts() {
        let item = |url: &str| {
            json!({"item": {"_uri": "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "data": {
                "name": "Mine",
                "images": {"items": [{"sources": [{"url": url, "width": 300}]}]}
            }}})
        };
        assert!(matches!(lib_item(&item("https://i.scdn.co/image/abc")),
            LibItem::Playlist { image: Some(ref u), .. } if u == "https://i.scdn.co/image/abc"));
        assert!(matches!(
            lib_item(&item("https://evil.example/x.jpg")),
            LibItem::Playlist { image: None, .. }
        ));
    }
}
