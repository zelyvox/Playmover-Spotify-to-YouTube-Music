//! Browser-header authentication for YouTube Music InnerTube.
//!
//! The user pastes the request headers of a logged-in music.youtube.com
//! request (Firefox "Raw" view, Chrome "name: value" lines, Chrome's
//! alternating name/value lines, or a "Copy as cURL" command). We keep only
//! what is needed: the cookie, x-goog-authuser and the user agent. Requests
//! are signed with SAPISIDHASH, derived from the SAPISID cookie.

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::error::{AppError, AppResult};

pub const ORIGIN: &str = "https://music.youtube.com";
const DEFAULT_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0";

/// What we store (in the keyring, as JSON). Debug is redacted on purpose.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct BrowserAuth {
    pub cookie: String,
    pub authuser: String,
    pub user_agent: String,
}

impl std::fmt::Debug for BrowserAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrowserAuth")
            .field("cookie", &"<redacted>")
            .field("authuser", &self.authuser)
            .finish()
    }
}

impl BrowserAuth {
    /// The SAPISID value, falling back to `__Secure-3PAPISID`.
    pub fn sapisid(&self) -> Option<String> {
        let mut secure = None;
        for part in self.cookie.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            match k.trim() {
                "SAPISID" if !v.is_empty() => return Some(v.trim().to_string()),
                "__Secure-3PAPISID" if !v.is_empty() => secure = Some(v.trim().to_string()),
                _ => {}
            }
        }
        secure
    }
}

/// `SAPISIDHASH {ts}_{sha1("{ts} {sapisid} {origin}")}`.
pub fn sapisidhash(sapisid: &str, ts: u64, origin: &str) -> String {
    let mut h = Sha1::new();
    h.update(format!("{ts} {sapisid} {origin}").as_bytes());
    format!("SAPISIDHASH {ts}_{}", hex::encode(h.finalize()))
}

/// Parse pasted headers into a `BrowserAuth`. Errors never echo the input.
pub fn parse_raw_headers(raw: &str) -> AppResult<BrowserAuth> {
    let pairs = if raw.trim_start().starts_with("curl ") {
        parse_curl(raw)
    } else {
        parse_lines(raw)
    };
    let mut cookie = None;
    let mut authuser = None;
    let mut ua = None;
    for (name, value) in pairs {
        match name.to_ascii_lowercase().as_str() {
            "cookie" => cookie = Some(value),
            "x-goog-authuser" => authuser = Some(value),
            "user-agent" => ua = Some(value),
            _ => {}
        }
    }
    let cookie = cookie
        .filter(|c| !c.trim().is_empty())
        .ok_or_else(|| AppError::Input("No Cookie header found. Copy the request headers of a music.youtube.com request (filter: browse).".into()))?;
    let auth = BrowserAuth {
        cookie: cookie.trim().to_string(),
        authuser: authuser
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| "0".into()),
        user_agent: ua
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| DEFAULT_UA.into()),
    };
    if auth.sapisid().is_none() {
        return Err(AppError::Input(
            "The cookie has no SAPISID. Make sure you are logged in to music.youtube.com and copied a request to music.youtube.com.".into(),
        ));
    }
    Ok(auth)
}

