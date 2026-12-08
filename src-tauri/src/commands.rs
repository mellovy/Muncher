//! The Tauri command surface (invoke targets for the frontend) + shared app
//! state + event/toast glue. Behavioral reference: the Electron app's main.js
//! IPC handlers and the egui prototype's app.rs pump.

use crate::banner;
use crate::hotkeys::{self, HotkeyEvent};
use crate::launch::{self, LaunchEvent};
use crate::model::{Clip, LibraryData};
use crate::replay::{self, ReplayBuffer};
use crate::scan;
use crate::store;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::Serialize;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// Height of the top-center overlay toast strip (logical px). The window spans
/// the primary monitor's width, so a toast centered in its HTML lands top-center.
const OVERLAY_HEIGHT: f64 = 320.0;
/// Overlay toast duration (matches the old app's overlay toasts).
const OVERLAY_TOAST_MS: u64 = 2600;

/// Overlay toast generation: a pending hide timer only hides the overlay if no
/// newer toast (or explicit overlay_hide) bumped it meanwhile.
static OVERLAY_GEN: AtomicU64 = AtomicU64::new(0);

// ---- state ----

pub struct AppState {
    pub library: Mutex<LibraryData>,
    pub replay: Mutex<ReplayBuffer>,
    /// exe paths of games currently running (playtime tracking + quit guard).
    pub running: Mutex<HashSet<String>>,
    /// exe path -> spawned game pid (replay window-title resolution).
    pub pids: Mutex<HashMap<String, u32>>,
    /// The active GetAsyncKeyState clip-hotkey poll (receiver lives in its
    /// listener thread; dropping on stop ends both threads).
    pub clip_poll: Mutex<Option<ClipPoll>>,
    /// (replay_enabled, clip accelerator) the current poll was started for.
    pub applied_hotkey: Mutex<Option<(bool, String)>>,
    pub force_quit: AtomicBool,
    /// First scan after launch also backfills cover art for existing games.
    pub covers_fetched: AtomicBool,
}

pub struct ClipPoll {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            library: Mutex::new(store::load()),
            replay: Mutex::new(ReplayBuffer::default()),
            running: Mutex::new(HashSet::new()),
            pids: Mutex::new(HashMap::new()),
            clip_poll: Mutex::new(None),
            applied_hotkey: Mutex::new(None),
            force_quit: AtomicBool::new(false),
            covers_fetched: AtomicBool::new(false),
        }
    }
}

/// Poison-tolerant lock: a panic in one command must not brick the app.
pub fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn new_id() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!("{}-{:x}", now_ms(), N.fetch_add(1, Ordering::Relaxed))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn today() -> String {
    let (y, m, d) = replay::civil_from_days((now_ms() / 86_400_000) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

fn game_name(state: &AppState, exe_path: &str) -> Option<String> {
    guard(&state.library)
        .games
        .iter()
        .find(|g| g.path == exe_path)
        .map(|g| g.name.clone())
}

fn running_game_name(app: &AppHandle) -> Option<String> {
    let state = app.state::<AppState>();
    let path = guard(&state.running).iter().next().cloned()?;
    game_name(&state, &path)
}

// ---- persistence / events ----

fn persist(state: &AppState) {
    let lib = guard(&state.library).clone();
    let _ = store::save(&lib);
}

fn persist_and_emit(state: &AppState, app: &AppHandle) {
    let lib = guard(&state.library).clone();
    let _ = store::save(&lib);
    let _ = app.emit("library-changed", serde_json::json!({ "library": lib }));
}

/// Emit a themed toast to exactly ONE visible surface: a focused main window
/// shows the in-app toast; otherwise clip/record toasts mirror to the
/// always-on-top overlay (a fullscreen game likely covers the launcher) and a
/// Rust-side timer hides it again. Never both — one save, one visible toast.
/// The overlay_hide command is also accepted, this is just the reliable path.
fn toast(app: &AppHandle, kind: &str, title: &str, body: &str, duration_ms: u64) {
    let payload = serde_json::json!({
        "kind": kind,
        "title": title,
        "body": body,
        "durationMs": duration_ms
    });
    let is_clip = matches!(kind, "clip" | "record");
    let main_focused = app.get_webview_window("main").is_some_and(|w| {
        w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false)
    });
    let overlay = if is_clip && !main_focused {
        app.get_webview_window("overlay")
    } else {
        None
    };
    match overlay {
        Some(ov) => {
            let gen = OVERLAY_GEN.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = ov.show();
            let _ = app.emit_to("overlay", "toast", payload);
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(duration_ms + 400));
                if OVERLAY_GEN.load(Ordering::Relaxed) == gen {
                    if let Some(ov) = app.get_webview_window("overlay") {
                        let _ = ov.hide();
                    }
                }
            });
        }
        // In-app toast (also the fallback for non-clip kinds and a missing overlay).
        None => {
            let _ = app.emit_to("main", "toast", payload);
        }
    }
}

