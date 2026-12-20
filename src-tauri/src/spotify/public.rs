//! Public playlist link (no login) via the open.spotify.com embed page.

use std::sync::OnceLock;
use std::time::Duration;

use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::model::{Playlist, PublicPlaylist, Track};
use crate::ytmusic::client::{MAX_BODY, read_capped};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";
const EMBED_CAP: usize = 100;
const HOST: &str = "open.spotify.com";
const MAX_REDIRECTS: usize = 5;

/// A redirect stays on https://open.spotify.com, at most `MAX_REDIRECTS` hops.
/// `previous` = URLs already requested (the original plus earlier hops), as reqwest counts.
fn redirect_ok(url: &url::Url, previous: usize) -> bool {
    previous <= MAX_REDIRECTS
        && url.scheme() == "https"
        && url.host_str() == Some(HOST)
        && url.port().is_none()
}

/// Separate, unauthenticated client for public pages: no cookie store, no
/// auth headers, redirects followed only within open.spotify.com.
fn public_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .https_only(true)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if redirect_ok(attempt.url(), attempt.previous().len()) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .build()
            .expect("http client")
    })
}

fn valid_id(id: &str) -> bool {
    id.len() == 22 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn parse_playlist_id(url: &str) -> AppResult<String> {
    let bad = || {
        AppError::Input("this is not a Spotify playlist link (expected open.spotify.com/playlist/... or spotify:playlist:...)".into())
    };
    let url = url.trim();
    if let Some(rest) = url.strip_prefix("spotify:playlist:") {
        return if valid_id(rest) {
            Ok(rest.to_string())
        } else {
            Err(bad())
        };
    }
    let parsed = url::Url::parse(url).map_err(|_| bad())?;
    if !matches!(parsed.host_str(), Some("open.spotify.com")) {
        return Err(bad());
    }
    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.collect())
        .unwrap_or_default();
    let pos = segs.iter().position(|s| *s == "playlist").ok_or_else(bad)?;
    match segs.get(pos + 1) {
        Some(id) if valid_id(id) => Ok((*id).to_string()),
        _ => Err(bad()),
    }
}

fn extract_next_data(html: &str) -> Option<&str> {
    let start = html.find("id=\"__NEXT_DATA__\"")?;
    let after = &html[start..];
    let open_end = after.find('>')? + 1;
    let body = &after[open_end..];
    let end = body.find("</script>")?;
    Some(&body[..end])
}

fn extract_song_count(html: &str) -> Option<u32> {
    let mut rest = html;
    while let Some(i) = rest.find("music:song_count") {
        let tag_start = rest[..i].rfind('<')?;
        let tag_end = i + rest[i..].find('>')?;
        let tag = &rest[tag_start..=tag_end];
        if let Some(c) = tag.find("content=\"") {
            let v = &tag[c + 9..];
            if let Some(q) = v.find('"')
                && let Ok(n) = v[..q].trim().parse()
            {
                return Some(n);
            }
        }
        rest = &rest[tag_end..];
    }
    None
}

struct Parsed {
    name: String,
    owner: Option<String>,
    image: Option<String>,
    tracks: Vec<Track>,
}

fn parse_embed(html: &str) -> AppResult<Parsed> {
    let json = extract_next_data(html).ok_or_else(|| {
        AppError::Parse("could not find playlist data in the Spotify page".into())
    })?;
    let v: Value = serde_json::from_str(json)?;
    let entity = v
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| {
            AppError::Parse("Spotify page layout changed (no playlist entity)".into())
        })?;
    let name = entity
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Spotify playlist")
        .to_string();
    let owner = entity
        .get("subtitle")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let list = entity
        .get("trackList")
        .and_then(Value::as_array)
        .ok_or_else(|| AppError::Parse("Spotify page has no track list".into()))?;
    let tracks = list
        .iter()
        .filter_map(|t| {
            let title = t.get("title").and_then(Value::as_str)?.trim();
            if title.is_empty() {
                return None;
            }
            let artists: Vec<String> = t
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .split(", ")
                .map(str::trim)
                .filter(|a| !a.is_empty())
                .map(String::from)
                .collect();
            Some(Track {
                title: title.to_string(),
                artists,
                album: None,
                duration_ms: t.get("duration").and_then(Value::as_u64),
                isrc: None,
                uri: t.get("uri").and_then(Value::as_str).map(String::from),
            })
        })
        .collect();
    Ok(Parsed {
        name,
        owner,
        image: super::cover_url(entity.pointer("/coverArt/sources")),
        tracks,
    })
}

