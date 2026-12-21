//! Match and transfer jobs: progress events, cancellation, smart sync.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures::stream::{self, StreamExt};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::matcher::{
    Fingerprint, album_key, album_query, build_query, pick, pick_album, track_key,
};
use crate::model::*;
use crate::store::{CachedMatch, PlaylistSync, Store};
use crate::ytmusic::client::{ADD_BATCH, YtmClient};

const SEARCH_CONCURRENCY: usize = 4;
/// Failed searches in a row after which the rest is not even tried (offline).
const MAX_SEARCH_FAILS: u32 = 8;
/// Refused songs in a row after which an item stops: the list or the account
/// is the problem then, not the songs.
const MAX_REJECTS: u32 = 10;

#[derive(Default)]
pub struct Jobs {
    flags: std::sync::Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl Jobs {
    pub fn start(&self, id: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        self.flags
            .lock()
            .expect("jobs lock")
            .insert(id.to_string(), flag.clone());
        flag
    }
    pub fn cancel(&self, id: &str) {
        if let Some(f) = self.flags.lock().expect("jobs lock").get(id) {
            f.store(true, Ordering::SeqCst);
        }
    }
    pub fn finish(&self, id: &str) {
        self.flags.lock().expect("jobs lock").remove(id);
    }
}

fn from_cache(key: &str, t: &Track, c: &CachedMatch) -> MatchResult {
    MatchResult {
        key: key.to_string(),
        source: t.clone(),
        best: c.song.clone(),
        confidence: c.confidence,
        status: c.status,
        alternatives: c.alternatives.clone(),
        cached: true,
        manual: c.manual,
        search_failed: false,
    }
}

/// What a track whose search failed comes back as (never cached).
fn search_failed(key: &str, t: &Track) -> MatchResult {
    MatchResult {
        key: key.to_string(),
        source: t.clone(),
        best: None,
        confidence: 0.0,
        status: MatchStatus::NotFound,
        alternatives: Vec::new(),
        cached: false,
        manual: false,
        search_failed: true,
    }
}

/// Search + score one track; a second, looser query when the first finds nothing usable.
async fn match_one(search: &YtmClient, t: &Track) -> AppResult<MatchResult> {
    let mut r = pick(t, search.search_songs(&build_query(t)).await?);
    if r.status == MatchStatus::NotFound {
        let loose = format!("{} {}", t.title, t.artists.join(" "));
        let r2 = pick(t, search.search_songs(&loose).await?);
        if r2.confidence > r.confidence {
            r = r2;
        }
    }
    Ok(r)
}

pub async fn match_tracks(
    app: &AppHandle,
    http: &reqwest::Client,
    store: &Mutex<Store>,
    cancel: Arc<AtomicBool>,
    job_id: &str,
    tracks: Vec<Track>,
) -> AppResult<Vec<MatchResult>> {
    // Searches go out anonymously: they need no login and do not touch the user's account.
    let search = YtmClient::new(http.clone(), None);
    let mut order = Vec::new();
    // With each track's position in `tracks`: the UI maps results by it, and
    // it is not the position in `unique` once two tracks share a key.
    let mut unique: Vec<(usize, String, Track)> = Vec::new();
    let mut seen = HashSet::new();
    for (i, t) in tracks.into_iter().enumerate() {
        let k = track_key(&t);
        order.push(k.clone());
        if seen.insert(k.clone()) {
            unique.push((i, k, t));
        }
    }
    let total = unique.len() as u32;
    let mut results: HashMap<String, MatchResult> = HashMap::new();
    let mut done = 0u32;
    let mut todo = Vec::new();
    {
        let s = store.lock().await;
        for (i, k, t) in &unique {
            if let Some(c) = s.data.matches.get(k) {
                let r = from_cache(k, t, c);
                done += 1;
                let _ = app.emit(
                    "match-progress",
                    MatchProgress {
                        job_id: job_id.into(),
                        done,
                        total,
                        index: *i as u32,
                        result: r.clone(),
                    },
                );
                results.insert(k.clone(), r);
            } else {
                todo.push((*i, k.clone(), t.clone()));
            }
        }
    }
    let had_cached = !results.is_empty();

    // Set once searching is pointless (rate limited, offline): each further
    // track would only spend its retries, for hours on a large library.
    let give_up = Arc::new(AtomicBool::new(false));
    let mut stream = stream::iter(todo)
        .map(|(i, k, t)| {
            let search = search.clone();
            let cancel = cancel.clone();
            let give_up = give_up.clone();
            async move {
                if cancel.load(Ordering::SeqCst) {
                    return (i, k, t, Some(Err(AppError::Cancelled)));
                }
                if give_up.load(Ordering::SeqCst) {
                    return (i, k, t, None);
                }
                let r = match_one(&search, &t).await;
                (i, k, t, Some(r))
            }
        })
        .buffer_unordered(SEARCH_CONCURRENCY);

    let mut first_error = None;
    let mut searched_ok = false;
    let mut since_save = 0;
    let mut fails_in_row = 0;
    while let Some((i, k, t, r)) = stream.next().await {
        let r = match r {
            None => search_failed(&k, &t),
            Some(Ok(r)) => {
                searched_ok = true;
                fails_in_row = 0;
                let mut s = store.lock().await;
                s.data.matches.insert(
                    k.clone(),
                    CachedMatch {
                        song: r.best.clone(),
                        status: r.status,
                        confidence: r.confidence,
                        manual: false,
                        alternatives: r.alternatives.clone(),
                    },
                );
                since_save += 1;
                if since_save >= 25 {
                    // Only the memory for later runs: a full disk must not
                    // throw away what was just matched.
                    let _ = s.save();
                    since_save = 0;
                }
                r
            }
            Some(Err(AppError::Cancelled)) => continue,
            Some(Err(e)) => {
                fails_in_row += 1;
                if fails_in_row >= MAX_SEARCH_FAILS || matches!(e, AppError::RateLimited(_)) {
                    give_up.store(true, Ordering::SeqCst);
                }
                first_error.get_or_insert(e);
                // Shown as not found, but not remembered: the next run searches it again.
                search_failed(&k, &t)
            }
        };
        done += 1;
        let _ = app.emit(
            "match-progress",
            MatchProgress {
                job_id: job_id.into(),
                done,
                total,
                index: i as u32,
                result: r.clone(),
            },
        );
        results.insert(k, r);
    }
    let _ = store.lock().await.save();
    if cancel.load(Ordering::SeqCst) {
        return Err(AppError::Cancelled);
    }
    // Nothing usable at all (e.g. offline): say why instead of "all not found".
    if !searched_ok
        && !had_cached
        && let Some(e) = first_error
    {
        return Err(e);
    }
    Ok(order
        .iter()
        .filter_map(|k| results.get(k).cloned())
        .collect())
}

/// The candidates to keep next to the user's pick: the earlier best first (it
/// would be lost otherwise), without the pick itself or repeats.
fn other_candidates(prev: Option<&CachedMatch>, pick: Option<&YtmSong>) -> Vec<YtmSong> {
    let mut seen: HashSet<&str> = pick.iter().map(|p| p.video_id.as_str()).collect();
    prev.into_iter()
        .flat_map(|c| c.song.iter().chain(&c.alternatives))
        .filter(|s| seen.insert(&s.video_id))
        .cloned()
        .collect()
}

/// Remember the user's own pick (or skip) for a track.
pub async fn choose(store: &Mutex<Store>, key: &str, song: Option<YtmSong>) -> AppResult<()> {
    let mut s = store.lock().await;
    let alternatives = other_candidates(s.data.matches.get(key), song.as_ref());
    let status = if song.is_some() {
        MatchStatus::Matched
    } else {
        MatchStatus::NotFound
    };
    s.data.matches.insert(
        key.to_string(),
        CachedMatch {
            song,
            status,
            confidence: 1.0,
            manual: true,
            alternatives,
        },
    );
    s.save()
}

/// Take a manual pick back: remember the match as it was before it.
pub async fn restore(store: &Mutex<Store>, r: MatchResult) -> AppResult<()> {
    let mut s = store.lock().await;
    if r.search_failed {
        s.data.matches.remove(&r.key);
    } else {
        s.data.matches.insert(
            r.key,
            CachedMatch {
                song: r.best,
                status: r.status,
                confidence: r.confidence,
                manual: r.manual,
                alternatives: r.alternatives,
            },
        );
    }
    s.save()
}

/// Which item of which job a progress event is about.
struct Reporter<'a> {
    app: &'a AppHandle,
    job: &'a str,
    index: u32,
    item: &'a str,
}