// ---- setup / shutdown (called from lib.rs) ----

pub fn setup(app: AppHandle) {
    // Hidden, click-through, always-on-top overlay at the top of the primary
    // monitor (old app's game-bar-style toast overlay).
    let monitor = app.primary_monitor().ok().flatten();
    let scale = monitor.as_ref().map_or(1.0, |m| m.scale_factor());
    let width = monitor
        .as_ref()
        .map_or(1920.0, |m| m.size().width as f64 / scale);
    let overlay = WebviewWindowBuilder::new(&app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Muncher Overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .focused(false)
        .visible(false)
        .position(0.0, 0.0)
        .inner_size(width, OVERLAY_HEIGHT)
        .build();
    match overlay {
        Ok(w) => {
            let _ = w.set_ignore_cursor_events(true);
        }
        Err(e) => eprintln!("[muncher] overlay window unavailable: {e}"),
    }

    // Global Ctrl+Shift+M toggle: visible AND focused -> hide, else show+focus.
    if let Some(rx) = hotkeys::take_global_toggle_rx() {
        let app2 = app.clone();
        let _ = std::thread::Builder::new().name("muncher-toggle".into()).spawn(move || {
            for ev in rx {
                if !matches!(ev, HotkeyEvent::ToggleWindow) {
                    continue;
                }
                if let Some(win) = app2.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) && win.is_focused().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        let _ = win.unminimize();
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
        });
    }

    let state = app.state::<AppState>();
    backfill_orphan_clips(&state);
    watch_clip_hotkey(&state, &app);

    // Silent auto-scan: 1.5s after startup, then every 10 minutes.
    let app2 = app.clone();
    let _ = std::thread::Builder::new().name("muncher-auto-scan".into()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let _ = run_scan(&app2.state::<AppState>(), &app2, true);
            std::thread::sleep(Duration::from_secs(600));
        }
    });
}

/// Stop background work and flush the library. Idempotent; called on close and
/// force-quit.
pub fn shutdown(app: &AppHandle) {
    let state = app.state::<AppState>();
    shutdown_state(&state);
}

fn shutdown_state(state: &State<'_, AppState>) {
    guard(&state.replay).stop();
    stop_clip_poll(state);
    persist(state);
}

/// One-time repair for a clips list that was clobbered empty by an old stale
/// renderer snapshot while recordings exist on disk: if the list is empty but
/// <clips_dir>/<game>/*.mp4 files exist, re-register them so the gallery
/// shows them again. Durations are unknown — shown as 0:00. Runs only when
/// the list is empty, so it can never duplicate entries.
fn backfill_orphan_clips(state: &State<'_, AppState>) {
    let (dir, list_empty) = {
        let lib = guard(&state.library);
        let dir = lib
            .clips_dir
            .clone()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(store::default_clips_dir);
        (dir, lib.clips.is_empty())
    };
    if !list_empty {
        return;
    }
    let Ok(games) = std::fs::read_dir(&dir) else { return };
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    for game in games.filter_map(|e| e.ok()) {
        let game_path = game.path();
        if !game_path.is_dir() {
            continue;
        }
        let game_name = game_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Ok(files) = std::fs::read_dir(&game_path) {
            for f in files.filter_map(|e| e.ok()) {
                let p = f.path();
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) {
                    found.push((p, game_name.clone()));
                }
            }
        }
    }
    if found.is_empty() {
        return;
    }
    found.sort();
    {
        let mut lib = guard(&state.library);
        for (p, game) in found {
            let path_str = p.to_string_lossy().into_owned();
            let name = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            lib.clips.push(Clip {
                id: new_id(),
                name,
                game_name: game,
                path: path_str,
                duration: 0.0,
            });
        }
    }
    persist(state);
    eprintln!("[muncher] backfilled orphan clips from {}", dir.display());
}

// ---- clip hotkey poll ----

