pub mod error;
pub mod matcher;
pub mod model;
pub mod secrets;
pub mod spotify;
pub mod store;
pub mod transfer;
pub mod ytmusic;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tauri::{AppHandle, Manager, RunEvent, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{Mutex, RwLock};

use error::{AppError, AppResult};
use model::*;
use store::Store;
use transfer::Jobs;
use ytmusic::auth::{BrowserAuth, parse_raw_headers};
use ytmusic::client::YtmClient;

// Every stored key is also listed in `windows/hooks.nsh` (uninstall).
const KEY_YTM_AUTH: &str = "ytm.auth";
const KEY_YTM_SOURCE: &str = "ytm.source";

pub struct AppState {
    http: reqwest::Client,
    store: Mutex<Store>,
    ytm: RwLock<Option<BrowserAuth>>,
    /// Bumped whenever the YT Music session is replaced or removed by the
    /// user; a refresh that started under an older value is thrown away.
    auth_gen: AtomicU64,
    /// One refresh / connect / disconnect at a time.
    auth_lock: Mutex<()>,
    jobs: Jobs,
    /// The Spotify web player's token from the in-app sign-in. Memory only.
    spotify_web: Mutex<Option<spotify::web::WebSession>>,
}

impl AppState {
    fn bump_auth(&self) -> u64 {
        self.auth_gen.fetch_add(1, Ordering::SeqCst) + 1
    }
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .connect_timeout(std::time::Duration::from_secs(10))
        // Authenticated calls must never follow a redirect to another host.
        .redirect(reqwest::redirect::Policy::none())
        .https_only(true)
        .build()
        .expect("http client")
}

fn store_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("nakil"))
        .join("sync.json")
}

/// The session JSON (cookie header + UA) is often over the Credential Manager
/// size limit, so it is stored chunked. An older single entry is removed.
fn save_ytm(auth: &BrowserAuth, source: &str) -> AppResult<()> {
    secrets::set_large(KEY_YTM_AUTH, &serde_json::to_string(auth)?)?;
    secrets::delete(KEY_YTM_AUTH)?;
    secrets::set(KEY_YTM_SOURCE, source)
}

fn load_ytm() -> Option<BrowserAuth> {
    let raw = match secrets::get_large(KEY_YTM_AUTH) {
        Ok(Some(s)) => Some(s),
        // Legacy: one unchunked entry from earlier builds.
        _ => secrets::get(KEY_YTM_AUTH).ok().flatten(),
    };
    raw.and_then(|s| serde_json::from_str(&s).ok())
}

fn forget_ytm() -> AppResult<()> {
    secrets::delete_large(KEY_YTM_AUTH)?;
    secrets::delete(KEY_YTM_AUTH)?;
    secrets::delete(KEY_YTM_SOURCE)
}

/// Wipe the in-app sign-in profile when no saved session depends on it, so a
/// half-finished or abandoned Google sign-in does not stay on disk. Never
/// while a sign-in window is open (that one is still in use). Best effort.
async fn wipe_unused_profile(app: &AppHandle, st: &AppState) {
    if app
        .get_webview_window(ytmusic::login::LOGIN_LABEL)
        .is_some()
    {
        return;
    }
    let in_use = st.ytm.read().await.is_some()
        && secrets::get(KEY_YTM_SOURCE).ok().flatten().as_deref() == Some("window");
    if !in_use {
        let _ = ytmusic::login::sign_out(app).await;
    }
}

/// Point the transfer records at the account that is signed in now.
async fn use_account(st: &AppState, a: &YtmAccount) {
    if let Some(id) = a.handle.as_deref().or(a.name.as_deref()) {
        let mut s = st.store.lock().await;
        if s.use_account(id) {
            // Best effort: the transfer saves again and reports a failure.
            let _ = s.save();
        }
    }
}

fn not_signed_in() -> AppError {
    AppError::Auth("not signed in to YouTube Music".into())
}