impl Reporter<'_> {
    fn send(&self, done: u32, total: u32, message: &str) {
        let _ = self.app.emit(
            "transfer-progress",
            TransferProgress {
                job_id: self.job.into(),
                index: self.index,
                item: self.item.into(),
                done,
                total,
                message: message.into(),
            },
        );
    }
}

/// One entry per distinct video id (first-seen order) with every source key
/// that maps to it: the video is sent once, but all its keys count as transferred.
fn entries(item: &PlanItem) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for (i, v) in item.video_ids.iter().enumerate() {
        if v.is_empty() {
            continue;
        }
        let idx = *at.entry(v.as_str()).or_insert_with(|| {
            out.push((v.clone(), Vec::new()));
            out.len() - 1
        });
        if let Some(k) = item.track_keys.get(i)
            && !out[idx].1.contains(k)
        {
            out[idx].1.push(k.clone());
        }
    }
    out
}

/// Smart sync: an entry is still to do unless every one of its keys went before.
fn still_new(keys: &[String], done: impl Fn(&str) -> bool) -> bool {
    keys.is_empty() || keys.iter().any(|k| !done(k))
}

/// What the run does after an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Next,
    /// Later items would fail the same way (dead session, rate limit).
    Stop,
    Cancelled,
}

fn flow_for(e: &AppError) -> Flow {
    match e {
        AppError::Auth(_) | AppError::RateLimited(_) => Flow::Stop,
        AppError::Cancelled => Flow::Cancelled,
        _ => Flow::Next,
    }
}

