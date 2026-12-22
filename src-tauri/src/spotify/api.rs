//! Spotify Web API: Authorization Code + PKCE (no client secret).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::error::{AppError, AppResult};
use crate::model::{Album, Library, Playlist, SpotifyApiStatus, Track};
use crate::secrets;
use crate::ytmusic::client::{MAX_BODY, read_capped};

pub const REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";
const LISTEN_ADDR: &str = "127.0.0.1:43821";
const SCOPES: &str = "user-library-read playlist-read-private playlist-read-collaborative";
const AUTHORIZE_URL: &str = "https://accounts.spotify.com/authorize";
const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
pub(crate) const API: &str = "https://api.spotify.com/v1";
// Every stored key is also listed in `windows/hooks.nsh` (uninstall).
const KEY_CLIENT: &str = "spotify.client_id";
const KEY_TOKEN: &str = "spotify.token";
const VERIFIER_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_RETRIES: u32 = 5;

#[derive(Clone, Serialize, Deserialize)]
struct Token {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
}

/// Redacted on purpose: tokens never reach a log.
impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Token")
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------- pure helpers ----------

fn random_string(len: usize) -> String {
    let mut rng = rand::rng();
    (0..len)
        .map(|_| VERIFIER_ALPHABET[rng.random_range(0..VERIFIER_ALPHABET.len())] as char)
        .collect()
}

fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn authorize_url(client_id: &str, state: &str, challenge: &str) -> String {
    let mut u = url::Url::parse(AUTHORIZE_URL).expect("static url");
    u.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", REDIRECT_URI)
        .append_pair("state", state)
        .append_pair("scope", SCOPES)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", challenge);
    u.to_string()
}

#[derive(PartialEq)]
enum Callback {
    Code {
        code: String,
        state: String,
    },
    /// `error=` (or no code); honoured only with the matching `state`.
    Error {
        error: String,
        state: Option<String>,
    },
    /// A request to some other path (favicon etc.).
    Other,
}

/// Redacted on purpose: the code and state are one-time secrets.
impl std::fmt::Debug for Callback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Callback::Code { .. } => {
                f.write_str("Callback::Code { code: <redacted>, state: <redacted> }")
            }
            Callback::Error { error, state } => f
                .debug_struct("Callback::Error")
                .field("error", error)
                .field("state", &state.as_ref().map(|_| "<redacted>"))
                .finish(),
            Callback::Other => f.write_str("Callback::Other"),
        }
    }
}

/// What the listener does with one request.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// 404, keep waiting.
    NotOurs,
    /// 400, keep waiting (missing or wrong `state`).
    BadState,
    Code(String),
    Failed(String),
}

fn judge(cb: Callback, expected_state: &str) -> Verdict {
    match cb {
        Callback::Other => Verdict::NotOurs,
        Callback::Code { code, state } if state == expected_state => Verdict::Code(code),
        Callback::Error {
            error,
            state: Some(state),
        } if state == expected_state => Verdict::Failed(error),
        _ => Verdict::BadState,
    }
}

/// Parse the HTTP request line, e.g. `GET /callback?code=x&state=y HTTP/1.1`.
fn parse_callback(request: &str) -> Callback {
    let line = request.lines().next().unwrap_or("");
    let mut parts = line.split_whitespace();
    if parts.next() != Some("GET") {
        return Callback::Other;
    }
    let target = parts.next().unwrap_or("");
    let Ok(u) = url::Url::parse(&format!("http://127.0.0.1{target}")) else {
        return Callback::Other;
    };
    if u.path() != "/callback" {
        return Callback::Other;
    }
    let mut code = None;
    let mut state = None;
    let mut error = None;
    for (k, v) in u.query_pairs() {
        match &*k {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }
    if let Some(error) = error {
        return Callback::Error { error, state };
    }
    match (code, state) {
        (Some(code), Some(state)) => Callback::Code { code, state },
        (_, state) => Callback::Error {
            error: "missing_code".into(),
            state,
        },
    }
}

const DONE_PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><title>Playmover</title></head>\
<body style=\"font-family:sans-serif;text-align:center;margin-top:20vh\">\
<h2>Playmover</h2><p>You can close this tab. / Bu sekmeyi kapatabilirsin.</p></body></html>";

const BAD_STATE_PAGE: &str = "<!doctype html><html><head><meta charset=\"utf-8\"><title>Playmover</title></head>\
<body style=\"font-family:sans-serif;text-align:center;margin-top:20vh\">\
<h2>Playmover</h2><p>This login link does not belong to the running login. / Bu giriş bağlantısı süren girişe ait değil.</p></body></html>";

fn track_from_json(t: &Value) -> Option<Track> {
    if t.is_null() || t.get("is_local").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    if let Some(kind) = t.get("type").and_then(Value::as_str)
        && kind != "track"
    {
        return None;
    }
    let title = t.get("name").and_then(Value::as_str)?.to_string();
    let artists = t
        .get("artists")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("name").and_then(Value::as_str).map(String::from))
                .collect()
        })
        .unwrap_or_default();
    Some(Track {
        title,
        artists,
        album: t
            .pointer("/album/name")
            .and_then(Value::as_str)
            .map(String::from),
        duration_ms: t.get("duration_ms").and_then(Value::as_u64),
        isrc: t
            .pointer("/external_ids/isrc")
            .and_then(Value::as_str)
            .map(String::from),
        uri: t.get("uri").and_then(Value::as_str).map(String::from),
    })
}