/// "name: value" lines, or alternating "name" / "value" lines (Chrome).
fn parse_lines(raw: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let colon_lines = lines.iter().filter(|l| is_header_line(l)).count();
    let mut out = Vec::new();
    if colon_lines * 2 >= lines.len() {
        for l in lines {
            if l.starts_with("GET ") || l.starts_with("POST ") || l.starts_with("HTTP/") {
                continue;
            }
            // HTTP/2 pseudo headers (":authority: x") have a leading colon.
            let l = l.strip_prefix(':').unwrap_or(l);
            if let Some((k, v)) = l.split_once(':') {
                out.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    } else {
        let mut it = lines.into_iter();
        while let (Some(k), Some(v)) = (it.next(), it.next()) {
            out.push((
                k.trim_end_matches(':').trim().to_string(),
                v.trim().to_string(),
            ));
        }
    }
    out
}

fn is_header_line(l: &str) -> bool {
    let l = l.strip_prefix(':').unwrap_or(l);
    match l.split_once(':') {
        Some((k, _)) => {
            !k.is_empty()
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        None => false,
    }
}

/// `curl 'url' -H 'name: value' -b 'cookie' ...` (bash or cmd quoting).
fn parse_curl(raw: &str) -> Vec<(String, String)> {
    let joined = raw
        .replace("\\\r\n", " ")
        .replace("\\\n", " ")
        .replace("^\r\n", " ")
        .replace("^\n", " ");
    let tokens = shell_words(&joined);
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if (t == "-H" || t == "--header") && i + 1 < tokens.len() {
            if let Some((k, v)) = tokens[i + 1].split_once(':') {
                out.push((k.trim().to_string(), v.trim().to_string()));
            }
            i += 2;
        } else if (t == "-b" || t == "--cookie") && i + 1 < tokens.len() {
            out.push(("cookie".into(), tokens[i + 1].clone()));
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

/// Minimal shell-like splitter: single quotes, double quotes, cmd's ^" escapes.
fn shell_words(s: &str) -> Vec<String> {
    let s = s
        .replace("^\"", "\"")
        .replace("^^", "^")
        .replace("^%", "%")
        .replace("^&", "&");
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' => {
                if let Some(&n) = chars.peek()
                    && (n == '"' || n == '\\')
                {
                    cur.push(n);
                    chars.next();
                    continue;
                }
                cur.push(c);
            }
            Some(_) => cur.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                in_word = true;
            }
            None if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            None => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        out.push(cur);
    }
    out
}

/// Headers for one authenticated InnerTube request.
pub fn request_headers(auth: &BrowserAuth, now_secs: u64) -> AppResult<HeaderMap> {
    let sapisid = auth
        .sapisid()
        .ok_or_else(|| AppError::Auth("stored YouTube Music login has no SAPISID".into()))?;
    let mut h = HeaderMap::new();
    let mut put = |k: &'static str, v: &str| -> AppResult<()> {
        let v = HeaderValue::from_str(v)
            .map_err(|_| AppError::Auth(format!("invalid characters in header '{k}'")))?;
        h.insert(HeaderName::from_static(k), v);
        Ok(())
    };
    put("cookie", &auth.cookie)?;
    put("authorization", &sapisidhash(&sapisid, now_secs, ORIGIN))?;
    put("x-goog-authuser", &auth.authuser)?;
    put("x-origin", ORIGIN)?;
    put("origin", ORIGIN)?;
    put("user-agent", &auth.user_agent)?;
    put("accept", "*/*")?;
    put("content-type", "application/json")?;
    Ok(h)
}

/// Headers for an anonymous request (search works without login).
pub fn anonymous_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("origin", HeaderValue::from_static(ORIGIN));
    h.insert("x-origin", HeaderValue::from_static(ORIGIN));
    h.insert("user-agent", HeaderValue::from_static(DEFAULT_UA));
    h.insert("content-type", HeaderValue::from_static("application/json"));
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    const COOKIE: &str =
        "VISITOR_INFO1_LIVE=abc; SAPISID=sap/123; __Secure-3PAPISID=sec/456; SID=x";

    #[test]
    fn hash_format() {
        // sha1("1700000000 sap/123 https://music.youtube.com")
        let h = sapisidhash("sap/123", 1_700_000_000, ORIGIN);
        assert!(h.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(h.len(), "SAPISIDHASH 1700000000_".len() + 40);
        let mut s = Sha1::new();
        s.update(b"1700000000 sap/123 https://music.youtube.com");
        assert!(h.ends_with(&hex::encode(s.finalize())));
    }

    #[test]
    fn firefox_raw() {
        let raw = format!(
            "POST /youtubei/v1/browse HTTP/2\nHost: music.youtube.com\nUser-Agent: UA-test\nX-Goog-AuthUser: 1\nCookie: {COOKIE}\n"
        );
        let a = parse_raw_headers(&raw).unwrap();
        assert_eq!(a.cookie, COOKIE);
        assert_eq!(a.authuser, "1");
        assert_eq!(a.user_agent, "UA-test");
        assert_eq!(a.sapisid().as_deref(), Some("sap/123"));
    }

    #[test]
    fn chrome_h2_pseudo_and_lowercase() {
        let raw = format!(
            ":authority: music.youtube.com\n:method: POST\ncookie: {COOKIE}\nuser-agent: UA\n"
        );
        let a = parse_raw_headers(&raw).unwrap();
        assert_eq!(a.authuser, "0");
        assert_eq!(a.user_agent, "UA");
    }

    #[test]
    fn chrome_alternating_lines() {
        let raw = format!("accept\n*/*\ncookie\n{COOKIE}\nx-goog-authuser\n2\n");
        let a = parse_raw_headers(&raw).unwrap();
        assert_eq!(a.authuser, "2");
        assert_eq!(a.cookie, COOKIE);
    }

    #[test]
    fn curl_bash() {
        let raw = format!(
            "curl 'https://music.youtube.com/youtubei/v1/browse' \\\n  -H 'x-goog-authuser: 0' \\\n  -b '{COOKIE}' \\\n  -H 'user-agent: UA'"
        );
        let a = parse_raw_headers(&raw).unwrap();
        assert_eq!(a.cookie, COOKIE);
        assert_eq!(a.user_agent, "UA");
    }

    #[test]
    fn falls_back_to_secure_cookie() {
        let raw = "Cookie: a=1; __Secure-3PAPISID=sec/456\n";
        assert_eq!(
            parse_raw_headers(raw).unwrap().sapisid().as_deref(),
            Some("sec/456")
        );
    }

    #[test]
    fn missing_cookie_is_input_error_without_echo() {
        let err = parse_raw_headers("User-Agent: secret-value\n").unwrap_err();
        assert!(matches!(err, AppError::Input(_)));
        assert!(!err.to_string().contains("secret-value"));
    }

    #[test]
    fn no_sapisid_rejected() {
        assert!(parse_raw_headers("Cookie: a=1; b=2\n").is_err());
    }

    #[test]
    fn debug_is_redacted() {
        let a = parse_raw_headers(&format!("Cookie: {COOKIE}\n")).unwrap();
        assert!(!format!("{a:?}").contains("sap/123"));
    }

    #[test]
    fn headers_built() {
        let a = parse_raw_headers(&format!("Cookie: {COOKIE}\n")).unwrap();
        let h = request_headers(&a, 1_700_000_000).unwrap();
        assert!(
            h["authorization"]
                .to_str()
                .unwrap()
                .starts_with("SAPISIDHASH 1700000000_")
        );
        assert_eq!(h["x-origin"], ORIGIN);
    }
}