struct Outcome {
    report: ItemReport,
    flow: Flow,
}

/// Close an item: an error stop counts everything not added as failed.
fn finish(
    mut rep: ItemReport,
    stop: Option<AppError>,
    saved: AppResult<()>,
    total: u32,
) -> Outcome {
    let flow = stop.as_ref().map_or(Flow::Next, flow_for);
    if let Some(e) = stop
        && !matches!(e, AppError::Cancelled)
    {
        rep.failed = total.saturating_sub(rep.added);
        rep.error = Some(e.to_string());
    }
    if let Err(e) = saved
        && rep.error.is_none()
    {
        rep.error = Some(e.to_string());
    }
    Outcome { report: rep, flow }
}

pub async fn run_transfer(
    app: &AppHandle,
    client: &YtmClient,
    store: &Mutex<Store>,
    cancel: Arc<AtomicBool>,
    job_id: &str,
    plan: TransferPlan,
) -> AppResult<TransferReport> {
    let mut report = TransferReport {
        items: Vec::new(),
        cancelled: false,
    };
    for (index, item) in plan.items.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            break;
        }
        let to = Reporter {
            app,
            job: job_id,
            index: index as u32,
            item: &item.name,
        };
        let out = match item.kind {
            PlanKind::Liked => transfer_liked(&to, client, store, &cancel, item).await,
            PlanKind::Playlist => transfer_playlist(&to, client, store, &cancel, item).await,
            PlanKind::Albums => transfer_albums(&to, client, store, &cancel, item).await,
        };
        match out.flow {
            Flow::Next => report.items.push(out.report),
            Flow::Stop => {
                // A dead session or a rate limit fails every later item too: stop and say why.
                report.items.push(out.report);
                break;
            }
            Flow::Cancelled => {
                report.cancelled = true;
                if out.report.added > 0 || out.report.playlist_id.is_some() {
                    report.items.push(out.report);
                }
                break;
            }
        }
    }
    // Every item saved already and carries its own error; the report of what
    // was moved must not get lost to a failing save here.
    let _ = store.lock().await.save();
    Ok(report)
}