/// A client with a working session; refreshes the in-app session once if needed.
async fn ytm_client(app: &AppHandle, st: &AppState) -> AppResult<(YtmClient, YtmAccount)> {
    let auth = st.ytm.read().await.clone().ok_or_else(not_signed_in)?;
    let client = YtmClient::new(st.http.clone(), Some(auth.clone()));
    let msg = match client.account().await {
        Ok(a) => return Ok((client, a)),
        Err(AppError::Auth(msg)) => msg,
        Err(e) => return Err(e),
    };
    let _guard = st.auth_lock.lock().await;
    // Someone else refreshed, reconnected or disconnected while we waited.
    let current = st.ytm.read().await.clone().ok_or_else(not_signed_in)?;
    if current != auth {
        let client = YtmClient::new(st.http.clone(), Some(current));
        let a = client.account().await?;
        return Ok((client, a));
    }
    if secrets::get(KEY_YTM_SOURCE)?.as_deref() != Some("window") {
        return Err(AppError::Auth(msg));
    }
    let generation = st.auth_gen.load(Ordering::SeqCst);
    let fresh = ytmusic::login::refresh(app, &auth.authuser)
        .await?
        .ok_or(AppError::Auth(msg))?;
    let client = YtmClient::new(st.http.clone(), Some(fresh.clone()));
    let a = client.account().await?;
    if st.auth_gen.load(Ordering::SeqCst) != generation {
        return Err(AppError::Auth(
            "the YouTube Music sign-in changed while refreshing; try again".into(),
        ));
    }
    save_ytm(&fresh, "window")?;
    *st.ytm.write().await = Some(fresh);
    Ok((client, a))
}

// ---------- Spotify ----------

#[tauri::command]
async fn spotify_load_export(
    app: AppHandle,
    directory: bool,
    title: String,
    filter_name: String,
) -> AppResult<Option<ExportData>> {
    // The path comes from a dialog opened here, never from the webview.
    let picked = tokio::task::spawn_blocking(move || {
        let d = app.dialog().file().set_title(title);
        let p = if directory {
            d.blocking_pick_folder()
        } else {
            d.add_filter(filter_name, &["zip"]).blocking_pick_file()
        };
        p.and_then(|p| p.into_path().ok())
    })
    .await
    .map_err(|_| AppError::Input("the file dialog failed".into()))?;
    let Some(path) = picked else {
        return Ok(None);
    };
    tokio::task::spawn_blocking(move || spotify::export::load_export(&path))
        .await
        .map_err(|_| AppError::Parse("reading the export failed".into()))?
        .map(Some)
}

/// Ask where to save (a dialog opened here, never a path from the webview).
async fn pick_save_path(
    app: AppHandle,
    title: String,
    default_name: String,
    filters: &'static [(&'static str, &'static [&'static str])],
) -> AppResult<Option<std::path::PathBuf>> {
    tokio::task::spawn_blocking(move || {
        let mut d = app
            .dialog()
            .file()
            .set_title(title)
            .set_file_name(default_name);
        for (name, ext) in filters {
            d = d.add_filter(*name, ext);
        }
        d.blocking_save_file().and_then(|p| p.into_path().ok())
    })
    .await
    .map_err(|_| AppError::Input("the file dialog failed".into()))
}

#[tauri::command]
async fn spotify_load_public(url: String) -> AppResult<PublicPlaylist> {
    // Uses its own unauthenticated client (see `public.rs`), not the shared one.
    spotify::public::load_public(&url).await
}

#[tauri::command]
async fn spotify_api_status(st: State<'_, AppState>) -> AppResult<SpotifyApiStatus> {
    spotify::api::status(&st.http).await
}

#[tauri::command]
async fn spotify_api_login(
    app: AppHandle,
    st: State<'_, AppState>,
    client_id: String,
) -> AppResult<SpotifyApiStatus> {
    let opener = app.clone();
    spotify::api::login(&st.http, client_id.trim(), move |url| {
        opener
            .opener()
            .open_url(url, None::<&str>)
            .map_err(|_| AppError::Input("could not open the browser".into()))
    })
    .await
}

#[tauri::command]
async fn spotify_api_load(st: State<'_, AppState>) -> AppResult<Library> {
    spotify::api::load_library(&st.http).await
}

#[tauri::command]
async fn spotify_api_logout() -> AppResult<()> {
    spotify::api::logout()
}

// ---------- Spotify: in-app web player sign-in (prototype) ----------

#[tauri::command]
async fn spotify_web_login(
    app: AppHandle,
    st: State<'_, AppState>,
) -> AppResult<spotify::web::SpotifyWebAccount> {
    let (session, account) = spotify::web::login(&app, &st.http).await?;
    *st.spotify_web.lock().await = Some(session);
    Ok(account)
}

#[tauri::command]
async fn spotify_web_cancel(app: AppHandle) -> AppResult<()> {
    spotify::web::cancel(&app);
    Ok(())
}

