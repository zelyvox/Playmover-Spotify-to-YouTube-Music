//! In-app YouTube Music sign-in.
//!
//! A separate app window shows music.youtube.com with its own WebView2
//! profile (`ytm-webview` in the app's local data folder). The user signs in
//! there normally; we poll the window's cookie store until a signed-in
//! session appears, check it with an account call, then close the window.
//! The same profile lets us silently refresh rotated cookies later.
//! We never read cookies from the user's own browsers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::auth::{BrowserAuth, ORIGIN};
use super::client::YtmClient;
use super::google_domains::REGIONAL_SIGN_IN;
use crate::error::{AppError, AppResult};
use crate::model::YtmAccount;

pub const LOGIN_LABEL: &str = "ytm-login";
const HIDDEN_PREFIX: &str = "ytm-refresh";
const POLL: Duration = Duration::from_millis(1500);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// At most one account check per this interval once a session cookie shows up.
const ACCOUNT_EVERY: Duration = Duration::from_secs(10);
/// How long we wait for a stale login window to go away.
const STALE_WAIT: Duration = Duration::from_secs(2);
/// Polls we wait for the page to say which account it shows.
const INDEX_TRIES: u32 = 5;
/// The page's own index of the Google account it shows (`x-goog-authuser`).
const READ_INDEX: &str = r#"(() => {
  try {
    return window.ytcfg.get("LOGGED_IN") ? String(window.ytcfg.get("SESSION_INDEX")) : "";
  } catch {
    return "";
  }
})()"#;

/// Hidden windows get a fresh label each time, so a slow close never collides.
static HIDDEN_SEQ: AtomicU64 = AtomicU64::new(0);
/// Bumped by every `login` call; an older loop sees it change and stops.
static LOGIN_SEQ: AtomicU64 = AtomicU64::new(0);

/// Hosts the sign-in window may navigate to (top-level), any path. Exact
/// matches only. No host here serves pages users can fill with links.
const ALLOWED_HOSTS: &[&str] = &[
    "music.youtube.com",
    "accounts.youtube.com",
    "consent.youtube.com",
    "consent.google.com",
    "accounts.google.com",
    "gds.google.com",
];

/// youtube.com itself is full of user content (descriptions, comments,
/// `/redirect` links), so only its sign-in hand-off paths are allowed.
const YOUTUBE_HOSTS: &[&str] = &["www.youtube.com", "youtube.com"];
const YOUTUBE_PATHS: &[&str] = &["/signin", "/accounts/"];

/// Navigation allow-list for the sign-in window: https on the default port,
/// one of the exact hosts above, a Google regional sign-in host from Google's
/// own domain list, or a youtube.com sign-in path.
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
    YOUTUBE_HOSTS.contains(&host) && YOUTUBE_PATHS.iter().any(|p| url.path().starts_with(p))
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
        .join("ytm-webview");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// The UA the WebView2 engine itself reports, so our API calls look like the
/// same browser that holds the session.
pub fn webview_user_agent() -> String {
    let edge = tauri::webview_version().unwrap_or_else(|_| "131.0.0.0".into());
    let major = edge.split('.').next().unwrap_or("131");
    format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36 Edg/{edge}"
    )
}

fn origin_url() -> AppResult<url::Url> {
    ORIGIN
        .parse()
        .map_err(|_| AppError::Input("bad origin url".into()))
}

fn build_window(
    app: &AppHandle,
    label: &str,
    visible: bool,
    start: url::Url,
) -> AppResult<WebviewWindow> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::External(start))
        .title("YouTube Music")
        .inner_size(980.0, 760.0)
        .visible(visible)
        .data_directory(profile_dir(app)?)
        .user_agent(&webview_user_agent())
        // Stay on the sign-in hosts; anything else opens nowhere.
        .on_navigation(|u| u.as_str() == "about:blank" || allowed_host(u))
        // Nothing is ever saved to disk from this window.
        .on_download(|_, _| false)
        .build()
        .map_err(|e| AppError::Storage(format!("could not open the sign-in window ({e})")))
}