async fn transfer_liked(
    to: &Reporter<'_>,
    client: &YtmClient,
    store: &Mutex<Store>,
    cancel: &AtomicBool,
    item: &PlanItem,
) -> Outcome {
    let mut rep = ItemReport {
        kind: PlanKind::Liked,
        name: item.name.clone(),
        playlist_id: None,
        added: 0,
        failed: 0,
        error: None,        missing_albums: Vec::new(),
    };
    let liked = store.lock().await.data.liked.clone();
    let todo: Vec<_> = entries(item)
        .into_iter()
        .filter(|(_, keys)| !item.only_new || still_new(keys, |k| liked.contains(k)))
        .collect();
    let total = todo.len() as u32;
    let mut stop = None;
    let mut rejects = 0;
    to.send(0, total, "liking");
    for (i, (vid, keys)) in todo.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            stop = Some(AppError::Cancelled);
            break;
        }
        match client.like(vid).await {
            Ok(()) => {
                rep.added += 1;
                rejects = 0;
                store.lock().await.data.liked.extend(keys.iter().cloned());
            }
            // Only this video (removed, blocked): the others can still go.
            Err(AppError::Rejected(_)) if rejects + 1 < MAX_REJECTS => {
                rejects += 1;
                rep.failed += 1;
            }
            // Retries are spent (or the session is gone): stop this item.
            Err(e) => {
                stop = Some(e);
                break;
            }
        }
        if (i + 1) % 10 == 0 || i + 1 == todo.len() {
            to.send(i as u32 + 1, total, "liking");
            if let Err(e) = store.lock().await.save() {
                stop = Some(e);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
    let saved = store.lock().await.save();
    finish(rep, stop, saved, total)
}

/// Find each saved album on YT Music and save it to the library. Albums
/// that are not found go to `missing_albums` (shown in the missing report).
async fn transfer_albums(
    to: &Reporter<'_>,
    client: &YtmClient,
    store: &Mutex<Store>,
    cancel: &AtomicBool,
    item: &PlanItem,
) -> Outcome {
    let mut rep = ItemReport {
        kind: PlanKind::Albums,
        name: item.name.clone(),
        playlist_id: None,
        added: 0,
        failed: 0,
        error: None,
        missing_albums: Vec::new(),
    };
    let saved_before = store.lock().await.data.albums.clone();
    let mut seen = std::collections::HashSet::new();
    let todo: Vec<(&Album, String)> = item
        .albums
        .iter()
        .map(|a| (a, album_key(a)))
        .filter(|(_, k)| seen.insert(k.clone()))
        .filter(|(_, k)| !item.only_new || !saved_before.contains(k))
        .collect();
    let total = todo.len() as u32;
    let mut stop = None;
    to.send(0, total, "saving");
    for (i, (album, key)) in todo.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            stop = Some(AppError::Cancelled);
            break;
        }
        let found = match client.search_albums(&album_query(album)).await {
            Ok(c) => pick_album(album, &c),
            Err(e) if matches!(flow_for(&e), Flow::Next) => None,
            Err(e) => {
                stop = Some(e);
                break;
            }
        };
        match found {
            Some((yt, _)) => match client.save_album(&yt.playlist_id).await {
                Ok(()) => {
                    rep.added += 1;
                    store.lock().await.data.albums.insert(key.clone());
                }
                Err(e) if matches!(flow_for(&e), Flow::Next) => {
                    rep.failed += 1;
                    rep.missing_albums.push((*album).clone());
                }
                Err(e) => {
                    stop = Some(e);
                    break;
                }
            },
            None => {
                rep.failed += 1;
                rep.missing_albums.push((*album).clone());
            }
        }
        if (i + 1) % 10 == 0 || i + 1 == todo.len() {
            to.send(i as u32 + 1, total, "saving");
            if let Err(e) = store.lock().await.save() {
                stop = Some(e);
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    let saved = store.lock().await.save();
    finish(rep, stop, saved, total)
}

/// Split `todo` for a playlist that already holds `have`: what is still to
/// add, and the source keys of what is in it. Another upload of the same song
/// counts as being in it.
fn split_present(
    todo: Vec<(String, Vec<String>)>,
    have: &[YtmSong],
    matches: &std::collections::BTreeMap<String, CachedMatch>,
) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let ids: HashSet<&str> = have.iter().map(|s| s.video_id.as_str()).collect();
    let prints: Vec<Fingerprint> = have
        .iter()
        .map(|s| Fingerprint::new(&s.title, &s.artists))
        .collect();
    let mut present = Vec::new();
    let mut add = Vec::new();
    for (vid, keys) in todo {
        let song = keys
            .iter()
            .filter_map(|k| matches.get(k)?.song.as_ref())
            .find(|s| s.video_id == vid);
        let there = ids.contains(vid.as_str())
            || song.is_some_and(|s| {
                let f = Fingerprint::new(&s.title, &s.artists);
                prints.iter().any(|p| p.same_song(&f))
            });
        if there {
            present.extend(keys);
        } else {
            add.push((vid, keys));
        }
    }
    (add, present)
}

async fn transfer_playlist(
    to: &Reporter<'_>,
    client: &YtmClient,
    store: &Mutex<Store>,
    cancel: &AtomicBool,
    item: &PlanItem,
) -> Outcome {
    let mut rep = ItemReport {
        kind: PlanKind::Playlist,
        name: item.name.clone(),
        playlist_id: None,
        added: 0,
        failed: 0,
        error: None,        missing_albums: Vec::new(),
    };
    let prior = match &item.source_id {
        Some(id) => store.lock().await.data.playlists.get(id).cloned(),
        None => None,
    };
    let append = prior.is_some() && item.only_new;
    let mut todo = entries(item);
    let mut done_keys: Vec<String> = Vec::new();
    let playlist_id = match (&prior, item.only_new, &item.target_id) {
        (Some(p), true, _) => {
            todo.retain(|(_, keys)| still_new(keys, |k| p.transferred.contains(k)));
            p.yt_playlist_id.clone()
        }
        // The user chose to add to a playlist of theirs.
        (_, _, Some(target)) => {
            to.send(0, todo.len() as u32, "checking");
            let have = match client.playlist_songs(target).await {
                Ok(h) => h,
                Err(e) => return finish(rep, Some(e), Ok(()), todo.len() as u32),
            };
            let s = store.lock().await;
            (todo, done_keys) = split_present(todo, &have, &s.data.matches);
            target.clone()
        }
        _ => {
            to.send(0, todo.len() as u32, "creating");
            let desc = item.description.clone().unwrap_or_default();
            match client
                .create_playlist(&item.name, &desc, item.privacy)
                .await
            {
                Ok(id) => id,
                Err(e) => return finish(rep, Some(e), Ok(()), todo.len() as u32),
            }
        }
    };
    rep.playlist_id = Some(playlist_id.clone());
    let total = todo.len() as u32;
    let mut stop = None;
    let mut rejects = 0;
    to.send(0, total, "adding");
    'chunks: for chunk in todo.chunks(ADD_BATCH) {
        if cancel.load(Ordering::SeqCst) {
            stop = Some(AppError::Cancelled);
            break;
        }
        let ids: Vec<String> = chunk.iter().map(|(v, _)| v.clone()).collect();
        match client.add_batch(&playlist_id, &ids).await {
            Ok(()) => {
                rep.added += chunk.len() as u32;
                rejects = 0;
                done_keys.extend(chunk.iter().flat_map(|(_, k)| k.iter().cloned()));
            }
            // The server answered but refused the batch: isolate the bad entry, one by one.
            Err(AppError::Rejected(_)) => {
                for (v, keys) in chunk {
                    if cancel.load(Ordering::SeqCst) {
                        stop = Some(AppError::Cancelled);
                        break 'chunks;
                    }
                    match client
                        .add_batch(&playlist_id, std::slice::from_ref(v))
                        .await
                    {
                        Ok(()) => {
                            rep.added += 1;
                            rejects = 0;
                            done_keys.extend(keys.iter().cloned());
                        }
                        Err(AppError::Rejected(_)) if rejects + 1 < MAX_REJECTS => {
                            rejects += 1;
                            rep.failed += 1;
                        }
                        Err(e) => {
                            stop = Some(e);
                            break 'chunks;
                        }
                    }
                }
            }
            // Auth, rate limit, or retries spent on network/5xx: stop this item.
            Err(e) => {
                stop = Some(e);
                break;
            }
        }
        to.send(rep.added + rep.failed, total, "adding");
    }
    let saved = record(store, item, &playlist_id, &done_keys, append).await;
    finish(rep, stop, saved, total)
}

