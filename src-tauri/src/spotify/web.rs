//! "Sign in with Spotify": the web player in an app window (prototype).
//!
//! A separate app window shows open.spotify.com with its own WebView2 profile
//! (`spotify-webview` in the app's local data folder). The user signs in
//! there normally. The web player then mints its own access token (it does
//! the TOTP dance itself, so we never copy Spotify's rotating secret); a
//! start-up script in that window keeps the token it sees, and we read it
//! with `eval_with_callback`. The token lives in memory only; when it runs
//! out the same profile is opened in a hidden window for a fresh one.
//! We never read cookies, and never from the user's own browsers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rand::Rng;
use serde::Serialize;
use serde_json::Value;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::api::{API, Reader, read_library};
use crate::error::{AppError, AppResult};
use crate::model::Library;
use crate::ytmusic::client::{MAX_BODY, read_capped};
use crate::ytmusic::google_domains::REGIONAL_SIGN_IN;
use crate::ytmusic::login::webview_user_agent;

pub const LOGIN_LABEL: &str = "spotify-login";
const HIDDEN_PREFIX: &str = "spotify-refresh";
const START: &str = "https://open.spotify.com/";
const POLL: Duration = Duration::from_millis(1500);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// How long a hidden window may take to mint a fresh token.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(25);
const STALE_WAIT: Duration = Duration::from_secs(2);
/// The web player's token is throttled hard on api.spotify.com: one call at
/// a time, a pause between calls, and Retry-After honoured.
const PACE: Duration = Duration::from_millis(350);
const MAX_RETRIES: u32 = 6;
/// Renew a token that has less than this left before using it.
const EXPIRY_MARGIN_MS: u64 = 60_000;

static HIDDEN_SEQ: AtomicU64 = AtomicU64::new(0);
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
/// last signed-in token the web player fetched from `/api/token`, and, as a
/// fallback, the last bearer it sent to a spotify.com host. Exposed only
/// through a non-enumerable function we call from Rust.
const CAPTURE_SCRIPT: &str = r#"(() => {
  if (location.hostname !== "open.spotify.com" || window.__nakilSpotify) return;
  let api = null, hdr = null;
  const sp = (u) => {
    try {
      const h = new URL(u, location.href).hostname;
      return h === "spotify.com" || h.endsWith(".spotify.com");
    } catch (_) { return false; }
  };
  const bearer = (v, u) => {
    if (typeof v === "string" && /^Bearer [\w.-]{20,}$/.test(v) && sp(u)) hdr = v.slice(7);
  };
  const urlOf = (i) => (typeof i === "string" ? i : i instanceof URL ? i.href : i && i.url) || "";
  const of = window.fetch;
  window.fetch = function (input, init) {
    const p = of.apply(this, arguments);
    try {
      const u = urlOf(input);
      const hs = new Headers((init && init.headers) || (input instanceof Request ? input.headers : undefined));
      bearer(hs.get("authorization"), u);
      if (sp(u) && /\/(api\/token|get_access_token)\b/.test(new URL(u, location.href).pathname)) {
        p.then((r) => r.clone().json()).then((j) => {
          if (j && j.isAnonymous === false && typeof j.accessToken === "string") {
            api = { t: j.accessToken, e: Number(j.accessTokenExpirationTimestampMs) || 0 };
          }
        }).catch(() => {});
      }
    } catch (_) {}
    return p;
  };
  const xo = XMLHttpRequest.prototype.open, xs = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.open = function (m, u) { this.__nakilUrl = String(u); return xo.apply(this, arguments); };
  XMLHttpRequest.prototype.setRequestHeader = function (k, v) {
    try { if (/^authorization$/i.test(k)) bearer(v, this.__nakilUrl || ""); } catch (_) {}
    return xs.apply(this, arguments);
  };
  Object.defineProperty(window, "__nakilSpotify", {
    value: () => ({ api, hdr }), enumerable: false, configurable: false, writable: false,
  });
})();"#;

const READ_CAPTURE: &str = "(window.__nakilSpotify ? window.__nakilSpotify() : null)";

