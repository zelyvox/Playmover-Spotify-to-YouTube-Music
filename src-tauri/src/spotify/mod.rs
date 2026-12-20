pub mod api;
pub mod export;
pub mod public;
pub mod report;
pub mod web;

use serde_json::Value;

/// Hosts Spotify serves cover art from. The app's CSP (`img-src` in
/// `tauri.conf.json`) allows exactly these; keep the two lists in step.
const COVER_HOSTS: [&str; 4] = [
    "i.scdn.co",
    "mosaic.scdn.co",
    "image-cdn-ak.spotifycdn.com",
    "image-cdn-fa.spotifycdn.com",
];

/// Covers are shown at 40px (80 on a 2x screen): the smallest source at
/// least this wide is enough.
const COVER_MIN_WIDTH: u64 = 80;

/// Picks a cover URL from a Spotify image list (`[{url, width, height}]`,
/// widths may be null). Only https URLs on Spotify's image hosts pass, so
/// nothing else is ever loaded into the window.
pub(crate) fn cover_url(images: Option<&Value>) -> Option<String> {
    let mut list: Vec<(&str, Option<u64>)> = images?
        .as_array()?
        .iter()
        .filter_map(|i| {
            let url = i.get("url")?.as_str()?;
            allowed(url).then_some((url, i.get("width").and_then(Value::as_u64)))
        })
        .collect();
    // Smallest wide-enough first, then unknown widths, then smaller ones.
    list.sort_by_key(|(_, w)| match w {
        Some(w) if *w >= COVER_MIN_WIDTH => (0, *w),
        None => (1, 0),
        Some(w) => (2, u64::MAX - w),
    });
    list.first().map(|(u, _)| (*u).to_string())
}

fn allowed(url: &str) -> bool {
    url::Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.host_str().is_some_and(|h| COVER_HOSTS.contains(&h))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_smallest_wide_enough_cover() {
        let v = json!([
            {"url": "https://mosaic.scdn.co/640/abc", "width": 640, "height": 640},
            {"url": "https://mosaic.scdn.co/300/abc", "width": 300, "height": 300},
            {"url": "https://mosaic.scdn.co/60/abc", "width": 60, "height": 60}
        ]);
        assert_eq!(
            cover_url(Some(&v)).as_deref(),
            Some("https://mosaic.scdn.co/300/abc")
        );
    }

    #[test]
    fn unknown_width_beats_too_small_and_null_is_none() {
        let v = json!([
            {"url": "https://i.scdn.co/image/small", "width": 60},
            {"url": "https://i.scdn.co/image/any", "width": null}
        ]);
        assert_eq!(
            cover_url(Some(&v)).as_deref(),
            Some("https://i.scdn.co/image/any")
        );
        assert_eq!(cover_url(Some(&json!(null))), None);
        assert_eq!(cover_url(None), None);
        assert_eq!(cover_url(Some(&json!([]))), None);
    }

    #[test]
    fn rejects_other_hosts_and_schemes() {
        for url in [
            "http://i.scdn.co/image/x",
            "https://evil.example/i.scdn.co/x",
            "https://i.scdn.co.evil.example/x",
            "https://user@i.scdn.co/x",
            "https://i.scdn.co:8443/x",
            "javascript:alert(1)",
        ] {
            assert_eq!(
                cover_url(Some(&json!([{ "url": url, "width": 300 }]))),
                None,
                "{url}"
            );
        }
    }
}