/// Playlist item: new `item` field, falling back to the deprecated `track`.
fn item_track(it: &Value) -> Option<Track> {
    let t = match it.get("item") {
        Some(v) if !v.is_null() => v,
        _ => it.get("track")?,
    };
    track_from_json(t)
}

/// URL of the next page, or None when the listing is finished. Only an
/// https URL on api.spotify.com is followed (it gets our bearer token).
fn next_page(page: &Value) -> Option<String> {
    let raw = page
        .get("next")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())?;
    let u = url::Url::parse(raw).ok()?;
    (u.scheme() == "https" && u.host_str() == Some("api.spotify.com") && u.port().is_none())
        .then(|| raw.to_string())
}

// ---------- token / session ----------

fn load_token() -> AppResult<Option<Token>> {
    match secrets::get(KEY_TOKEN)? {
        Some(raw) => Ok(Some(serde_json::from_str(&raw).map_err(|_| {
            AppError::Storage("stored Spotify session is damaged; log in again".into())
        })?)),
        None => Ok(None),
    }
}

fn save_token(t: &Token) -> AppResult<()> {
    let raw = serde_json::to_string(t)
        .map_err(|_| AppError::Storage("could not encode session".into()))?;
    secrets::set(KEY_TOKEN, &raw)
}

fn token_from_response(v: &Value, old_refresh: Option<&str>) -> AppResult<Token> {
    let access = v
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Auth("Spotify did not return an access token".into()))?;
    let refresh = v
        .get("refresh_token")
        .and_then(Value::as_str)
        .or(old_refresh)
        .ok_or_else(|| AppError::Auth("Spotify did not return a refresh token".into()))?;
    let ttl = v.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
    Ok(Token {
        access_token: access.into(),
        refresh_token: refresh.into(),
        expires_at: now_secs() + ttl,
    })
}

async fn token_request(http: &reqwest::Client, form: &[(&str, &str)]) -> AppResult<Value> {
    let resp = http.post(TOKEN_URL).form(form).send().await?;
    let status = resp.status();
    let body: Value = match read_capped(resp, MAX_BODY).await {
        Ok(b) => serde_json::from_slice(&b).unwrap_or(Value::Null),
        Err(_) => Value::Null,
    };
    if status.is_success() {
        Ok(body)
    } else if status.as_u16() == 400 || status.as_u16() == 401 {
        Err(AppError::Auth(
            "Spotify rejected the login or session; please log in again".into(),
        ))
    } else {
        Err(AppError::Network(format!(
            "Spotify token endpoint returned HTTP {}",
            status.as_u16()
        )))
    }
}

/// One authenticated GET against api.spotify.com: retries (401, 429) are the
/// reader's own business; any other status comes back with its body.
pub(crate) trait Reader {
    async fn get_raw(&mut self, url: &str) -> AppResult<(u16, Value)>;

    async fn get(&mut self, url: &str) -> AppResult<Value> {
        let (status, body) = self.get_raw(url).await?;
        match status {
            200..=299 => Ok(body),
            401 | 403 => Err(AppError::Auth(
                "Spotify denied access; please log in again".into(),
            )),
            s => Err(AppError::Network(format!("Spotify returned HTTP {s}"))),
        }
    }
}

