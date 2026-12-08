//! Instant Replay v2: ffmpeg gdigrab segment buffer (port of main.js ~987-1426).
//!
//! Buffer: 30fps gdigrab -> 5s h264 segments in %TEMP%/muncher-replay-buffer,
//! pruned every 5s to keep max(60, max_seconds*2)s + 2 segments.
//! Capture target: game window title ("title=<name>") else "desktop". A window
//! capture that dies immediately falls back to "desktop" once; any later
//! unexpected exit restarts up to 6 times with backoff min(1000*2^(n-1), 8000)ms.
//! Save: concat trailing complete segments (skip in-flight newest), -c copy;
//! if WASAPI loopback audio (audio.rs) is active, mux it with -itsoffset A/V
//! alignment (clamped +-10s), falling back to video-only on any mux failure —
//! the mux error is reported back to the caller so silence is diagnosable.

use crate::audio;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SEGMENT_SECONDS: u32 = 5;
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_RESTARTS: u32 = 6;
pub const FFPEG_MISSING: &str = "ffmpeg not found — place ffmpeg.exe in vendor/ or PATH";

/// Locate ffmpeg: MUNCHER_FFMPEG env → <exe_dir>/vendor/ffmpeg.exe →
/// <repo>/vendor/ffmpeg.exe (walked up from exe dir for dev builds) → PATH.
pub fn ffmpeg_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("MUNCHER_FFMPEG") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let vendored = exe_dir.join("vendor").join("ffmpeg.exe");
    if vendored.is_file() {
        return Some(vendored);
    }
    // Dev builds: target/debug/replay.exe → walk up to the repo root for vendor/.
    let mut dir = exe_dir.as_path();
    for _ in 0..4 {
        if let Some(parent) = dir.parent() {
            dir = parent;
            let candidate = dir.join("vendor").join("ffmpeg.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    // PATH lookup without spawning `where`.
    if let Ok(path_var) = std::env::var("PATH") {
        for p in std::env::split_paths(&path_var) {
            let candidate = p.join("ffmpeg.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[derive(Default)]
pub struct ReplayBuffer {
    running: Option<Running>,
}

struct Running {
    dir: PathBuf,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
    watcher: std::thread::JoinHandle<()>,
    audio: Option<audio::LoopbackCapture>,
    /// Why the last start_audio() attempt failed (for replay_status).
    audio_error: Option<String>,
}

impl ReplayBuffer {
    /// Start (or restart) the segment buffer for `max_seconds`.
    /// No-op if already running (matches the old app); call stop() first to
    /// restart with new settings. If audio.rs loopback should record, the
    /// caller invokes start_audio() separately (off by default).
    pub fn start(&mut self, max_seconds: u32, game_window_title: Option<String>) -> Result<(), String> {
        if self.is_running() {
            return Ok(());
        }
        let ffmpeg = ffmpeg_path().ok_or_else(|| FFPEG_MISSING.to_string())?;
        let dir = buffer_dir();
        rm_rf(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

        let capture_target = game_window_title
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("title={}", t))
            .unwrap_or_else(|| "desktop".to_string());
        let capturing_window = capture_target.starts_with("title=");

        let pattern = dir.join("seg_%06d.mp4");
        let args = buffer_args(&capture_target, &pattern);
        let child = spawn_ffmpeg(&ffmpeg, &args).map_err(|e| format!("Could not start the capture process: {e}"))?;

        let stop = Arc::new(AtomicBool::new(false));
        let shared_child = Arc::new(Mutex::new(Some(child)));
        let watcher = spawn_watcher(
            ffmpeg,
            pattern,
            dir.clone(),
            capturing_window,
            max_seconds,
            Arc::clone(&shared_child),
            Arc::clone(&stop),
        );
        self.running = Some(Running {
            dir,
            child: shared_child,
            stop,
            watcher,
            audio: None,
            audio_error: None,
        });
        Ok(())
    }

    /// Start WASAPI loopback audio into the same buffer dir (optional; off by default).
    pub fn start_audio(&mut self) -> Result<(), String> {
        let running = self.running.as_mut().ok_or("Instant replay is not running")?;
        if running.audio.is_some() {
            return Ok(());
        }
        match audio::LoopbackCapture::start(running.dir.clone()) {
            Ok(cap) => {
                running.audio = Some(cap);
                running.audio_error = None;
                Ok(())
            }
            Err(e) => {
                running.audio_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// True when the optional loopback capture is alive (audio will land in clips).
    pub fn audio_active(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|r| r.audio.as_ref().is_some_and(|a| a.is_active()))
    }

    /// Why audio capture is not producing sound, if known: the start failure,
    /// else the capture thread's runtime failure. None = healthy/disabled.
    pub fn audio_error(&self) -> Option<String> {
        let r = self.running.as_ref()?;
        r.audio
            .as_ref()
            .and_then(|a| a.last_error())
            .or_else(|| r.audio_error.clone())
    }

    pub fn stop(&mut self) {
        if let Some(mut r) = self.running.take() {
            r.stop.store(true, Ordering::Relaxed);
            if let Some(c) = r.child.lock().unwrap().as_mut() {
                let _ = c.kill();
            }
            let _ = r.watcher.join();
            if let Some(a) = r.audio.take() {
                let _ = a.stop();
            }
            rm_rf(&r.dir);
        }
    }

    pub fn is_running(&self) -> bool {
        match &self.running {
            None => false,
            Some(r) => match r.child.lock().unwrap().as_mut() {
                // Child still alive = buffer growing. Watcher gave up => None.
                Some(c) => matches!(c.try_wait(), Ok(None)),
                None => false,
            },
        }
    }

    /// Save last `seconds` as <clips_dir>/<game>/<game>-<stamp>.mp4. Returns
    /// (final path, optional audio warning) — the warning is set when a muxed
    /// audio track failed and the clip fell back to video-only.
    pub fn save_clip(
        &self,
        game_name: &str,
        clips_dir: &Path,
        seconds: u32,
    ) -> Result<(PathBuf, Option<String>), String> {
        let running = self.running.as_ref().ok_or("Instant replay is not running")?;
        if !self.is_running() {
            return Err("Instant replay is not running".into());
        }
        let dir = &running.dir;

        // Audio snapshot first (segments recorded so far; all indexed ones are complete).
        let audio_entries: Vec<(PathBuf, u64)> = match &running.audio {
            Some(cap) if cap.is_active() => cap.snapshot(),
            _ => Vec::new(),
        };

        let tmp_dir = mktemp_dir("muncher-clip-")?;
        let result = (|| {
            let mut audio_warning: Option<String> = None;
            let mut files: Vec<String> = match std::fs::read_dir(dir) {
                Ok(rd) => rd
                    .filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let name = e.file_name().to_string_lossy().into_owned();
                        if name.starts_with("seg_") && name.ends_with(".mp4") {
                            Some(name)
                        } else {
                            None
                        }
                    })
                    .collect(),
                Err(_) => Vec::new(),
            };
            files.sort();
            if files.len() < 2 {
                return Err("Not enough buffered yet — wait a few seconds and try again".into());
            }
            files.pop(); // newest segment is still being written to, skip it
            let needed = needed_segments(seconds).min(files.len());
            let chosen = &files[files.len() - needed..];

            let list_file = tmp_dir.join("list.txt");
            let list_text: Vec<String> = chosen
                .iter()
                .map(|f| escape_list_entry(&dir.join(f)))
                .collect();
            std::fs::write(&list_file, list_text.join("\n")).map_err(|e| e.to_string())?;

            let out_dir = clips_dir.join(sanitize_game_name(game_name));
            std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
            let file_path = out_dir.join(format!("{}-{}.mp4", sanitize_game_name(game_name), iso_stamp()));

            // Wall-clock start of the first chosen video segment (birthtime,
            // falling back to mtime minus one segment length).
            let video_start_ms = segment_start_ms(&dir.join(&chosen[0]));

            // Audio segments overlapping the chosen video window (one segment of
            // slack so -itsoffset can align them). Every indexed audio segment is
            // complete (entered on rotation), so none needs skipping.
            let audio_entries: Vec<(PathBuf, u64)> = audio_entries
                .into_iter()
                .filter(|(_, start)| video_start_ms.is_none_or(|vs| *start as i64 >= vs as i64 - 5000))
                .collect();

            if audio_entries.is_empty() {
                run_ffmpeg(&concat_args(&list_file, &file_path))?;
            } else {
                let audio_list = tmp_dir.join("audiolist.txt");
                let audio_text: Vec<String> = audio_entries
                    .iter()
                    .map(|(p, _)| escape_list_entry(p))
                    .collect();
                std::fs::write(&audio_list, audio_text.join("\n")).map_err(|e| e.to_string())?;

                let offset_seconds = match (video_start_ms, audio_entries.first()) {
                    (Some(vs), Some((_, as_ms))) => av_offset_seconds(*as_ms, vs),
                    _ => 0.0,
                };
                // Mux failed (e.g. malformed audio) — still give the user the
                // video, but surface why so silent clips are diagnosable.
                if let Err(e) = run_ffmpeg(&mux_args(&list_file, &audio_list, &file_path, offset_seconds)) {
                    run_ffmpeg(&concat_args(&list_file, &file_path))?;
                    audio_warning = Some(format!("Audio was left out of this clip ({e})."));
                }
            }
            Ok((file_path, audio_warning))
        })();
        rm_rf(&tmp_dir);
        result
    }
}

// ---- pure helpers (unit-tested without ffmpeg) ----

pub fn buffer_args(capture_target: &str, pattern: &Path) -> Vec<String> {
    vec![
        "-y".into(),
        "-f".into(),
        "gdigrab".into(),
        "-framerate".into(),
        "30".into(),
        "-i".into(),
        capture_target.into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "ultrafast".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-g".into(),
        (30 * SEGMENT_SECONDS).to_string(),
        "-f".into(),
        "segment".into(),
        "-segment_time".into(),
        SEGMENT_SECONDS.to_string(),
        "-reset_timestamps".into(),
        "1".into(),
        pattern.to_string_lossy().into_owned(),
    ]
}

pub fn concat_args(list: &Path, out: &Path) -> Vec<String> {
    vec![
        "-y".into(),
        "-safe".into(),
        "0".into(),
        "-f".into(),
        "concat".into(),
        "-i".into(),
        list.to_string_lossy().into_owned(),
        "-c".into(),
        "copy".into(),
        out.to_string_lossy().into_owned(),
    ]
}

/// Audio mux args. offset < 0: audio started before video (delay video input);
/// offset > 0: delay audio input.
pub fn mux_args(video_list: &Path, audio_list: &Path, out: &Path, offset_seconds: f64) -> Vec<String> {
    let mut v = vec!["-y".to_string()];
    if offset_seconds < 0.0 {
        v.push("-itsoffset".into());
        v.push(format!("{:.3}", -offset_seconds));
    }
    v.extend(["-safe".into(), "0".into(), "-f".into(), "concat".into(), "-i".into(), video_list.to_string_lossy().into_owned()]);
    if offset_seconds > 0.0 {
        v.push("-itsoffset".into());
        v.push(format!("{:.3}", offset_seconds));
    }
    v.extend(["-safe".into(), "0".into(), "-f".into(), "concat".into(), "-i".into(), audio_list.to_string_lossy().into_owned()]);
    v.extend([
        "-map".into(),
        "0:v:0".into(),
        "-map".into(),
        "1:a:0".into(),
        "-c:v".into(),
        "copy".into(),
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "160k".into(),
        "-shortest".into(),
        "-movflags".into(),
        "+faststart".into(),
    ]);
    v.push(out.to_string_lossy().into_owned());
    v
}

/// Complete segments needed to cover `seconds` (skip-in-flight margin +1).
pub fn needed_segments(seconds: u32) -> usize {
    (seconds.max(1) as usize).div_ceil(SEGMENT_SECONDS as usize) + 1
}

/// Port of sanitizeForFilename: [\\/:*?"<>|] → '_', trim, 60-char cap, "game" fallback.
pub fn sanitize_game_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.trim().chars() {
        if matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let out: String = out.chars().take(60).collect();
    if out.is_empty() {
        "game".into()
    } else {
        out
    }
}

/// ffmpeg concat-demuxer entry: file '<path>' with single quotes escaped '\''.
pub fn escape_list_entry(path: &Path) -> String {
    format!("file '{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

/// (audio_start − video_start)/1000 clamped to ±10s.
pub fn av_offset_seconds(audio_start_ms: u64, video_start_ms: u64) -> f64 {
    ((audio_start_ms as f64 - video_start_ms as f64) / 1000.0).clamp(-10.0, 10.0)
}

// ---- internals ----

pub(crate) fn buffer_dir() -> PathBuf {
    std::env::temp_dir().join("muncher-replay-buffer")
}

fn keep_count(max_seconds: u32) -> usize {
    // 2× the largest clip + margin — a 4× multiplier just doubles disk churn.
    let keep_seconds = 60.max(max_seconds as usize * 2);
    keep_seconds.div_ceil(SEGMENT_SECONDS as usize) + 2
}

/// Spawn ffmpeg hidden, stdio discarded.
fn spawn_ffmpeg(ffmpeg: &Path, args: &[String]) -> std::io::Result<Child> {
    let mut cmd = Command::new(ffmpeg);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
}

fn run_ffmpeg(args: &[String]) -> Result<(), String> {
    let ffmpeg = ffmpeg_path().ok_or_else(|| FFPEG_MISSING.to_string())?;
    let mut cmd = Command::new(ffmpeg);
    cmd.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        // ffmpeg prints the actual failure at the end of stderr — surface it
        // instead of a bare exit code (stdout is empty; progress goes to stderr).
        let status = out.status;
        let detail = String::from_utf8_lossy(&out.stderr);
        let line = detail.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        Err(format!("ffmpeg exited with {status}: {line}"))
    }
}

fn kill_child(child: &Mutex<Option<Child>>) {
    if let Some(c) = child.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}

fn backoff_ms(attempt: u32) -> u64 {
    1000u64.saturating_mul(1 << (attempt - 1).min(3)).min(8000)
}

/// Watches the capture child: window-capture fails immediately → one "desktop"
/// respawn; later unexpected exits → up to 6 restarts with exponential backoff.
/// Also prunes old segments every 5s. Exits when `stop` is set (kills child).
#[allow(clippy::too_many_arguments)]
fn spawn_watcher(
    ffmpeg: PathBuf,
    pattern: PathBuf,
    dir: PathBuf,
    capturing_window: bool,
    max_seconds: u32,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    let keep = keep_count(max_seconds);
    std::thread::spawn(move || {
        let mut fallback_used = false;
        let mut restarts: u32 = 0;
        let mut prune_tick: u32 = 0;
        loop {
            if stop.load(Ordering::Relaxed) {
                kill_child(&child);
                break;
            }
            let exited = {
                let mut guard = child.lock().unwrap();
                match guard.as_mut() {
                    Some(c) => c.try_wait().ok().flatten(),
                    None => None,
                }
            };
            if let Some(_status) = exited {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                // A window capture can fail immediately (window closed/minimized,
                // title mismatch). Fall back to full-desktop once before the
                // general crash-recovery path.
                if capturing_window && !fallback_used {
                    fallback_used = true;
                    let args = buffer_args("desktop", &pattern);
                    match spawn_ffmpeg(&ffmpeg, &args) {
                        Ok(c) => {
                            *child.lock().unwrap() = Some(c);
                            continue;
                        }
                        Err(_) => break,
                    }
                }
                // General crash recovery (display change, GPU hiccup, ...):
                // retry with backoff, capped so a broken capture doesn't loop forever.
                if restarts < MAX_RESTARTS {
                    restarts += 1;
                    let deadline = Instant::now() + Duration::from_millis(backoff_ms(restarts));
                    while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    if stop.load(Ordering::Relaxed) {
                        kill_child(&child);
                        break;
                    }
                    let args = buffer_args("desktop", &pattern);
                    match spawn_ffmpeg(&ffmpeg, &args) {
                        Ok(c) => {
                            *child.lock().unwrap() = Some(c);
                            continue;
                        }
                        Err(_) => break,
                    }
                }
                break; // gave up — is_running() now reports false
            }
            prune_tick += 1;
            if prune_tick >= (SEGMENT_SECONDS * 1000 / 100) {
                prune_tick = 0;
                prune_dir(&dir, keep);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })
}

fn prune_dir(dir: &Path, keep: usize) {
    let mut files: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.starts_with("seg_") && n.ends_with(".mp4")
            })
            .map(|e| e.path())
            .collect(),
        Err(_) => return,
    };
    files.sort();
    let to_delete = files.len().saturating_sub(keep);
    for f in files.into_iter().take(to_delete) {
        let _ = std::fs::remove_file(f);
    }
}

fn rm_rf(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

fn mktemp_dir(prefix: &str) -> Result<PathBuf, String> {
    for n in 0..1000 {
        let p = std::env::temp_dir().join(format!("{prefix}{}_{n}", std::process::id()));
        if std::fs::create_dir(&p).is_ok() {
            return Ok(p);
        }
    }
    Err("could not create temp dir".into())
}

/// Birthtime as segment start (epoch ms); fallback mtime minus one segment.
fn segment_start_ms(path: &Path) -> Option<u64> {
    let md = std::fs::metadata(path).ok()?;
    if let Ok(c) = md.created() {
        let ms = c.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
        if ms > 0 {
            return Some(ms);
        }
    }
    let mt = md.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
    (mt > SEGMENT_SECONDS as u64 * 1000).then(|| mt - SEGMENT_SECONDS as u64 * 1000)
}

/// ISO-like stamp with ':' and '.' stripped, e.g. 2026-12-07T12-34-56-789Z
/// (matches new Date().toISOString().replace(/[:.]/g, '-')).
fn iso_stamp() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs();
    let millis = now.subsec_millis();
    let (h, m, s) = ((secs / 3600) % 24, (secs % 3600) / 60, secs % 60);
    let (y, mo, d) = civil_from_days((secs / 86400) as i64);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}-{m:02}-{s:02}-{millis:03}Z")
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's algorithm.
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Resolve the on-screen window title of a launched game so gdigrab can capture
/// just that window. Tries the known PID first, falls back to matching by
/// executable base name (covers hand-off to a child PID). Retries 6 times
/// 500ms apart — a window can take a moment to appear.
pub fn resolve_window_title(pid: u32, exe_name: &str) -> Option<String> {
    let base = exe_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_name)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .replace('\'', "''");
    let script = format!(
        "$byPid = Get-Process -Id {pid} -ErrorAction SilentlyContinue | Where-Object {{ $_.MainWindowTitle -ne '' }}; \
         if ($byPid) {{ Write-Output $byPid.MainWindowTitle; exit }}; \
         $byName = Get-Process -Name '{base}' -ErrorAction SilentlyContinue | Where-Object {{ $_.MainWindowTitle -ne '' }} | Select-Object -First 1; \
         if ($byName) {{ Write-Output $byName.MainWindowTitle }}"
    );
    for _ in 0..6 {
        if let Some(title) = run_powershell(&script) {
            return Some(title);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    None // give up — caller falls back to full-desktop capture
}

fn run_powershell(script: &str) -> Option<String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    let line = String::from_utf8_lossy(&out.stdout);
    line.lines().map(str::trim).find(|l| !l.is_empty()).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_args_exact() {
        let args = buffer_args("title=Game X", Path::new(r"C:\tmp\seg_%06d.mp4"));
        assert_eq!(
            args,
            vec![
                "-y",
                "-f",
                "gdigrab",
                "-framerate",
                "30",
                "-i",
                "title=Game X",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-pix_fmt",
                "yuv420p",
                "-g",
                "150",
                "-f",
                "segment",
                "-segment_time",
                "5",
                "-reset_timestamps",
                "1",
                r"C:\tmp\seg_%06d.mp4",
            ]
        );
    }

    #[test]
    fn concat_args_video_only_shape() {
        let args = concat_args(Path::new("L.txt"), Path::new("O.mp4"));
        assert_eq!(
            args,
            vec!["-y", "-safe", "0", "-f", "concat", "-i", "L.txt", "-c", "copy", "O.mp4"]
        );
    }

    #[test]
    fn mux_args_audio_shapes() {
        let base = vec![
            "-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy", "-c:a", "aac", "-b:a", "160k",
            "-shortest", "-movflags", "+faststart",
        ];
        // negative offset → -itsoffset before the video input
        let neg = mux_args(Path::new("V"), Path::new("A"), Path::new("O"), -2.5);
        assert_eq!(
            neg,
            [
                vec!["-y", "-itsoffset", "2.500", "-safe", "0", "-f", "concat", "-i", "V"],
                vec!["-safe", "0", "-f", "concat", "-i", "A"],
                base.clone(),
                vec!["O"],
            ]
            .concat()
        );
        // positive offset → -itsoffset before the audio input
        let pos = mux_args(Path::new("V"), Path::new("A"), Path::new("O"), 1.0);
        assert_eq!(
            pos,
            [
                vec!["-y", "-safe", "0", "-f", "concat", "-i", "V"],
                vec!["-itsoffset", "1.000", "-safe", "0", "-f", "concat", "-i", "A"],
                base.clone(),
                vec!["O"],
            ]
            .concat()
        );
        // zero offset → no -itsoffset anywhere
        let zero = mux_args(Path::new("V"), Path::new("A"), Path::new("O"), 0.0);
        assert!(!zero.iter().any(|a| a == "-itsoffset"));
        // 1("-y") + 6(video input) + 6(audio input) + 13(mux opts) + 1(out)
        assert_eq!(zero.len(), 27);
    }

    #[test]
    fn offset_clamp() {
        assert_eq!(av_offset_seconds(25_000, 0), 10.0);
        assert_eq!(av_offset_seconds(0, 25_000), -10.0);
        assert_eq!(av_offset_seconds(12_345, 10_000), 2.345);
        assert_eq!(av_offset_seconds(5_000, 5_000), 0.0);
    }

    #[test]
    fn needed_segments_math() {
        assert_eq!(needed_segments(15), 4);
        assert_eq!(needed_segments(30), 7);
        assert_eq!(needed_segments(60), 13);
        assert_eq!(needed_segments(120), 25);
        assert_eq!(needed_segments(300), 61);
        assert_eq!(needed_segments(0), 2); // max(1, ceil(0/5)+1)
    }

    #[test]
    fn sanitize_game_name_cases() {
        assert_eq!(sanitize_game_name("Hades"), "Hades");
        assert_eq!(
            sanitize_game_name(r#"a\b/c:d*e?f"g<h>i|j"#),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_game_name(""), "game");
        assert_eq!(sanitize_game_name("   "), "game");
        assert_eq!(sanitize_game_name("  Spaced  Out  "), "Spaced  Out");
        let long = "x".repeat(100);
        assert_eq!(sanitize_game_name(&long).chars().count(), 60);
        assert_eq!(sanitize_game_name("DC⌀ Universe?"), "DC⌀ Universe_"); // non-ascii kept
    }

    #[test]
    fn list_entry_escaping() {
        assert_eq!(
            escape_list_entry(Path::new(r"C:\my'dir\a.mp4")),
            r"file 'C:\my'\''dir\a.mp4'"
        );
        assert_eq!(escape_list_entry(Path::new(r"C:\plain\a.mp4")), r"file 'C:\plain\a.mp4'");
    }

    #[test]
    fn keep_count_math() {
        // max(60, max_seconds*2)/5 + 2 — always ≥ 2× needed_segments + margin
        assert_eq!(keep_count(30), 14); // max(60,60)=60/5+2
        assert_eq!(keep_count(5), 14); // max(60,10)=60/5+2
        assert_eq!(keep_count(300), 122); // 600/5+2
        // retention covers the largest saveable window
        for secs in [5u32, 15, 30, 60, 120, 300] {
            assert!(keep_count(secs) > needed_segments(secs) + 1, "{secs}s window too small");
        }
    }

    #[test]
    fn backoff_ladder() {
        assert_eq!(backoff_ms(1), 1000);
        assert_eq!(backoff_ms(2), 2000);
        assert_eq!(backoff_ms(3), 4000);
        assert_eq!(backoff_ms(4), 8000);
        assert_eq!(backoff_ms(5), 8000);
        assert_eq!(backoff_ms(6), 8000);
    }

    #[test]
    fn civil_epoch() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    }
}