/// Remember what went where. A fresh (non-append) run replaces the earlier record.
async fn record(
    store: &Mutex<Store>,
    item: &PlanItem,
    playlist_id: &str,
    keys: &[String],
    append: bool,
) -> AppResult<()> {
    let Some(src) = &item.source_id else {
        return Ok(());
    };
    let mut s = store.lock().await;
    let entry = s
        .data
        .playlists
        .entry(src.clone())
        .or_insert_with(|| PlaylistSync {
            yt_playlist_id: playlist_id.into(),
            transferred: Default::default(),
        });
    if !append {
        entry.yt_playlist_id = playlist_id.into();
        entry.transferred.clear();
    }
    entry.transferred.extend(keys.iter().cloned());
    s.save()
}

// ---------- reports ----------

fn extension(path: &std::path::Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Spreadsheet apps run a cell that starts with one of these as a formula.
fn csv_safe(s: &str) -> Cow<'_, str> {
    const TRIGGERS: [char; 10] = [
        '=', '+', '-', '@', '\t', '\r', '\u{FF1D}', '\u{FF0B}', '\u{FF0D}', '\u{FF20}',
    ];
    let first = s.trim_start().chars().next();
    if s.starts_with(TRIGGERS) || first.is_some_and(|c| TRIGGERS.contains(&c)) {
        Cow::Owned(format!("'{s}"))
    } else {
        Cow::Borrowed(s)
    }
}

fn csv_err<E>(_: E) -> AppError {
    AppError::Storage("could not write CSV".into())
}

/// A CSV file that starts with a UTF-8 mark: without it Excel reads "Şarkı"
/// in the system's old code page and shows garbage.
fn csv_file(path: &std::path::Path) -> AppResult<csv::Writer<std::fs::File>> {
    use std::io::Write;
    let mut f = std::fs::File::create(path).map_err(csv_err)?;
    f.write_all("\u{FEFF}".as_bytes()).map_err(csv_err)?;
    Ok(csv::Writer::from_writer(f))
}