#[tauri::command]
async fn spotify_web_load(app: AppHandle, st: State<'_, AppState>) -> AppResult<Library> {
    // Held for the whole read: one reader at a time, and the token it ends
    // with (maybe renewed) is the one kept.
    let mut slot = st.spotify_web.lock().await;
    let session = slot
        .take()
        .ok_or_else(|| AppError::Auth("not signed in to Spotify".into()))?;
    let kept = session.clone();
    match spotify::web::load_library(&app, &st.http, session).await {
        Ok((lib, session)) => {
            *slot = Some(session);
            Ok(lib)
        }
        // Signed out on Spotify's side: the session is gone for good.
        Err(e @ AppError::Auth(_)) => Err(e),
        // Rate limit, network, an odd reply: keep it for "Reload".
        Err(e) => {
            *slot = Some(kept);
            Err(e)
        }
    }
}

#[tauri::command]
async fn spotify_web_logout(app: AppHandle, st: State<'_, AppState>) -> AppResult<()> {
    *st.spotify_web.lock().await = None;
    spotify::web::sign_out(&app).await
}

// ---------- YouTube Music ----------

#[tauri::command]
async fn ytm_login_window(app: AppHandle, st: State<'_, AppState>) -> AppResult<YtmAccount> {
    let mine = st.bump_auth();
    let (auth, account) = match ytmusic::login::login(&app, &st.http).await {
        Ok(v) => v,
        Err(e) => {
            wipe_unused_profile(&app, &st).await;
            return Err(e);
        }
    };
    let guard = st.auth_lock.lock().await;
    // A disconnect, header connect or newer sign-in happened meanwhile: theirs wins.
    if st.auth_gen.load(Ordering::SeqCst) != mine {
        drop(guard);
        wipe_unused_profile(&app, &st).await;
        return Err(AppError::Cancelled);
    }
    st.bump_auth();
    save_ytm(&auth, "window")?;
    *st.ytm.write().await = Some(auth);
    use_account(&st, &account).await;
    Ok(account)
}

#[tauri::command]
async fn ytm_login_cancel(app: AppHandle) -> AppResult<()> {
    ytmusic::login::cancel(&app);
    Ok(())
}

#[tauri::command]
async fn ytm_connect(
    app: AppHandle,
    st: State<'_, AppState>,
    raw_headers: String,
) -> AppResult<YtmAccount> {
    let auth = parse_raw_headers(&raw_headers)?;
    let guard = st.auth_lock.lock().await;
    st.bump_auth();
    let account = YtmClient::new(st.http.clone(), Some(auth.clone()))
        .account()
        .await?;
    save_ytm(&auth, "headers")?;
    *st.ytm.write().await = Some(auth);
    use_account(&st, &account).await;
    drop(guard);
    // Pasted headers replace any in-app session: clear that profile.
    wipe_unused_profile(&app, &st).await;
    Ok(account)
}