/// The web player's access token. Never written to disk or logs.
#[derive(Clone)]
pub struct WebToken {
    access: String,
    /// Unix ms; 0 when unknown (taken from a request header).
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

/// What the capture script holds: (token from /api/token, bearer from a header).
fn parse_capture(raw: &str) -> (Option<WebToken>, Option<WebToken>) {
    let v: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let api = v.get("api").and_then(|a| {
        let t = a.get("t").and_then(Value::as_str)?;
        Some(WebToken {
            access: t.to_string(),
            expires_ms: a.get("e").and_then(Value::as_u64).unwrap_or(0),
        })
    });
    let hdr = v.get("hdr").and_then(Value::as_str).map(|t| WebToken {
        access: t.to_string(),
        expires_ms: 0,
    });
    (api, hdr)
}

fn hidden_label() -> String {
    format!(
        "{HIDDEN_PREFIX}-{}",
        HIDDEN_SEQ.fetch_add(1, Ordering::SeqCst)
    )
}

fn profile_dir(app: &AppHandle) -> AppResult<std::path::PathBuf> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| AppError::Storage("no app data folder".into()))?
        .join("spotify-webview");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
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

async fn read_capture(win: &WebviewWindow) -> (Option<WebToken>, Option<WebToken>) {
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    let tx = std::sync::Mutex::new(Some(tx));
    let sent = win.eval_with_callback(READ_CAPTURE, move |s| {
        if let Some(tx) = tx.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(s);
        }
    });
    if sent.is_err() {
        return (None, None);
    }
    match tokio::time::timeout(Duration::from_secs(3), rx).await {
        Ok(Ok(s)) => parse_capture(&s),
        _ => (None, None),
    }
}

/// `GET /v1/me` with `tok`: Some(display name) when the token is a signed-in
/// user's, None when Spotify refuses it.
async fn whoami(http: &reqwest::Client, tok: &WebToken) -> AppResult<Option<Option<String>>> {
    let resp = http
        .get(format!("{API}/me"))
        .bearer_auth(&tok.access)
        .send()
        .await?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Ok(None);
    }
    let body: Value = read_capped(resp, MAX_BODY)
        .await
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    Ok(Some(
        body.get("display_name")
            .and_then(Value::as_str)
            .map(String::from),
    ))
}

/// Picks a signed-in token from a capture. A token straight from
/// `/api/token` with `isAnonymous: false` is trusted as is (its name is
/// looked up best-effort); a header token must pass `/v1/me`.
async fn pick(
    http: &reqwest::Client,
    cap: (Option<WebToken>, Option<WebToken>),
    tried: &mut Option<String>,
) -> Option<(WebToken, SpotifyWebAccount)> {
    let (api, hdr) = cap;
    if let Some(t) = api {
        let name = whoami(http, &t).await.ok().flatten().flatten();
        return Some((t, SpotifyWebAccount { display_name: name }));
    }
    let t = hdr?;
    // An anonymous player sends the same bearer for an hour: ask once.
    if tried.as_deref() == Some(t.access.as_str()) {
        return None;
    }
    *tried = Some(t.access.clone());
    match whoami(http, &t).await {
        Ok(Some(name)) => Some((t, SpotifyWebAccount { display_name: name })),
        _ => None,
    }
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

fn start_url() -> AppResult<url::Url> {
    START
        .parse()
        .map_err(|_| AppError::Input("bad start url".into()))
}

/// Open the sign-in window and wait until the web player holds a signed-in token.
pub async fn login(
    app: &AppHandle,
    http: &reqwest::Client,
) -> AppResult<(WebToken, SpotifyWebAccount)> {
    let seq = LOGIN_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(stale) = app.get_webview_window(LOGIN_LABEL) {
        let _ = stale.destroy();
        wait_gone(app, LOGIN_LABEL).await?;
    }
    let win = build_window(app, LOGIN_LABEL, true, start_url()?)?;
    let started = Instant::now();
    let mut tried = None;
    loop {
        if LOGIN_SEQ.load(Ordering::SeqCst) != seq || app.get_webview_window(LOGIN_LABEL).is_none()
        {
            return Err(AppError::Cancelled);
        }
        if started.elapsed() > LOGIN_TIMEOUT {
            let _ = win.destroy();
            return Err(AppError::Auth("sign-in timed out".into()));
        }
        let on_player = win
            .url()
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .as_deref()
            == Some("open.spotify.com");
        if on_player && let Some(found) = pick(http, read_capture(&win).await, &mut tried).await {
            let _ = win.destroy();
            return Ok(found);
        }
        tokio::time::sleep(POLL).await;
    }
}

pub fn cancel(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LOGIN_LABEL) {
        let _ = w.destroy();
    }
}