fn write_row<W: std::io::Write>(w: &mut csv::Writer<W>, cells: &[&str]) -> AppResult<()> {
    w.write_record(cells.iter().map(|c| csv_safe(c).into_owned()))
        .map_err(csv_err)
}

pub fn save_report_csv(path: &std::path::Path, report: &TransferReport) -> AppResult<()> {
    if extension(path) != "csv" {
        return Err(AppError::Input("the report file must end in .csv".into()));
    }
    let mut w = csv_file(path)?;
    write_row(
        &mut w,
        &["kind", "name", "playlist_url", "added", "failed", "error"],
    )?;
    for i in &report.items {
        let url = i
            .playlist_id
            .as_ref()
            .map(|p| format!("https://music.youtube.com/playlist?list={p}"))
            .unwrap_or_default();
        let kind = match i.kind {
            PlanKind::Liked => "liked",
            PlanKind::Playlist => "playlist",
            PlanKind::Albums => "albums",
        };
        write_row(
            &mut w,
            &[
                kind,
                &i.name,
                &url,
                &i.added.to_string(),
                &i.failed.to_string(),
                i.error.as_deref().unwrap_or(""),
            ],
        )?;
    }
    w.flush().map_err(csv_err)
}

fn search_url(row: &MissingRow) -> String {
    let q = format!("{} {}", row.artists.join(" "), row.title);
    let mut u = url::Url::parse("https://music.youtube.com/search").expect("static url");
    u.query_pairs_mut().append_pair("q", q.trim());
    u.to_string()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn save_missing_report(path: &std::path::Path, rows: &[MissingRow]) -> AppResult<()> {
    let ext = extension(path);
    if !matches!(ext.as_str(), "html" | "htm" | "csv") {
        return Err(AppError::Input(
            "the report file must end in .html, .htm or .csv".into(),
        ));
    }
    if ext == "csv" {
        let mut w = csv_file(path)?;
        write_row(
            &mut w,
            &["title", "artists", "playlist", "reason", "search_url"],
        )?;
        for r in rows {
            write_row(
                &mut w,
                &[
                    &r.title,
                    &r.artists.join(", "),
                    &r.playlist,
                    &r.reason,
                    &search_url(r),
                ],
            )?;
        }
        return w.flush().map_err(csv_err);
    }
    let mut body = String::new();
    for r in rows {
        body.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><a href=\"{}\">YouTube Music</a></td></tr>\n",
            esc(&r.title),
            esc(&r.artists.join(", ")),
            esc(&r.playlist),
            esc(&r.reason),
            esc(&search_url(r))
        ));
    }
    let html = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Playmover</title><style>\