/// Cookie domain applies to youtube.com (host-only cookies come from the URL itself).
fn youtube_domain(domain: Option<&str>) -> bool {
    match domain {
        None => true,
        Some(d) => {
            let d = d.trim_start_matches('.').to_ascii_lowercase();
            d == "youtube.com" || d.ends_with(".youtube.com")
        }
    }
}

/// Cookie header for music.youtube.com from the window's store, if a
/// signed-in session (SAPISID-type cookie) is present.
async fn read_session(win: &WebviewWindow) -> Option<String> {
    let w = win.clone();
    let url = origin_url().ok()?;
    let cookies = tokio::task::spawn_blocking(move || w.cookies_for_url(url).ok())
        .await
        .ok()
        .flatten()?;
    let cookies: Vec<_> = cookies
        .into_iter()
        .filter(|c| youtube_domain(c.domain()))
        .collect();
    let signed_in = cookies.iter().any(|c| {
        (c.name() == "SAPISID" || c.name() == "__Secure-3PAPISID") && !c.value().is_empty()
    });
    if !signed_in {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let header = cookies
        .iter()
        .filter(|c| seen.insert(c.name().to_string()))
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    Some(header)
}

/// The callback value is JSON (a string); only a short number is accepted.
fn parse_index(raw: &str) -> Option<String> {
    let s: String = serde_json::from_str(raw).ok()?;
    let valid = (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    valid.then_some(s)
}

/// Index of the account the page is signed in with; None while it is not
/// signed in, still loading, or does not say.
async fn read_index(win: &WebviewWindow) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    let tx = std::sync::Mutex::new(Some(tx));
    win.eval_with_callback(READ_INDEX, move |s| {
        if let Some(tx) = tx.lock().ok().and_then(|mut g| g.take()) {
            let _ = tx.send(s);
        }
    })
    .ok()?;
    let raw = tokio::time::timeout(Duration::from_secs(3), rx)
        .await
        .ok()?
        .ok()?;
    parse_index(&raw)
}

fn auth_from(cookie: String, authuser: String) -> BrowserAuth {
    BrowserAuth {
        cookie,
        authuser,
        user_agent: webview_user_agent(),
    }
}

/// Wait until no window with `label` is registered any more.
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

/// Open the sign-in window and wait until the user has signed in.
pub async fn login(
    app: &AppHandle,
    http: &reqwest::Client,
) -> AppResult<(BrowserAuth, YtmAccount)> {
    let seq = LOGIN_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(stale) = app.get_webview_window(LOGIN_LABEL) {
        let _ = stale.destroy();
        wait_gone(app, LOGIN_LABEL).await?;
    }
    let win = build_window(app, LOGIN_LABEL, true, origin_url()?)?;
    let started = Instant::now();
    let mut last_check: Option<Instant> = None;
    let mut index_misses = 0;
    loop {
        // Closed by the user, or replaced by a newer sign-in: this loop is done.
        if LOGIN_SEQ.load(Ordering::SeqCst) != seq || app.get_webview_window(LOGIN_LABEL).is_none()
        {
            return Err(AppError::Cancelled);
        }
        if started.elapsed() > LOGIN_TIMEOUT {
            let _ = win.destroy();
            return Err(AppError::Auth("sign-in timed out".into()));
        }
        let on_music = win
            .url()
            .ok()
            .and_then(|u| u.host_str().map(String::from))
            .as_deref()
            == Some("music.youtube.com");
        let due = last_check.is_none_or(|t| t.elapsed() >= ACCOUNT_EVERY);
        if on_music
            && due
            && let Some(cookie) = read_session(&win).await
        {
            let index = read_index(&win).await;
            if index.is_none() && index_misses < INDEX_TRIES {
                index_misses += 1;
                tokio::time::sleep(POLL).await;
                continue;
            }
            last_check = Some(Instant::now());
            // A page that never says falls back to the first account.
            let auth = auth_from(cookie, index.unwrap_or_else(|| "0".into()));
            let client = YtmClient::new(http.clone(), Some(auth.clone()));
            if let Ok(account) = client.account().await {
                let _ = win.destroy();
                return Ok((auth, account));
            }
        }
        tokio::time::sleep(POLL).await;
    }
}

pub fn cancel(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LOGIN_LABEL) {
        let _ = w.destroy();
    }
}