/// A fresh token from the saved profile, in a hidden window. None when the
/// profile is no longer signed in.
pub async fn refresh(app: &AppHandle, http: &reqwest::Client) -> AppResult<Option<WebToken>> {
    let win = build_window(app, &hidden_label(), false, start_url()?)?;
    let started = Instant::now();
    let mut found = None;
    let mut tried = None;
    while started.elapsed() < REFRESH_TIMEOUT {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        if let Some((t, _)) = pick(http, read_capture(&win).await, &mut tried).await {
            found = Some(t);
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

/// Reads api.spotify.com with the web player's token, gently.
struct WebSession<'a> {
    app: &'a AppHandle,
    http: &'a reqwest::Client,
    token: WebToken,
    last: Option<Instant>,
}

impl WebSession<'_> {
    async fn renew(&mut self) -> AppResult<()> {
        match refresh(self.app, self.http).await? {
            Some(t) => {
                self.token = t;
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
}

/// Seconds to wait after a 429: Retry-After within [2, 45], plus up to 1.5 s jitter.
fn backoff(retry_after: Option<u64>) -> Duration {
    let base = retry_after.unwrap_or(2).clamp(2, 45);
    Duration::from_millis(base * 1000 + rand::thread_rng().gen_range(0..1500))
}

impl Reader for WebSession<'_> {
    async fn get_raw(&mut self, url: &str) -> AppResult<(u16, Value)> {
        if !self.token.fresh() {
            self.renew().await?;
        }
        let mut retries = 0;
        let mut renewed = false;
        loop {
            self.pace().await;
            let resp = self
                .http
                .get(url)
                .bearer_auth(&self.token.access)
                .send()
                .await?;
            let status = resp.status().as_u16();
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
            let body: Value = match read_capped(resp, MAX_BODY).await {
                Ok(b) => serde_json::from_slice(&b).unwrap_or(Value::Null),
                Err(_) => Value::Null,
            };
            return Ok((status, body));
        }
    }
}

/// Read the whole library with `token`; returns it with the token in use at
/// the end (it may have been renewed on the way).
pub async fn load_library(
    app: &AppHandle,
    http: &reqwest::Client,
    token: WebToken,
) -> AppResult<(Library, WebToken)> {
    let mut s = WebSession {
        app,
        http,
        token,
        last: None,
    };
    let lib = read_library(&mut s).await?;
    Ok((lib, s.token))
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

    #[test]
    fn capture_parsing() {
        let (a, h) = parse_capture(r#"{"api":{"t":"AAA","e":1700000000000},"hdr":"BBB"}"#);
        let a = a.unwrap();
        assert_eq!(a.access, "AAA");
        assert_eq!(a.expires_ms, 1_700_000_000_000);
        assert_eq!(h.unwrap().access, "BBB");
        let (a, h) = parse_capture(r#"{"api":null,"hdr":null}"#);
        assert!(a.is_none() && h.is_none());
        let (a, h) = parse_capture("null");
        assert!(a.is_none() && h.is_none());
        let (a, h) = parse_capture("not json");
        assert!(a.is_none() && h.is_none());
    }

    #[test]
    fn token_freshness_and_redaction() {
        let t = WebToken {
            access: "secret-value".into(),
            expires_ms: now_ms() + 10 * 60_000,
        };
        assert!(t.fresh());
        assert!(!format!("{t:?}").contains("secret-value"));
        let old = WebToken {
            access: "x".into(),
            expires_ms: now_ms() + 1_000,
        };
        assert!(!old.fresh());
        let unknown = WebToken {
            access: "x".into(),
            expires_ms: 0,
        };
        assert!(unknown.fresh());
    }

    #[test]
    fn backoff_bounds() {
        assert!(backoff(None) >= Duration::from_secs(2));
        assert!(backoff(Some(0)) >= Duration::from_secs(2));
        assert!(backoff(Some(999)) < Duration::from_secs(47));
    }
}