async fn fetch(url: &str) -> AppResult<String> {
    let resp = public_client()
        .get(url)
        .header("User-Agent", UA)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Err(AppError::Input(
            "playlist not found, or it is private".into(),
        ));
    }
    if !status.is_success() {
        return Err(AppError::Network(format!(
            "Spotify returned HTTP {}",
            status.as_u16()
        )));
    }
    let bytes = read_capped(resp, MAX_BODY).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub async fn load_public(url: &str) -> AppResult<PublicPlaylist> {
    let id = parse_playlist_id(url)?;
    let html = fetch(&format!("https://open.spotify.com/embed/playlist/{id}")).await?;
    let parsed = parse_embed(&html)?;
    let total = match fetch(&format!("https://open.spotify.com/playlist/{id}")).await {
        Ok(page) => extract_song_count(&page),
        Err(_) => None,
    };
    let truncated = match total {
        Some(n) => n as usize > parsed.tracks.len(),
        None => parsed.tracks.len() >= EMBED_CAP,
    };
    Ok(PublicPlaylist {
        playlist: Playlist {
            id,
            name: parsed.name,
            owner: parsed.owner,
            image: parsed.image,
            tracks: parsed.tracks,
        },
        truncated,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "37i9dQZF1DXcBWIGoYBM5M";

    #[test]
    fn redirects_stay_on_open_spotify() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert!(redirect_ok(
            &u("https://open.spotify.com/intl-tr/playlist/x"),
            1
        ));
        assert!(redirect_ok(&u("https://open.spotify.com/a"), MAX_REDIRECTS));
        assert!(!redirect_ok(
            &u("https://open.spotify.com/a"),
            MAX_REDIRECTS + 1
        ));
        assert!(!redirect_ok(&u("http://open.spotify.com/a"), 1));
        assert!(!redirect_ok(&u("https://accounts.spotify.com/login"), 1));
        assert!(!redirect_ok(
            &u("https://open.spotify.com.evil.example/"),
            1
        ));
        assert!(!redirect_ok(&u("https://open.spotify.com:8443/"), 1));
        let _ = public_client();
    }

    #[test]
    fn ids() {
        for u in [
            format!("https://open.spotify.com/playlist/{ID}?si=abc"),
            format!("https://open.spotify.com/intl-tr/playlist/{ID}"),
            format!("spotify:playlist:{ID}"),
        ] {
            assert_eq!(parse_playlist_id(&u).unwrap(), ID);
        }
        assert!(parse_playlist_id("https://example.com/playlist/37i9dQZF1DXcBWIGoYBM5M").is_err());
        assert!(parse_playlist_id("https://open.spotify.com/playlist/short").is_err());
        assert!(
            parse_playlist_id("https://open.spotify.com/track/37i9dQZF1DXcBWIGoYBM5M").is_err()
        );
    }

    const HTML: &str = r#"<html><head><meta property="music:song_count" content="150"></head><body>
<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Hits","subtitle":"Spotify","trackList":[
{"uri":"spotify:track:1","title":"One","subtitle":"A, B","duration":200000},
{"uri":"spotify:track:2","title":"Two","subtitle":"C","duration":1000}]}}}}}}</script></body></html>"#;

    #[test]
    fn embed() {
        let p = parse_embed(HTML).unwrap();
        assert_eq!(p.name, "Hits");
        assert_eq!(p.owner.as_deref(), Some("Spotify"));
        assert_eq!(p.tracks.len(), 2);
        assert_eq!(p.tracks[0].artists, vec!["A", "B"]);
        assert_eq!(p.tracks[0].duration_ms, Some(200000));
        assert_eq!(extract_song_count(HTML), Some(150));
        assert_eq!(
            extract_song_count(r#"<meta content="7" name="music:song_count">"#),
            Some(7)
        );
        assert!(parse_embed("<html></html>").is_err());
    }

    #[tokio::test]
    #[ignore]
    async fn live_public() {
        let r = load_public(&format!("https://open.spotify.com/playlist/{ID}"))
            .await
            .unwrap();
        println!(
            "name={:?} tracks={} truncated={} total={:?} first={:?}",
            r.playlist.name,
            r.playlist.tracks.len(),
            r.truncated,
            r.total,
            r.playlist.tracks.first().map(|t| (&t.title, &t.artists))
        );
        assert!(!r.playlist.tracks.is_empty());
    }
}