struct Session<'a> {
    http: &'a reqwest::Client,
    client_id: String,
    token: Token,
}

impl<'a> Session<'a> {
    async fn open(http: &'a reqwest::Client) -> AppResult<Session<'a>> {
        let client_id = secrets::get(KEY_CLIENT)?
            .ok_or_else(|| AppError::Auth("not logged in to Spotify".into()))?;
        let token =
            load_token()?.ok_or_else(|| AppError::Auth("not logged in to Spotify".into()))?;
        let mut s = Session {
            http,
            client_id,
            token,
        };
        if s.token.expires_at <= now_secs() + 30 {
            s.refresh().await?;
        }
        Ok(s)
    }

    async fn refresh(&mut self) -> AppResult<()> {
        let v = token_request(
            self.http,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &self.token.refresh_token),
                ("client_id", &self.client_id),
            ],
        )
        .await?;
        self.token = token_from_response(&v, Some(&self.token.refresh_token))?;
        save_token(&self.token)
    }
}

impl Reader for Session<'_> {
    /// GET with 401 -> refresh once, 429 -> Retry-After, dropped connection or
    /// 5xx -> a short wait (max 5 retries together).
    /// Returns the status and body for any other response.
    async fn get_raw(&mut self, url: &str) -> AppResult<(u16, Value)> {
        let mut retries = 0;
        let mut refreshed = false;
        loop {
            let sent = self
                .http
                .get(url)
                .bearer_auth(&self.token.access_token)
                .send()
                .await;
            let resp = match sent {
                Ok(r) if r.status().is_server_error() && retries < MAX_RETRIES => None,
                Ok(r) => Some(r),
                Err(_) if retries < MAX_RETRIES => None,
                Err(e) => return Err(e.into()),
            };
            // A dropped connection or a 5xx: one hiccup must not end the read.
            let Some(resp) = resp else {
                retries += 1;
                tokio::time::sleep(Duration::from_secs(retries.into())).await;
                continue;
            };
            let status = resp.status().as_u16();
            if status == 401 && !refreshed {
                refreshed = true;
                self.refresh().await?;
                continue;
            }
            if status == 429 {
                if retries >= MAX_RETRIES {
                    return Err(AppError::Network(
                        "Spotify is rate limiting requests; try again later".into(),
                    ));
                }
                retries += 1;
                let wait = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(1)
                    .clamp(1, 120);
                tokio::time::sleep(Duration::from_secs(wait)).await;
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

// ---------- public API ----------

pub async fn login(
    http: &reqwest::Client,
    client_id: &str,
    open_url: impl Fn(&str) -> AppResult<()>,
) -> AppResult<SpotifyApiStatus> {
    let client_id = client_id.trim();
    if client_id.is_empty() {
        return Err(AppError::Input("enter your Spotify client ID first".into()));
    }
    let verifier = random_string(64);
    let state = random_string(24);
    let url = authorize_url(client_id, &state, &challenge_for(&verifier));

    let listener = TcpListener::bind(LISTEN_ADDR).await.map_err(|_| {
        AppError::Input(
            "port 43821 is busy (another Playmover login running?); close it and try again".into(),
        )
    })?;
    open_url(&url)?;

    let code = tokio::time::timeout(LOGIN_TIMEOUT, wait_for_callback(&listener, &state))
        .await
        .map_err(|_| AppError::Auth("login timed out after 5 minutes".into()))??;
    drop(listener);

    let v = token_request(
        http,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", REDIRECT_URI),
            ("client_id", client_id),
            ("code_verifier", &verifier),
        ],
    )
    .await?;
    let token = token_from_response(&v, None)?;
    secrets::set(KEY_CLIENT, client_id)?;
    save_token(&token)?;
    status(http).await
}

/// `/callback` requests with a wrong or missing `state` accepted before
/// giving up. Only those count: empty connections and other paths cannot
/// end the login (LOGIN_TIMEOUT bounds them), so a page or local process
/// poking the port cannot make a real login fail early.
const MAX_BAD_CALLBACKS: usize = 50;
const READ_TIMEOUT: Duration = Duration::from_secs(1);

async fn wait_for_callback(listener: &TcpListener, expected_state: &str) -> AppResult<String> {
    let mut bad_callbacks = 0usize;
    loop {
        if bad_callbacks >= MAX_BAD_CALLBACKS {
            return Err(AppError::Auth(
                "too many invalid login callbacks on port 43821; try again".into(),
            ));
        }
        let (mut sock, _) = listener
            .accept()
            .await
            .map_err(|_| AppError::Network("local login server failed".into()))?;
        let mut buf = vec![0u8; 8192];
        let n = match tokio::time::timeout(READ_TIMEOUT, sock.read(&mut buf)).await {
            Ok(Ok(n)) => n,
            _ => continue,
        };
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let verdict = judge(parse_callback(&req), expected_state);
        let (status_line, body) = match verdict {
            Verdict::NotOurs => ("404 Not Found", ""),
            Verdict::BadState => ("400 Bad Request", BAD_STATE_PAGE),
            _ => ("200 OK", DONE_PAGE),
        };
        let resp = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = sock.write_all(resp.as_bytes()).await;
        let _ = sock.shutdown().await;
        match verdict {
            // Not for us, or not from this login attempt: keep waiting.
            Verdict::NotOurs => continue,
            Verdict::BadState => {
                bad_callbacks += 1;
                continue;
            }
            Verdict::Failed(e) if e == "access_denied" => {
                return Err(AppError::Auth("you declined access on Spotify".into()));
            }
            Verdict::Failed(_) => return Err(AppError::Auth("Spotify login failed".into())),
            Verdict::Code(code) => return Ok(code),
        }
    }
}

pub async fn status(http: &reqwest::Client) -> AppResult<SpotifyApiStatus> {
    let client_id = secrets::get(KEY_CLIENT)?;
    if client_id.is_none() || load_token()?.is_none() {
        return Ok(SpotifyApiStatus {
            logged_in: false,
            client_id,
            display_name: None,
        });
    }
    let mut s = match Session::open(http).await {
        Ok(s) => s,
        Err(AppError::Auth(_)) => {
            return Ok(SpotifyApiStatus {
                logged_in: false,
                client_id,
                display_name: None,
            });
        }
        Err(e) => return Err(e),
    };
    match s.get(&format!("{API}/me")).await {
        Ok(me) => Ok(SpotifyApiStatus {
            logged_in: true,
            client_id,
            display_name: me
                .get("display_name")
                .and_then(Value::as_str)
                .map(String::from),
        }),
        Err(AppError::Auth(_)) => Ok(SpotifyApiStatus {
            logged_in: false,
            client_id,
            display_name: None,
        }),
        Err(e) => Err(e),
    }
}

pub fn logout() -> AppResult<()> {
    secrets::delete(KEY_TOKEN)?;
    secrets::delete(KEY_CLIENT)
}

/// `album` object of `/me/albums` → `Album`.
fn album_from_json(a: &Value) -> Option<Album> {
    let title = a.get("name").and_then(Value::as_str)?.trim();
    if title.is_empty() {
        return None;
    }
    let artists: Vec<String> = a
        .get("artists")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| x.get("name").and_then(Value::as_str))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if artists.is_empty() {
        return None;
    }
    Some(Album {
        title: title.to_string(),
        artists,
        uri: a.get("uri").and_then(Value::as_str).map(String::from),
    })
}

pub async fn load_library(http: &reqwest::Client) -> AppResult<Library> {
    let mut s = Session::open(http).await?;
    read_library(&mut s).await
}

/// Liked songs, saved albums and every playlist (with its tracks) of the
/// account behind `s`.
pub(crate) async fn read_library<R: Reader>(s: &mut R) -> AppResult<Library> {
    let mut lib = Library::default();

    let mut next = Some(format!("{API}/me/tracks?limit=50&offset=0"));
    while let Some(url) = next {
        let page = s.get(&url).await?;
        for it in page
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match it.get("track").and_then(track_from_json) {
                Some(t) => lib.liked.push(t),
                None => lib.skipped += 1,
            }
        }
        next = next_page(&page);
    }

    let mut next = Some(format!("{API}/me/albums?limit=50&offset=0"));
    while let Some(url) = next {
        let page = s.get(&url).await?;
        for it in page
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match it.get("album").and_then(album_from_json) {
                Some(a) => lib.albums.push(a),
                None => lib.skipped += 1,
            }
        }
        next = next_page(&page);
    }

    let mut metas: Vec<(String, String, Option<String>, Option<String>)> = Vec::new();
    let mut next = Some(format!("{API}/me/playlists?limit=50"));
    while let Some(url) = next {
        let page = s.get(&url).await?;
        for p in page
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(id) = p.get("id").and_then(Value::as_str) {
                let name = p
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Untitled")
                    .to_string();
                let owner = p
                    .pointer("/owner/display_name")
                    .and_then(Value::as_str)
                    .map(String::from);
                let image = super::cover_url(p.get("images"));
                metas.push((id.to_string(), name, owner, image));
            }
        }
        next = next_page(&page);
    }

    for (id, name, owner, image) in metas {
        let mut tracks = Vec::new();
        let mut next = Some(format!("{API}/playlists/{id}/items?limit=100"));
        let mut forbidden = false;
        while let Some(url) = next {
            let (status, page) = s.get_raw(&url).await?;
            match status {
                200..=299 => {}
                403 | 404 => {
                    forbidden = true;
                    break;
                }
                401 => {
                    return Err(AppError::Auth(
                        "Spotify denied access; please log in again".into(),
                    ));
                }
                code => return Err(AppError::Network(format!("Spotify returned HTTP {code}"))),
            }
            for it in page
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                match item_track(it) {
                    Some(t) => tracks.push(t),
                    None => lib.skipped += 1,
                }
            }
            next = next_page(&page);
        }
        if forbidden {
            lib.skipped += 1;
            continue;
        }
        lib.playlists.push(Playlist {
            id,
            name,
            owner,
            tracks,
            image,
        });
    }
    Ok(lib)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    async fn send(addr: std::net::SocketAddr, req: &str) {
        if let Ok(mut s) = tokio::net::TcpStream::connect(addr).await {
            let _ = s.write_all(req.as_bytes()).await;
            let mut sink = Vec::new();
            let _ = s.read_to_end(&mut sink).await;
        }
    }

    #[tokio::test]
    async fn callback_ignores_noise_then_takes_the_code() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let clients = tokio::spawn(async move {
            for _ in 0..60 {
                // Connect and close at once: an empty request.
                if let Ok(mut s) = tokio::net::TcpStream::connect(addr).await {
                    let _ = s.shutdown().await;
                }
            }
            send(addr, "GET /favicon.ico HTTP/1.1\r\n\r\n").await;
            send(addr, "GET /callback?code=ok&state=state123 HTTP/1.1\r\n\r\n").await;
        });
        let r = tokio::time::timeout(
            Duration::from_secs(20),
            wait_for_callback(&listener, "state123"),
        )
        .await
        .expect("must not hang");
        assert_eq!(r.unwrap(), "ok");
        clients.abort();
    }

    #[tokio::test]
    async fn callback_gives_up_after_50_bad_states() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let clients = tokio::spawn(async move {
            for _ in 0..60 {
                send(addr, "GET /callback?code=x&state=wrong HTTP/1.1\r\n\r\n").await;
            }
        });
        let r = tokio::time::timeout(
            Duration::from_secs(20),
            wait_for_callback(&listener, "state123"),
        )
        .await
        .expect("must not hang");
        assert!(matches!(r, Err(AppError::Auth(_))));
        clients.abort();
    }

    #[test]
    fn rfc7636_vector() {
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let v = random_string(64);
        assert_eq!(v.len(), 64);
        assert!(v.bytes().all(|b| VERIFIER_ALPHABET.contains(&b)));
    }

    #[test]
    fn authorize() {
        let u = url::Url::parse(&authorize_url("cid", "st", "ch")).unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(u.host_str(), Some("accounts.spotify.com"));
        assert_eq!(q["client_id"], "cid");
        assert_eq!(q["response_type"], "code");
        assert_eq!(q["redirect_uri"], REDIRECT_URI);
        assert_eq!(q["code_challenge_method"], "S256");
        assert_eq!(q["code_challenge"], "ch");
        assert_eq!(q["state"], "st");
        assert_eq!(q["scope"], SCOPES);
    }

    #[test]
    fn callback() {
        assert_eq!(
            parse_callback("GET /callback?code=abc%20d&state=xyz HTTP/1.1\r\nHost: x\r\n\r\n"),
            Callback::Code {
                code: "abc d".into(),
                state: "xyz".into()
            }
        );
        assert_eq!(
            parse_callback("GET /callback?error=access_denied&state=x HTTP/1.1"),
            Callback::Error {
                error: "access_denied".into(),
                state: Some("x".into())
            }
        );
        assert_eq!(parse_callback("GET /favicon.ico HTTP/1.1"), Callback::Other);
        assert_eq!(parse_callback("POST /callback HTTP/1.1"), Callback::Other);
    }

    #[test]
    fn callback_state_rules() {
        let j = |req: &str| judge(parse_callback(req), "good");
        assert_eq!(
            j("GET /callback?code=c&state=good HTTP/1.1"),
            Verdict::Code("c".into())
        );
        assert_eq!(
            j("GET /callback?code=c&state=bad HTTP/1.1"),
            Verdict::BadState
        );
        assert_eq!(j("GET /callback?code=c HTTP/1.1"), Verdict::BadState);
        // error= counts only with the matching state
        assert_eq!(
            j("GET /callback?error=access_denied&state=good HTTP/1.1"),
            Verdict::Failed("access_denied".into())
        );
        assert_eq!(
            j("GET /callback?error=access_denied&state=bad HTTP/1.1"),
            Verdict::BadState
        );
        assert_eq!(
            j("GET /callback?error=access_denied HTTP/1.1"),
            Verdict::BadState
        );
        assert_eq!(j("GET /callback HTTP/1.1"), Verdict::BadState);
        assert_eq!(
            j("GET /callback?state=good HTTP/1.1"),
            Verdict::Failed("missing_code".into())
        );
        assert_eq!(j("GET /favicon.ico HTTP/1.1"), Verdict::NotOurs);
    }

    #[test]
    fn debug_is_redacted() {
        let t = Token {
            access_token: "AT-secret".into(),
            refresh_token: "RT-secret".into(),
            expires_at: 5,
        };
        let s = format!("{t:?}");
        assert!(!s.contains("secret") && s.contains("expires_at"));
        let c = Callback::Code {
            code: "code-secret".into(),
            state: "state-secret".into(),
        };
        assert!(!format!("{c:?}").contains("secret"));
        let e = Callback::Error {
            error: "access_denied".into(),
            state: Some("state-secret".into()),
        };
        assert!(!format!("{e:?}").contains("secret"));
    }

    #[test]
    fn track_conversion() {
        let t = json!({"type":"track","name":"N","artists":[{"name":"A"},{"name":"B"}],"album":{"name":"Al"},
            "duration_ms":1234,"uri":"spotify:track:1","external_ids":{"isrc":"US123"},"is_local":false});
        let tr = track_from_json(&t).unwrap();
        assert_eq!(tr.artists, vec!["A", "B"]);
        assert_eq!(tr.isrc.as_deref(), Some("US123"));
        assert_eq!(tr.duration_ms, Some(1234));
        assert!(track_from_json(&Value::Null).is_none());
        assert!(track_from_json(&json!({"name":"x","is_local":true})).is_none());
        assert!(track_from_json(&json!({"type":"episode","name":"x"})).is_none());
    }

    #[test]
    fn item_conversion() {
        let new = json!({"item":{"type":"track","name":"New","artists":[]}});
        let old = json!({"item":null,"track":{"type":"track","name":"Old","artists":[]}});
        let gone = json!({"item":null,"track":null});
        assert_eq!(item_track(&new).unwrap().title, "New");
        assert_eq!(item_track(&old).unwrap().title, "Old");
        assert!(item_track(&gone).is_none());
    }

    #[test]
    fn pagination_stop() {
        let next = "https://api.spotify.com/v1/me/tracks?offset=50&limit=50";
        assert_eq!(next_page(&json!({ "next": next })).as_deref(), Some(next));
        assert!(next_page(&json!({"next":"https://x/y"})).is_none());
        assert!(next_page(&json!({"next":"http://api.spotify.com/v1/me/tracks"})).is_none());
        assert!(next_page(&json!({"next":"https://api.spotify.com.evil.example/v1"})).is_none());
        assert!(next_page(&json!({"next":"not a url"})).is_none());
        assert!(next_page(&json!({"next":null})).is_none());
        assert!(next_page(&json!({})).is_none());
    }

    #[test]
    fn token_parse() {
        let t =
            token_from_response(&json!({"access_token":"a","expires_in":10}), Some("old")).unwrap();
        assert_eq!(t.refresh_token, "old");
        let t = token_from_response(
            &json!({"access_token":"a","refresh_token":"new"}),
            Some("old"),
        )
        .unwrap();
        assert_eq!(t.refresh_token, "new");
        assert!(token_from_response(&json!({"access_token":"a"}), None).is_err());
    }
}