/// Start/stop/restart the clip key poll when (replay enabled, accelerator) changes.
fn watch_clip_hotkey(state: &State<'_, AppState>, app: &AppHandle) {
    let want = {
        let lib = guard(&state.library);
        (lib.replay_enabled, lib.clip_hotkey_accelerator.clone())
    };
    if guard(&state.applied_hotkey).as_ref() == Some(&want) {
        return;
    }
    *guard(&state.applied_hotkey) = Some(want.clone());
    if want.0 {
        start_clip_poll(state, app, &want.1);
    } else {
        stop_clip_poll(state);
    }
}

fn start_clip_poll(state: &State<'_, AppState>, app: &AppHandle, accelerator: &str) {
    stop_clip_poll(state);
    let Some(rx) = hotkeys::spawn_clip_poll(accelerator) else {
        toast(app, "error", "Clip hotkey failed", "The hotkey is taken by another app.", 4500);
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = Arc::clone(&stop);
    let app2 = app.clone();
    let handle = std::thread::Builder::new()
        .name("muncher-clip-hotkey".into())
        .spawn(move || loop {
            if stop2.load(Ordering::Relaxed) {
                break;
            }
            match rx.try_recv() {
                Ok(HotkeyEvent::ClipPressed) => {
                    let game = running_game_name(&app2);
                    let state = app2.state::<AppState>();
                    let _ = save_clip_internal(&state, &app2, game);
                }
                Ok(_) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(120));
        });
    *guard(&state.clip_poll) = handle.ok().map(|h| ClipPoll { stop, handle: Some(h) });
}

fn stop_clip_poll(state: &State<'_, AppState>) {
    if let Some(mut p) = guard(&state.clip_poll).take() {
        p.stop.store(true, Ordering::Relaxed);
        if let Some(h) = p.handle.take() {
            let _ = h.join();
        }
    }
}

// ---- library / scanning ----

#[tauri::command]
pub fn get_library(state: State<'_, AppState>) -> LibraryData {
    guard(&state.library).clone()
}

#[tauri::command]
pub fn save_library(mut library: LibraryData, state: State<'_, AppState>, app: AppHandle) {
    {
        let mut cur = guard(&state.library);
        // The renderer's snapshot can be stale (e.g. it never saw a hotkey clip
        // save while the window was hidden) — never let save_library clobber
        // clips the backend recorded. Union by path; backend entries keep
        // their order. Legitimate deletions still win: delete_clip removes
        // from the backend first, so a later save has nothing to resurrect.
        for c in &library.clips {
            if !cur.clips.iter().any(|e| e.path == c.path) {
                cur.clips.push(c.clone());
            }
        }
        library.clips = std::mem::take(&mut cur.clips);
        *cur = library;
    }
    persist(&state);
    // The replay toggle + clip hotkey are library fields; pick up changes here
    // (the egui app's watch_clip_hotkey equivalent).
    watch_clip_hotkey(&state, &app);
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    added: usize,
    duplicates: usize,
    steam_added: usize,
}

/// Scan games_folder (best-exe heuristic) + Steam, merge with the old app's
/// addNewGames semantics, persist, emit library-changed. `quiet` (auto-scan)
/// only persists/emits when something was actually added.
fn run_scan(state: &State<'_, AppState>, app: &AppHandle, quiet: bool) -> Result<ScanReport, String> {
    let folder = guard(&state.library)
        .games_folder
        .clone()
        .filter(|f| !f.trim().is_empty());
    let before_ids: HashSet<String> = guard(&state.library)
        .games
        .iter()
        .map(|g| g.id.clone())
        .collect();
    let local = folder.map(|f| scan::scan_local_folder(Path::new(&f))).unwrap_or_default();
    let steam = scan::scan_steam_games();
    let (added_local, dups_local, added_steam, dups_steam) = {
        let mut lib = guard(&state.library);
        let (a1, d1) = scan::import_scanned(&mut lib.games, &local);
        let (a2, d2) = scan::import_scanned(&mut lib.games, &steam);
        (a1, d1, a2, d2)
    };
    let report = ScanReport {
        added: added_local + added_steam,
        duplicates: dups_local + dups_steam,
        steam_added: added_steam,
    };
    if !quiet || report.added > 0 {
        persist_and_emit(state, app);
    }
    // Cover art: fill missing banners from the Steam CDN. The first scan after
    // launch backfills the whole library; later scans only cover new games.
    let backfill = !state.covers_fetched.swap(true, Ordering::Relaxed);
    let to_fetch: Vec<(String, String)> = guard(&state.library)
        .games
        .iter()
        .filter(|g| g.header.is_none() && !crate::model::is_protocol_path(&g.path))
        .filter(|g| backfill || !before_ids.contains(&g.id))
        .map(|g| (g.id.clone(), g.name.clone()))
        .collect();
    if !to_fetch.is_empty() {
        let app = app.clone();
        std::thread::spawn(move || fetch_covers(app, to_fetch));
    }
    Ok(report)
}

/// Fill missing cover art from the Steam store CDN (hero art, header fallback).
/// Runs off-thread; one persist+emit at the end if anything changed.
fn fetch_covers(app: AppHandle, items: Vec<(String, String)>) {
    let mut changed = false;
    for (id, name) in items {
        let Some(url) = banner::fetch_banner_url(&name) else {
            continue;
        };
        let state = app.state::<AppState>();
        let mut lib = guard(&state.library);
        if let Some(g) = lib.games.iter_mut().find(|g| g.id == id) {
            if g.header.is_none() && !g.header_custom {
                g.header = Some(url);
                changed = true;
            }
        }
    }
    if changed {
        let state = app.state::<AppState>();
        persist_and_emit(&state, &app);
    }
}

#[tauri::command]
pub async fn set_games_folder(
    path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<ScanReport, String> {
    guard(&state.library).games_folder = Some(path);
    run_scan(&state, &app, false)
}

#[tauri::command]
pub async fn scan_library(state: State<'_, AppState>, app: AppHandle) -> Result<ScanReport, String> {
    run_scan(&state, &app, false)
}

/// Missing game paths (protocol URLs never reported). The frontend flips the
/// games' pathMissing flags and calls save_library with the result.
#[tauri::command]
pub fn check_paths(state: State<'_, AppState>) -> Vec<String> {
    let paths: Vec<String> = guard(&state.library).games.iter().map(|g| g.path.clone()).collect();
    scan::check_paths(&paths)
}

// ---- launching + session tracking ----

#[tauri::command]
pub async fn launch_game(
    path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    launch::launch(&path, tx)?;
    guard(&state.running).insert(path);
    std::thread::spawn(move || launch_watcher(rx, app));
    Ok(())
}

/// Consumes launch events for every launched game: confirm -> replay start,
/// session end -> playtime + library-changed, failure -> error toast.
fn launch_watcher(rx: Receiver<LaunchEvent>, app: AppHandle) {
    while let Ok(ev) = rx.recv() {
        match ev {
            LaunchEvent::LaunchConfirmed { exe_path, pid } => {
                let state = app.state::<AppState>();
                if let Some(p) = pid {
                    guard(&state.pids).insert(exe_path.clone(), p);
                }
                let _ = app.emit(
                    "launch-confirmed",
                    serde_json::json!({ "path": exe_path, "pid": pid }),
                );
                start_replay_for(&state, &app, &exe_path, pid);
            }
            LaunchEvent::SessionEnded { exe_path, session } => {
                let state = app.state::<AppState>();
                guard(&state.running).remove(&exe_path);
                guard(&state.pids).remove(&exe_path);
                let recording = state.replay.lock().map(|r| r.is_running()).unwrap_or(false);
                if recording {
                    let game = game_name(&state, &exe_path);
                    toast(&app, "record", "Recording stopped", &game.unwrap_or_default(), OVERLAY_TOAST_MS);
                }
                guard(&state.replay).stop();
                {
                    let mut lib = guard(&state.library);
                    if let Some(g) = lib.games.iter_mut().find(|g| g.path == exe_path) {
                        g.playtime += session.seconds;
                        g.last_played = Some(session.start);
                        g.sessions.push(session.clone());
                        if g.sessions.len() > 50 {
                            g.sessions.drain(0..g.sessions.len() - 50);
                        }
                    }
                    let seconds = session.seconds;
                    drop(lib);
                    let _ = app.emit(
                        "game-session-ended",
                        serde_json::json!({ "path": exe_path, "seconds": seconds }),
                    );
                    persist_and_emit(&state, &app);
                }
            }
            LaunchEvent::LaunchFailed { exe_path, reason } => {
                let state = app.state::<AppState>();
                guard(&state.running).remove(&exe_path);
                guard(&state.replay).stop();
                let name = game_name(&state, &exe_path).unwrap_or_else(|| "the game".into());
                toast(&app, "error", "Launch failed", &format!("Couldn't launch {name}: {reason}"), 4500);
            }
        }
    }
}

/// Start (or no-op) the replay buffer for a confirmed game launch.
fn start_replay_for(state: &State<'_, AppState>, app: &AppHandle, exe_path: &str, pid: Option<u32>) {
    let (enabled, clip_seconds, with_audio) = {
        let lib = guard(&state.library);
        (lib.replay_enabled, lib.replay_clip_seconds, lib.record_clip_audio)
    };
    if !enabled || replay::ffmpeg_path().is_none() {
        return; // quiet: the ffmpeg hint lives in Settings > Clips
    }
    // gdigrab can target the game window by title; resolve it from the known
    // pid (falls back to full-desktop when it can't be found).
    let title = pid.and_then(|p| {
        let exe = Path::new(exe_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        replay::resolve_window_title(p, &exe)
    });
    let started = {
        let mut rb = guard(&state.replay);
        match rb.start(clip_seconds, title) {
            Ok(()) => {
                if with_audio {
                    let _ = rb.start_audio();
                }
                true
            }
            Err(e) => {
                drop(rb);
                toast(app, "error", "Replay", &format!("Replay couldn't start: {e}"), 4500);
                false
            }
        }
    };
    if started {
        let game = game_name(state, exe_path);
        toast(app, "record", "Recording", &game.unwrap_or_default(), OVERLAY_TOAST_MS);
    }
}

// ---- instant replay ----

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayStatus {
    running: bool,
    ffmpeg: bool,
    /// Loopback capture alive — false while "Record audio" is on means clips
    /// would be silent (the UI warns about this).
    audio_active: bool,
    /// Why audio capture isn't producing sound, when known.
    audio_error: Option<String>,
}

#[tauri::command]
pub fn replay_status(state: State<'_, AppState>) -> ReplayStatus {
    let rb = guard(&state.replay);
    ReplayStatus {
        running: rb.is_running(),
        ffmpeg: replay::ffmpeg_path().is_some(),
        audio_active: rb.audio_active(),
        audio_error: rb.audio_error(),
    }
}

/// Manual start (Settings). Captures the running game's window when one is
/// known, else the full desktop. No-ops when already running.
#[tauri::command]
pub async fn start_replay(max_seconds: u64, state: State<'_, AppState>) -> Result<(), String> {
    let target = {
        let running = guard(&state.running);
        let pids = guard(&state.pids);
        running.iter().find_map(|p| pids.get(p).map(|pid| (p.clone(), *pid)))
    };
    let title = target.and_then(|(path, pid)| {
        let exe = Path::new(&path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        replay::resolve_window_title(pid, &exe)
    });
    let with_audio = guard(&state.library).record_clip_audio;
    let mut rb = guard(&state.replay);
    rb.start(max_seconds.min(u32::MAX as u64) as u32, title)?;
    if with_audio {
        let _ = rb.start_audio();
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_replay(state: State<'_, AppState>) -> Result<(), String> {
    guard(&state.replay).stop();
    Ok(())
}

// ---- clips ----

#[tauri::command]
pub async fn save_clip_now(
    game: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    save_clip_internal(&state, &app, Some(game))
}

/// Debounce for repeated clip-save triggers: the GetAsyncKeyState poll and the
/// Settings button can both land within milliseconds of each other. A second
/// trigger inside the window returns the first save's path untouched.
const CLIP_SAVE_DEBOUNCE_MS: u64 = 800;
static LAST_CLIP_SAVE: Mutex<Option<(u64, String)>> = Mutex::new(None);

/// Pure debounce decision (now injectable for tests): blocked while a save
/// happened less than CLIP_SAVE_DEBOUNCE_MS ago.
fn within_debounce(last_ms: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(last_ms) < CLIP_SAVE_DEBOUNCE_MS
}

/// Clip hotkey and "Save clip now" both land here. Game name: explicit
/// override (command) or the currently running game (hotkey). Emits
/// clip-saved, updates the clips list and toasts exactly one visible surface.
fn save_clip_internal(
    state: &State<'_, AppState>,
    app: &AppHandle,
    game: Option<String>,
) -> Result<String, String> {
    {
        let last = guard(&LAST_CLIP_SAVE);
        if let Some((ms, prev)) = last.as_ref() {
            if within_debounce(*ms, now_ms()) {
                return Ok(prev.clone());
            }
        }
    }
    let recording = state.replay.lock().map(|r| r.is_running()).unwrap_or(false);
    if !recording {
        toast(app, "warn", "Clip not saved", "Replay is off — enable it in Settings.", 3500);
        return Err("Instant replay is not running".into());
    }
    let game = game
        .or_else(|| running_game_name(app))
        .unwrap_or_else(|| "Clip".into());
    let (dir, seconds, with_audio) = {
        let lib = guard(&state.library);
        let dir = lib
            .clips_dir
            .clone()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(store::default_clips_dir);
        (dir, lib.replay_clip_seconds, lib.record_clip_audio)
    };
    let _ = std::fs::create_dir_all(&dir);
    // Held across the ffmpeg concat (a few seconds): stopping/restarting the
    // buffer mid-save would corrupt the clip anyway.
    let (path_str, mux_warning) = {
        let mut rb = guard(&state.replay);
        // Re-check the debounce now that we hold the save lock: a concurrent
        // trigger (held hotkey + button) may have queued behind us and must
        // get this save's result, not run a second one.
        {
            let last = guard(&LAST_CLIP_SAVE);
            if let Some((ms, prev)) = last.as_ref() {
                if within_debounce(*ms, now_ms()) {
                    return Ok(prev.clone());
                }
            }
        }
        // Self-heal: "Record audio" is on but the loopback capture died (or was
        // never started) — restart it so the NEXT clip has sound again.
        if with_audio && rb.is_running() && !rb.audio_active() {
            let _ = rb.start_audio();
        }
        let (path, mux_warning) = rb.save_clip(&game, &dir, seconds)?;
        // Stamp while STILL holding the save lock, so the queued duplicate's
        // re-check above sees this save instead of recording a second one.
        let path_str = path.to_string_lossy().into_owned();
        *guard(&LAST_CLIP_SAVE) = Some((now_ms(), path_str.clone()));
        (path_str, mux_warning)
    };
    let name = Path::new(&path_str)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    {
        let mut lib = guard(&state.library);
        lib.clips.push(Clip {
            id: new_id(),
            name: name.clone(),
            game_name: game.clone(),
            path: path_str.clone(),
            duration: seconds as f64,
        });
        drop(lib);
        persist_and_emit(state, app);
    }
    let _ = app.emit("clip-saved", serde_json::json!({ "path": path_str, "game": game }));
    toast(app, "clip", "Clip saved", &path_str, 3500);
    if let Some(w) = mux_warning {
        toast(app, "warn", "Clip audio missing", &w, 4500);
    }
    Ok(path_str)
}

#[tauri::command]
pub fn get_clips(state: State<'_, AppState>) -> Vec<Clip> {
    guard(&state.library).clips.clone()
}

#[tauri::command]
pub async fn delete_clip(
    path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let p = Path::new(&path);
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    guard(&state.library).clips.retain(|c| c.path != path);
    persist_and_emit(&state, &app);
    Ok(())
}

#[tauri::command]
pub async fn play_clip(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_clips_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = {
        let lib = guard(&state.library);
        lib.clips_dir
            .clone()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(store::default_clips_dir)
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that(&dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn default_clips_dir() -> String {
    store::default_clips_dir().to_string_lossy().into_owned()
}

#[tauri::command]
pub fn set_clip_hotkey(
    accelerator: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    if hotkeys::parse_accelerator(&accelerator).is_none() {
        return Err("Unsupported hotkey — pick one of the listed keys.".into());
    }
    guard(&state.library).clip_hotkey_accelerator = accelerator;
    persist(&state);
    watch_clip_hotkey(&state, &app);
    Ok(())
}

#[tauri::command]
pub fn clip_key_choices() -> Vec<String> {
    hotkeys::CLIP_KEY_CHOICES.iter().map(|(a, _)| a.to_string()).collect()
}

// ---- clip thumbnails ----

/// Pure cache-key hash: (path, file size, mtime secs). DefaultHasher::new()
/// uses fixed keys, so this is stable across runs of the same binary — all the
/// on-disk thumb cache needs (a rebuilt binary just re-generates thumbs).
fn clip_thumb_hash(path: &str, size: u64, mtime_secs: u64) -> u64 {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    size.hash(&mut h);
    mtime_secs.hash(&mut h);
    h.finish()
}

/// First-frame thumbnail for a clip via ffmpeg, cached on disk under
/// data_dir()/muncher/clip-thumbs. The key covers size + mtime so a changed
/// file never gets a stale thumb; cache hits return without spawning ffmpeg.
fn generate_clip_thumbnail(path: &str) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("clip unavailable: {e}"))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dir = store::data_dir().join("clip-thumbs");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join(format!("{:016x}.jpg", clip_thumb_hash(path, meta.len(), mtime)));
    if out.is_file() {
        return Ok(out.to_string_lossy().into_owned());
    }
    let Some(ffmpeg) = replay::ffmpeg_path() else {
        return Err(replay::FFPEG_MISSING.into());
    };
    let args = [
        "-y", "-ss", "0.4", "-i", path, "-frames:v", "1", "-vf", "scale=480:-1", "-q:v", "3",
    ];
    let status = {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(&ffmpeg)
                .args(args)
                .arg(&out)
                .creation_flags(replay::CREATE_NO_WINDOW)
                .status()
                .map_err(|e| e.to_string())?
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new(&ffmpeg)
                .args(args)
                .arg(&out)
                .status()
                .map_err(|e| e.to_string())?
        }
    };
    if !status.success() || !out.is_file() {
        let _ = std::fs::remove_file(&out); // drop the partial file
        return Err("ffmpeg could not extract a thumbnail for this clip".into());
    }
    Ok(out.to_string_lossy().into_owned())
}

/// Path to a cached first-frame thumbnail for the clip (generated on first
/// call). Frontend loads it via convertFileSrc — the asset protocol scope
/// already covers $APPDATA/muncher/**. Runs on a blocking thread: one ffmpeg
/// spawn per uncached clip must not stall the async runtime.
#[tauri::command]
pub async fn clip_thumbnail(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || generate_clip_thumbnail(&path))
        .await
        .map_err(|e| e.to_string())?
}

// ---- file/folder dialogs + fs helpers ----

#[tauri::command]
pub async fn pick_folder(title: String, app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .set_title(title)
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn pick_exe(app: AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .add_filter("Executable", &["exe"])
        .blocking_pick_file()
        .and_then(|p| p.into_path().ok())
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
}

fn image_mime(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

#[tauri::command]
pub async fn pick_image(app: AppHandle) -> Option<String> {
    let path = app
        .dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "ico", "gif", "webp"])
        .blocking_pick_file()?
        .into_path()
        .ok()?;
    let bytes = std::fs::read(&path).ok()?;
    let mime = path
        .extension()
        .and_then(|e| e.to_str())
        .map(image_mime)
        .unwrap_or("application/octet-stream");
    Some(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

fn sniff_mime(b: &[u8]) -> &'static str {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        "image/png"
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if b.starts_with(b"GIF8") {
        "image/gif"
    } else if b.len() > 11 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        "image/webp"
    } else if b.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else {
        "image/jpeg"
    }
}

/// Download a remote image (e.g. a Steam CDN banner) as a base64 data URL —
/// sidesteps renderer CORS/canvas-tainting (old app's fetch-image-data).
#[tauri::command]
pub async fn fetch_image_data(url: String) -> Result<String, String> {
    let resp = ureq::get(&url)
        .set("User-Agent", banner::USER_AGENT)
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|e| e.to_string())?;
    let declared = resp.content_type().to_string();
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(20 << 20)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let mime = if declared.starts_with("image/") {
        declared
    } else {
        sniff_mime(&bytes).to_string()
    };
    Ok(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

#[tauri::command]
pub async fn fetch_game_banner(name: String) -> Result<String, String> {
    banner::fetch_banner_url(&name)
        .ok_or_else(|| "No cover art found — try uploading an image instead.".into())
}

#[tauri::command]
pub async fn fetch_game_header(name: String) -> Result<String, String> {
    banner::fetch_header_url(&name).ok_or_else(|| "No cover art found.".into())
}

#[tauri::command]
pub async fn delete_game_folder(path: String) -> Result<(), String> {
    if crate::model::is_protocol_path(&path) {
        return Err("Not a local file path (e.g. a Steam link) — nothing to delete.".into());
    }
    let dir = PathBuf::from(&path);
    let segments = dir
        .components()
        .filter(|c| !matches!(c, Component::Prefix(_) | Component::RootDir))
        .count();
    if segments < 2 || dirs::home_dir().as_ref() == Some(&dir) {
        return Err(format!(
            "Refusing to delete \"{path}\" — path looks too broad to be a game folder."
        ));
    }
    if !dir.exists() {
        return Err("Folder no longer exists.".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_folder(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_path(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| e.to_string())
}

/// Recursive sizes, measured sequentially (old app parity: don't stampede the disk).
#[tauri::command]
pub async fn folder_sizes(paths: Vec<String>) -> Vec<Option<u64>> {
    paths.iter().map(|p| scan::folder_size(Path::new(p))).collect()
}

// ---- backup / updates ----

#[tauri::command]
pub async fn export_library(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<String>, String> {
    let lib = guard(&state.library).clone();
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .set_file_name(format!("muncher-backup-{}.json", today()))
        .blocking_save_file()
    else {
        return Ok(None); // canceled
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    // Old app's export shape: a subset of the schema + exportedAt, so backups
    // round-trip both ways (Electron <-> Tauri).
    let payload = serde_json::json!({
        "games": lib.games,
        "folders": lib.folders,
        "gamesFolder": lib.games_folder,
        "theme": lib.theme,
        "sortBy": lib.sort_by,
        "perPage": lib.per_page,
        "perPageAll": lib.per_page_all,
        "accentColor": lib.accent_color,
        "replayEnabled": lib.replay_enabled,
        "replayClipSeconds": lib.replay_clip_seconds,
        "clipsDir": lib.clips_dir,
        "recordClipAudio": lib.record_clip_audio,
        "clipHotkeyAccelerator": lib.clip_hotkey_accelerator,
        "clips": lib.clips,
        "clipViewMode": lib.clip_view_mode,
        "tutorialDone": lib.tutorial_done,
        "exportedAt": now_ms(),
    });
    let json = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn import_library(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Option<LibraryData>, String> {
    let Some(path) = app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file() else {
        return Ok(None); // canceled
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    let mut data = store::import_from(&path)?;
    // Old app's import kept the current clips (backup exports never contain them).
    data.clips = guard(&state.library).clips.clone();
    *guard(&state.library) = data.clone();
    let _ = store::save(&data);
    let _ = app.emit("library-changed", serde_json::json!({ "library": data.clone() }));
    Ok(Some(data))
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    latest: String,
    url: String,
}

/// Latest GitHub release (mellovy/muncher) — tag + html_url; version
/// comparison stays in the frontend.
#[tauri::command]
pub async fn check_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    let fetch = || -> Result<(String, String), String> {
        let resp = ureq::get("https://api.github.com/repos/mellovy/muncher/releases/latest")
            .set("User-Agent", "Muncher")
            .timeout(Duration::from_secs(10))
            .call()
            .map_err(|e| e.to_string())?;
        let body = resp.into_string().map_err(|e| e.to_string())?;
        let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        let latest = v
            .get("tag_name")
            .and_then(|t| t.as_str())
            .ok_or("No release info found")?
            .to_string();
        let url = v
            .get("html_url")
            .and_then(|u| u.as_str())
            .unwrap_or("https://github.com/mellovy/muncher/releases")
            .to_string();
        Ok((latest, url))
    };
    match fetch() {
        Ok((latest, url)) => Ok(UpdateInfo { latest, url }),
        Err(e) => {
            let _ = app.emit(
                "update-status",
                serde_json::json!({ "status": "error", "message": e.clone() }),
            );
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn open_releases_page() -> Result<(), String> {
    open::that("https://github.com/mellovy/muncher/releases/latest").map_err(|e| e.to_string())
}

// ---- overlay / quit ----

#[tauri::command]
pub fn overlay_hide(app: AppHandle) {
    OVERLAY_GEN.fetch_add(1, Ordering::Relaxed);
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
}

#[tauri::command]
pub fn force_quit(app: AppHandle, state: State<'_, AppState>) {
    state.force_quit.store(true, Ordering::Relaxed);
    shutdown_state(&state);
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_save_debounce_window() {
        let t = 1_000_000u64;
        // true = a repeat save is blocked
        assert!(within_debounce(t - 799, t)); // inside the window → blocked
        assert!(within_debounce(t - 100, t));
        assert!(within_debounce(t, t)); // same instant → blocked
        // false = allowed
        assert!(!within_debounce(t - 800, t)); // exactly 800ms → allowed
        assert!(!within_debounce(t - 801, t)); // just outside the window → allowed
        assert!(!within_debounce(0, t)); // epoch-zero stamp is ancient history
    }

    #[test]
    fn clip_thumb_hash_deterministic() {
        let a = clip_thumb_hash("C:\\clips\\game\\win.mp4", 12345, 1_700_000_000);
        // Same inputs -> same key (cache hit across calls).
        assert_eq!(a, clip_thumb_hash("C:\\clips\\game\\win.mp4", 12345, 1_700_000_000));
        // Any change to path/size/mtime -> new key (stale thumbs never reused).
        assert_ne!(a, clip_thumb_hash("C:\\clips\\game\\other.mp4", 12345, 1_700_000_000));
        assert_ne!(a, clip_thumb_hash("C:\\clips\\game\\win.mp4", 12346, 1_700_000_000));
        assert_ne!(a, clip_thumb_hash("C:\\clips\\game\\win.mp4", 12345, 1_700_000_001));
    }
}