#[tauri::command]
async fn ytm_status(app: AppHandle, st: State<'_, AppState>) -> AppResult<Option<YtmAccount>> {
    if st.ytm.read().await.is_none() {
        return Ok(None);
    }
    match ytm_client(&app, &st).await {
        Ok((_, a)) => {
            use_account(&st, &a).await;
            Ok(Some(a))
        }
        Err(AppError::Auth(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

#[tauri::command]
async fn ytm_disconnect(app: AppHandle, st: State<'_, AppState>) -> AppResult<()> {
    let _guard = st.auth_lock.lock().await;
    st.bump_auth();
    *st.ytm.write().await = None;
    forget_ytm()?;
    ytmusic::login::sign_out(&app).await
}

// ---------- Matching and transfer ----------

#[tauri::command]
async fn match_tracks(
    app: AppHandle,
    st: State<'_, AppState>,
    job_id: String,
    tracks: Vec<Track>,
) -> AppResult<Vec<MatchResult>> {
    let cancel = st.jobs.start(&job_id);
    let r = transfer::match_tracks(&app, &st.http, &st.store, cancel, &job_id, tracks).await;
    st.jobs.finish(&job_id);
    r
}

#[tauri::command]
async fn search_alternatives(st: State<'_, AppState>, query: String) -> AppResult<Vec<YtmSong>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    YtmClient::new(st.http.clone(), None).search_songs(q).await
}

#[tauri::command]
async fn choose_match(
    st: State<'_, AppState>,
    key: String,
    song: Option<YtmSong>,
) -> AppResult<()> {
    transfer::choose(&st.store, &key, song).await
}

/// "Back to the automatic pick": forget a manual choice.
#[tauri::command]
async fn restore_match(st: State<'_, AppState>, result: MatchResult) -> AppResult<()> {
    transfer::restore(&st.store, result).await
}

#[tauri::command]
async fn sync_status(
    st: State<'_, AppState>,
    playlists: Vec<Playlist>,
) -> AppResult<std::collections::HashMap<String, SyncInfo>> {
    let s = st.store.lock().await;
    Ok(playlists
        .iter()
        .map(|p| (p.id.clone(), s.sync_info(p)))
        .collect())
}

/// The user's own YouTube Music playlists, to ask before making a second one
/// with the same name.
#[tauri::command]
async fn ytm_own_playlists(
    app: AppHandle,
    st: State<'_, AppState>,
) -> AppResult<Vec<OwnPlaylist>> {
    let (client, _) = ytm_client(&app, &st).await?;
    client.own_playlists().await
}

#[tauri::command]
async fn run_transfer(
    app: AppHandle,
    st: State<'_, AppState>,
    job_id: String,
    plan: TransferPlan,
) -> AppResult<TransferReport> {
    // Registered first: checking (and maybe refreshing) the session takes a
    // while, and a cancel in that time must count.
    let cancel = st.jobs.start(&job_id);
    let r = match ytm_client(&app, &st).await {
        Ok((client, account)) => {
            use_account(&st, &account).await;
            transfer::run_transfer(&app, &client, &st.store, cancel, &job_id, plan).await
        }
        Err(e) => Err(e),
    };
    st.jobs.finish(&job_id);
    r
}

#[tauri::command]
async fn cancel_job(st: State<'_, AppState>, job_id: String) -> AppResult<()> {
    st.jobs.cancel(&job_id);
    Ok(())
}

#[tauri::command]
async fn save_report_csv(
    app: AppHandle,
    report: TransferReport,
    title: String,
    default_name: String,
) -> AppResult<Option<String>> {
    let Some(path) = pick_save_path(app, title, default_name, &[("CSV", &["csv"])]).await? else {
        return Ok(None);
    };
    transfer::save_report_csv(&path, &report)?;
    Ok(Some(path.display().to_string()))
}

#[tauri::command]
async fn save_missing_report(
    app: AppHandle,
    rows: Vec<MissingRow>,
    title: String,
    default_name: String,
) -> AppResult<Option<String>> {
    let filters: &[(&str, &[&str])] = &[("HTML", &["html"]), ("CSV", &["csv"])];
    let Some(path) = pick_save_path(app, title, default_name, filters).await? else {
        return Ok(None);
    };
    transfer::save_missing_report(&path, &rows)?;
    Ok(Some(path.display().to_string()))
}

/// Set once the Spotify profile has been cleared on the way out.
static EXIT_CLEARED: AtomicBool = AtomicBool::new(false);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // No Spotify web session carries over from an earlier run.
            spotify::web::sweep_profiles(app.handle());
            let state = AppState {
                http: http_client(),
                store: Mutex::new(Store::open(&store_path(app.handle()))),
                ytm: RwLock::new(load_ytm()),
                auth_gen: AtomicU64::new(0),
                auth_lock: Mutex::new(()),
                jobs: Jobs::default(),
                spotify_web: Mutex::new(None),
            };
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            spotify_load_export,
            spotify_load_public,
            spotify_api_status,
            spotify_api_login,
            spotify_api_load,
            spotify_api_logout,
            spotify_web_login,
            spotify_web_cancel,
            spotify_web_load,
            spotify_web_logout,
            ytm_login_window,
            ytm_login_cancel,
            ytm_connect,
            ytm_status,
            ytm_disconnect,
            match_tracks,
            search_alternatives,
            choose_match,
            restore_match,
            sync_status,
            ytm_own_playlists,
            run_transfer,
            cancel_job,
            save_report_csv,
            save_missing_report,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            // Clear the Spotify profile through the web view (the folder
            // itself is still locked by it), then exit for real.
            RunEvent::ExitRequested { api, .. }
                if spotify::web::profile_used() && !EXIT_CLEARED.swap(true, Ordering::SeqCst) =>
            {
                api.prevent_exit();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let clear = spotify::web::sign_out(&app);
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), clear).await;
                    app.exit(0);
                });
            }
            RunEvent::Exit => spotify::web::sweep_profiles(app),
            _ => {}
        });
}