body{{font-family:'Segoe UI',system-ui,sans-serif;background:#0f1115;color:#e7e9ee;margin:40px}}\
h1{{font-weight:600}}table{{border-collapse:collapse;width:100%}}td,th{{padding:8px 12px;border-bottom:1px solid #262a33;text-align:left}}\
th{{color:#9aa3b2;font-weight:500}}a{{color:#ff6b6b}}</style></head><body>\
<h1>Playmover · {}</h1><table><tr><th>Title</th><th>Artists</th><th>Playlist</th><th>Reason</th><th></th></tr>\n{}</table></body></html>",
        rows.len(),
        body
    );
    std::fs::write(path, html)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(video_ids: &[&str], keys: &[&str]) -> PlanItem {
        PlanItem {
            kind: PlanKind::Playlist,
            name: "x".into(),
            description: None,
            privacy: Privacy::Private,
            video_ids: video_ids.iter().map(|s| s.to_string()).collect(),
            track_keys: keys.iter().map(|s| s.to_string()).collect(),
            source_id: None,
            only_new: false,
            target_id: None,
            albums: Vec::new(),
        }
    }

    #[test]
    fn entries_dedupe_and_keep_keys() {
        let e = entries(&plan(&["a", "b", "a", ""], &["k1", "k2", "k3", "k4"]));
        assert_eq!(
            e,
            vec![
                ("a".into(), vec!["k1".to_string(), "k3".to_string()]),
                ("b".into(), vec!["k2".to_string()])
            ]
        );
    }

    #[test]
    fn entries_shared_video_marks_both_keys() {
        // Two source tracks matched to the same video: sent once, both keys recorded.
        let e = entries(&plan(&["v", "v", "w"], &["k1", "k2"]));
        assert_eq!(e.len(), 2);
        let sent: Vec<&str> = e.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(sent, vec!["v", "w"]);
        let keys: Vec<String> = e.iter().flat_map(|(_, k)| k.iter().cloned()).collect();
        assert_eq!(keys, vec!["k1", "k2"]);
        // Smart sync: the video is done only when all of its keys are.
        assert!(still_new(&e[0].1, |k| k == "k1"));
        assert!(!still_new(&e[0].1, |k| k == "k1" || k == "k2"));
        assert!(still_new(&e[1].1, |_| true)); // no key: always sent
    }

    #[test]
    fn stop_rules() {
        assert_eq!(flow_for(&AppError::Auth("x".into())), Flow::Stop);
        assert_eq!(flow_for(&AppError::RateLimited("x".into())), Flow::Stop);
        assert_eq!(flow_for(&AppError::Network("x".into())), Flow::Next);
        assert_eq!(flow_for(&AppError::Cancelled), Flow::Cancelled);
        let rep = ItemReport {
            kind: PlanKind::Playlist,
            name: "p".into(),
            playlist_id: Some("PL1".into()),
            added: 3,
            failed: 0,
            error: None,
            missing_albums: Vec::new(),
        };
        let out = finish(
            rep.clone(),
            Some(AppError::Auth("signed out".into())),
            Ok(()),
            10,
        );
        assert_eq!(out.flow, Flow::Stop);
        assert_eq!((out.report.added, out.report.failed), (3, 7));
        assert_eq!(out.report.playlist_id.as_deref(), Some("PL1"));
        assert_eq!(out.report.error.as_deref(), Some("signed out"));
        let out = finish(rep, Some(AppError::Cancelled), Ok(()), 10);
        assert_eq!(
            (out.flow, out.report.failed, out.report.error),
            (Flow::Cancelled, 0, None)
        );
    }

    #[test]
    fn csv_cells_are_not_formulas() {
        assert_eq!(csv_safe("=HYPERLINK(\"x\")"), "'=HYPERLINK(\"x\")");
        assert_eq!(csv_safe("+1"), "'+1");
        assert_eq!(csv_safe("-2"), "'-2");
        assert_eq!(csv_safe("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(csv_safe("\tx"), "'\tx");
        assert_eq!(csv_safe("\rx"), "'\rx");
        assert_eq!(csv_safe("  =cmd"), "'  =cmd");
        assert_eq!(csv_safe(" \t-1"), "' \t-1");
        assert_eq!(csv_safe("\u{FF1D}1"), "'\u{FF1D}1");
        assert_eq!(csv_safe("\u{FF0B}1"), "'\u{FF0B}1");
        assert_eq!(csv_safe("\u{FF0D}1"), "'\u{FF0D}1");
        assert_eq!(csv_safe("\u{FF20}SUM"), "'\u{FF20}SUM");
        assert_eq!(csv_safe("  \u{FF1D}x"), "'  \u{FF1D}x");
        assert_eq!(csv_safe("   "), "   ");
        assert_eq!(csv_safe("Şarkı = 1"), "Şarkı = 1");
        assert_eq!(csv_safe(""), "");

        let dir = std::env::temp_dir().join(format!("nakil-csv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let report = TransferReport {
            items: vec![ItemReport {
                kind: PlanKind::Playlist,
                name: "=cmd|' /C calc'!A0".into(),
                playlist_id: None,
                added: 1,
                failed: 0,
                error: None,
                missing_albums: Vec::new(),
            }],
            cancelled: false,
        };
        let p = dir.join("r.csv");
        save_report_csv(&p, &report).unwrap();
        let s = std::fs::read_to_string(&p).unwrap();
        assert!(s.contains("'=cmd"));
        assert!(!s.contains(",=cmd"));
        let rows = vec![MissingRow {
            title: "@x".into(),
            artists: vec!["-A".into()],
            playlist: "P".into(),
            reason: "not_found".into(),
        }];
        let m = dir.join("m.csv");
        save_missing_report(&m, &rows).unwrap();
        let s = std::fs::read_to_string(&m).unwrap();
        assert!(s.contains("'@x,'-A,P"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn report_extensions_are_checked() {
        let dir = std::env::temp_dir().join(format!("nakil-ext-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let report = TransferReport {
            items: vec![],
            cancelled: false,
        };
        assert!(matches!(
            save_report_csv(&dir.join("r.txt"), &report),
            Err(AppError::Input(_))
        ));
        assert!(matches!(
            save_report_csv(&dir.join("r"), &report),
            Err(AppError::Input(_))
        ));
        assert!(save_report_csv(&dir.join("r.CSV"), &report).is_ok());
        assert!(matches!(
            save_missing_report(&dir.join("m.exe"), &[]),
            Err(AppError::Input(_))
        ));
        assert!(save_missing_report(&dir.join("m.htm"), &[]).is_ok());
        assert!(!dir.join("r.txt").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_report_html_escapes_and_links() {
        let dir = std::env::temp_dir().join(format!("nakil-miss-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rows = vec![MissingRow {
            title: "<b>Şarkı</b>".into(),
            artists: vec!["A & B".into()],
            playlist: "P".into(),
            reason: "not_found".into(),
        }];
        let html = dir.join("m.html");
        save_missing_report(&html, &rows).unwrap();
        let s = std::fs::read_to_string(&html).unwrap();
        assert!(s.contains("&lt;b&gt;Şarkı"));
        assert!(!s.contains("<b>Şarkı"));
        assert!(s.contains("music.youtube.com/search?q="));
        let csvp = dir.join("m.csv");
        save_missing_report(&csvp, &rows).unwrap();
        assert!(
            std::fs::read_to_string(&csvp)
                .unwrap()
                .starts_with("\u{FEFF}title,artists")
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    fn song(id: &str) -> YtmSong {
        YtmSong {
            video_id: id.into(),
            title: id.into(),
            artists: vec![],
            album: None,
            duration_ms: None,
        }
    }

    #[test]
    fn adding_to_an_existing_playlist_skips_what_is_there() {
        let named = |id: &str, title: &str, artist: &str| YtmSong {
            title: title.into(),
            artists: vec![artist.into()],
            ..song(id)
        };
        let cached = |s: YtmSong| CachedMatch {
            song: Some(s),
            status: MatchStatus::Matched,
            confidence: 1.0,
            manual: false,
            alternatives: vec![],
        };
        let matches = [
            ("k1".to_string(), cached(named("v1", "One", "A"))),
            ("k2".to_string(), cached(named("v2", "Two", "B"))),
            ("k3".to_string(), cached(named("v3", "Three (Live)", "C"))),
        ]
        .into();
        // v1 itself, another upload of "Two", and only the studio "Three".
        let have = [
            named("v1", "One", "A"),
            named("other", "Two", "B & X"),
            named("studio", "Three", "C"),
        ];
        let todo = entries(&plan(&["v1", "v2", "v3"], &["k1", "k2", "k3"]));
        let (add, present) = split_present(todo, &have, &matches);
        assert_eq!(add, vec![("v3".to_string(), vec!["k3".to_string()])]);
        assert_eq!(present, ["k1", "k2"]);
    }

    #[tokio::test]
    async fn manual_pick_keeps_the_other_candidates_and_can_be_taken_back() {
        let path = std::env::temp_dir().join(format!("nakil-pick-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Mutex::new(Store::open(&path));
        let auto = MatchResult {
            best: Some(song("best")),
            status: MatchStatus::Uncertain,
            confidence: 0.6,
            alternatives: vec![song("b"), song("c")],
            search_failed: false,
            ..search_failed("k", &Track {
                title: "T".into(),
                artists: vec![],
                album: None,
                duration_ms: None,
                isrc: None,
                uri: None,
            })
        };
        restore(&store, auto.clone()).await.unwrap();
        let ids = |c: &CachedMatch| -> Vec<String> {
            c.alternatives.iter().map(|s| s.video_id.clone()).collect()
        };

        choose(&store, "k", Some(song("b"))).await.unwrap();
        {
            let s = store.lock().await;
            let c = &s.data.matches["k"];
            assert!(c.manual);
            assert_eq!(c.song.as_ref().unwrap().video_id, "b");
            assert_eq!(ids(c), ["best", "c"]);
        }
        choose(&store, "k", None).await.unwrap();
        assert_eq!(ids(&store.lock().await.data.matches["k"]), ["b", "best", "c"]);

        restore(&store, auto).await.unwrap();
        let s = store.lock().await;
        let c = &s.data.matches["k"];
        assert!(!c.manual);
        assert_eq!(c.status, MatchStatus::Uncertain);
        assert_eq!(c.song.as_ref().unwrap().video_id, "best");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn failed_search_is_not_found() {
        let t = Track {
            title: "T".into(),
            artists: vec!["A".into()],
            album: None,
            duration_ms: None,
            isrc: None,
            uri: None,
        };
        let r = search_failed("k", &t);
        assert_eq!(r.key, "k");
        assert_eq!(r.status, MatchStatus::NotFound);
        assert!(r.best.is_none() && r.alternatives.is_empty() && !r.cached && !r.manual);
        assert!(r.search_failed);
        assert_eq!(r.confidence, 0.0);
    }
}
