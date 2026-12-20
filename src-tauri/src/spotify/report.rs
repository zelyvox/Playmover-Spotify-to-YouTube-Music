//! Listening report built from streaming history rows.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDateTime, Timelike};

use crate::model::{ListeningReport, MonthMinutes, TopArtist, TopTrack};

/// One row of streaming history.
#[derive(Debug, Clone)]
pub struct Play {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub uri: Option<String>,
    pub end: NaiveDateTime,
    pub ms: u64,
}

const MIN_PLAY_MS: u64 = 30_000;

struct TrackAgg {
    title: String,
    artist: String,
    album: Option<String>,
    uri: Option<String>,
    ms: u64,
    plays: u32,
}

struct ArtistAgg {
    name: String,
    ms: u64,
    plays: u32,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn minutes(ms: u64) -> f64 {
    ms as f64 / 60_000.0
}

pub fn build_report(plays: &[Play]) -> Option<ListeningReport> {
    if plays.is_empty() {
        return None;
    }
    let mut tracks: HashMap<String, TrackAgg> = HashMap::new();
    let mut artists: HashMap<String, ArtistAgg> = HashMap::new();
    let mut by_hour = [0u64; 24];
    let mut by_weekday = [0u64; 7];
    let mut by_month: HashMap<String, u64> = HashMap::new();
    let mut total_ms = 0u64;
    let mut total_plays = 0u32;
    let mut first = plays[0].end;
    let mut last = plays[0].end;

    for p in plays {
        let counted = p.ms >= MIN_PLAY_MS;
        total_ms = total_ms.saturating_add(p.ms);
        if counted {
            total_plays = total_plays.saturating_add(1);
        }
        first = first.min(p.end);
        last = last.max(p.end);
        let h = p.end.hour() as usize;
        by_hour[h] = by_hour[h].saturating_add(p.ms);
        let wd = p.end.weekday().num_days_from_monday() as usize;
        by_weekday[wd] = by_weekday[wd].saturating_add(p.ms);
        let month = by_month
            .entry(format!("{:04}-{:02}", p.end.year(), p.end.month()))
            .or_default();
        *month = month.saturating_add(p.ms);

        let key = match &p.uri {
            Some(u) if !u.is_empty() => u.clone(),
            _ => format!("{}\u{1}{}", p.title.to_lowercase(), p.artist.to_lowercase()),
        };
        let t = tracks.entry(key).or_insert_with(|| TrackAgg {
            title: p.title.clone(),
            artist: p.artist.clone(),
            album: p.album.clone(),
            uri: p.uri.clone(),
            ms: 0,
            plays: 0,
        });
        t.ms = t.ms.saturating_add(p.ms);
        if counted {
            t.plays = t.plays.saturating_add(1);
        }
        if t.album.is_none() {
            t.album = p.album.clone();
        }

        let a = artists
            .entry(p.artist.to_lowercase())
            .or_insert_with(|| ArtistAgg {
                name: p.artist.clone(),
                ms: 0,
                plays: 0,
            });
        a.ms = a.ms.saturating_add(p.ms);
        if counted {
            a.plays = a.plays.saturating_add(1);
        }
    }

    let mut top_tracks: Vec<TrackAgg> = tracks.into_values().collect();
    top_tracks.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.title.cmp(&b.title)));
    top_tracks.truncate(100);
    let mut top_artists: Vec<ArtistAgg> = artists.into_values().collect();
    top_artists.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.name.cmp(&b.name)));
    top_artists.truncate(50);
    let mut months: Vec<(String, u64)> = by_month.into_iter().collect();
    months.sort();

    Some(ListeningReport {
        total_minutes: round1(minutes(total_ms)),
        total_plays,
        first_date: Some(first.format("%Y-%m-%d").to_string()),
        last_date: Some(last.format("%Y-%m-%d").to_string()),
        top_tracks: top_tracks
            .into_iter()
            .map(|t| TopTrack {
                title: t.title,
                artist: t.artist,
                album: t.album,
                uri: t.uri,
                minutes: round1(minutes(t.ms)),
                plays: t.plays,
            })
            .collect(),
        top_artists: top_artists
            .into_iter()
            .map(|a| TopArtist {
                name: a.name,
                minutes: round1(minutes(a.ms)),
                plays: a.plays,
            })
            .collect(),
        by_hour: by_hour.iter().map(|&m| round1(minutes(m))).collect(),
        by_weekday: by_weekday.iter().map(|&m| round1(minutes(m))).collect(),
        by_month: months
            .into_iter()
            .map(|(month, m)| MonthMinutes {
                month,
                minutes: round1(minutes(m)),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(title: &str, artist: &str, uri: Option<&str>, ts: &str, ms: u64) -> Play {
        Play {
            title: title.into(),
            artist: artist.into(),
            album: None,
            uri: uri.map(String::from),
            end: NaiveDateTime::parse_from_str(ts, "%Y-%m-%d %H:%M").unwrap(),
            ms,
        }
    }

    #[test]
    fn huge_values_do_not_overflow() {
        let plays = vec![
            play("S", "A", None, "2024-01-01 10:00", u64::MAX),
            play("S", "A", None, "2024-01-01 11:00", u64::MAX),
            play("S", "A", None, "2024-01-01 12:00", u64::MAX - 1),
        ];
        let r = build_report(&plays).unwrap();
        assert_eq!(r.total_plays, 3);
        assert!(r.total_minutes.is_finite() && r.total_minutes > 0.0);
        assert_eq!(r.top_tracks[0].plays, 3);
        assert!(r.by_hour[10].is_finite());
    }

    #[test]
    fn empty_is_none() {
        assert!(build_report(&[]).is_none());
    }

    #[test]
    fn aggregates() {
        // 2024-01-01 is a Monday.
        let plays = vec![
            play("Song", "A", None, "2024-01-01 10:00", 60_000),
            play("song", "a", None, "2024-01-02 10:30", 120_000),
            play(
                "Skip",
                "B",
                Some("spotify:track:x"),
                "2024-02-03 23:00",
                10_000,
            ),
        ];
        let r = build_report(&plays).unwrap();
        assert_eq!(r.total_plays, 2);
        assert_eq!(r.total_minutes, 3.2);
        assert_eq!(r.first_date.as_deref(), Some("2024-01-01"));
        assert_eq!(r.last_date.as_deref(), Some("2024-02-03"));
        assert_eq!(r.top_tracks.len(), 2);
        assert_eq!(r.top_tracks[0].minutes, 3.0);
        assert_eq!(r.top_tracks[0].plays, 2);
        assert_eq!(r.top_artists[0].name, "A");
        assert_eq!(r.by_hour.len(), 24);
        assert_eq!(r.by_hour[10], 3.0);
        assert_eq!(r.by_weekday.len(), 7);
        assert_eq!(r.by_weekday[0], 1.0);
        assert_eq!(r.by_weekday[1], 2.0);
        assert_eq!(r.by_month.len(), 2);
        assert_eq!(r.by_month[0].month, "2024-01");
        assert_eq!(r.by_month[1].month, "2024-02");
    }
}