/// Re-read cookies from the saved profile in a hidden window (Google rotates
/// some session cookies). Returns None if the profile is no longer signed in.
/// `authuser` is the account chosen at sign-in: a refresh never switches it.
pub async fn refresh(app: &AppHandle, authuser: &str) -> AppResult<Option<BrowserAuth>> {
    let win = build_window(app, &hidden_label(), false, origin_url()?)?;
    // Give the page time to load and rotate cookies.
    let mut result = None;
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(1000)).await;
        if let Some(c) = read_session(&win).await {
            result = Some(auth_from(c, authuser.into()));
            // One more beat so a rotation in flight lands.
            tokio::time::sleep(Duration::from_millis(1500)).await;
            if let Some(c2) = read_session(&win).await {
                result = Some(auth_from(c2, authuser.into()));
            }
            break;
        }
    }
    let _ = win.destroy();
    Ok(result)
}

/// Sign the in-app profile out (clear all of its browsing data).
pub async fn sign_out(app: &AppHandle) -> AppResult<()> {
    if let Some(w) = app.get_webview_window(LOGIN_LABEL) {
        let _ = w.destroy();
    }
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
            "could not clear the YouTube Music sign-in data".into(),
        )),
    }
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
            "https://music.youtube.com/",
            "https://www.youtube.com/signin?action_handle_signin=true",
            "https://youtube.com/signin",
            "https://www.youtube.com/accounts/SetSID",
            "https://accounts.youtube.com/accounts/SetSID",
            "https://consent.youtube.com/m",
            "https://consent.google.com/",
            "https://accounts.google.com/ServiceLogin",
            "https://gds.google.com/web/chip",
            "https://accounts.google.com.tr/",
            "https://accounts.google.de/",
            "https://accounts.google.co.uk/",
            "https://accounts.google.com.br/accounts/SetSID",
        ] {
            assert!(ok(u), "{u} should be allowed");
        }
        for u in [
            "http://music.youtube.com/",
            "http://accounts.google.com/",
            "https://accounts.google.evil.example/",
            "https://accounts.google.com.evil.example/",
            "https://sites.google.com/",
            "https://google.com/",
            "https://evil.youtube.com/",
            "https://youtube.com.evil.example/",
            "https://accounts.google.community/",
            "https://accounts.google.com:8443/",
            "https://lh3.googleusercontent.com/",
            "file:///C:/Windows/",
            // Not Google's: com.de / co.at are privately registered.
            "https://accounts.google.com.de/",
            "https://accounts.google.co.at/",
            "https://accounts.google.zz/",
            // User content on youtube.com.
            "https://www.youtube.com/redirect?q=https://evil.example/",
            "https://www.youtube.com/watch?v=x",
            "https://www.youtube.com/",
            "https://m.youtube.com/",
            "https://myaccount.google.com/",
        ] {
            assert!(!ok(u), "{u} should be blocked");
        }
    }

    #[test]
    fn account_index() {
        assert_eq!(parse_index("\"0\"").as_deref(), Some("0"));
        assert_eq!(parse_index("\"12\"").as_deref(), Some("12"));
        for raw in ["", "null", "1", "\"\"", "\"undefined\"", "\"-1\"", "\"123\"", "\"1\\r\\nx: y\""] {
            assert_eq!(parse_index(raw), None, "{raw}");
        }
    }

    #[test]
    fn cookie_domains() {
        assert!(youtube_domain(None));
        assert!(youtube_domain(Some(".youtube.com")));
        assert!(youtube_domain(Some("youtube.com")));
        assert!(youtube_domain(Some("music.youtube.com")));
        assert!(!youtube_domain(Some(".google.com")));
        assert!(!youtube_domain(Some("notyoutube.com")));
    }
}
