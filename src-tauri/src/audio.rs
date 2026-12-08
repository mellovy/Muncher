//! WASAPI shared-mode loopback capture of the default render device (system audio).
//! Port parity for the old app's "Record audio": writes rolling 5s WAV segments
//! (a_seg_%06d.wav) into the replay buffer dir; each segment's start (epoch ms)
//! is tracked in-memory alongside its path so replay::save_clip can align audio
//! with video via -itsoffset. Graceful degradation: any failure just ends the
//! capture thread — video-only saving is never harmed. Segments and their
//! index are pruned on every 5s rotation (MAX_AUDIO_SEGMENTS) so a long
//! session never grows the buffer or index unbounded.

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const AUDIO_SEGMENT_SECONDS: u64 = 5;
const POLL_MS: u64 = 20;
/// Rolling window cap. The largest clip the UI offers is 300s → 61 segments,
/// plus alignment slack; beyond that the oldest segments (files + index
/// entries) are dropped on every rotation. Caps disk at ~80 × 2MB WAV and the
/// in-memory index at 80 entries instead of growing all session long.
const MAX_AUDIO_SEGMENTS: usize = 80;

#[derive(Debug, Default)]
pub struct CaptureInfo {
    /// (path, start epoch ms) for each COMPLETE segment, oldest first.
    pub segments: Vec<(PathBuf, u64)>,
}

pub struct LoopbackCapture {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    index: Arc<Mutex<Vec<(PathBuf, u64)>>>,
    /// Why the capture thread ended, if it did (device/COM failures).
    last_error: Arc<Mutex<Option<String>>>,
}

impl LoopbackCapture {
    /// Start loopback capture of the default render device, writing rolling
    /// 5s WAV segments into `dir`. Returns Err on setup failure only; runtime
    /// failures (device unplug, format change) just end the thread — their
    /// reason is readable via last_error().
    pub fn start(dir: PathBuf) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let index = Arc::new(Mutex::new(Vec::new()));
        let last_error = Arc::new(Mutex::new(None));
        let thread = std::thread::Builder::new()
            .name("muncher-loopback".into())
            .spawn({
                let stop = Arc::clone(&stop);
                let index = Arc::clone(&index);
                let last_error = Arc::clone(&last_error);
                move || capture_loop(dir, stop, index, last_error)
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            stop,
            thread: Some(thread),
            index,
            last_error,
        })
    }

    /// True while the capture thread is alive and not asked to stop.
    pub fn is_active(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
            && self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Why the capture ended (None while running/healthy).
    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Snapshot of complete segments recorded so far (path + start epoch ms).
    pub fn snapshot(&self) -> Vec<(PathBuf, u64)> {
        self.index.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Signal the thread to stop, wait for it to finalize the current segment,
    /// and return the full segment list.
    pub fn stop(mut self) -> CaptureInfo {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        CaptureInfo {
            segments: self.snapshot(),
        }
    }
}

impl Drop for LoopbackCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// ---- capture thread ----

fn capture_loop(
    dir: PathBuf,
    stop: Arc<AtomicBool>,
    index: Arc<Mutex<Vec<(PathBuf, u64)>>>,
    last_error: Arc<Mutex<Option<String>>>,
) {
    unsafe {
        // COM per-thread; MULTITHREADED is fine for WASAPI.
        let res = if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            Err("CoInitializeEx failed — no system audio in clips".to_string())
        } else {
            let r = run_capture(&dir, &stop, &index);
            CoUninitialize();
            r
        };
        if let Err(e) = res {
            eprintln!("[audio] loopback capture ended: {e}");
            *last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
        }
    }
}

unsafe fn run_capture(
    dir: &PathBuf,
    stop: &Arc<AtomicBool>,
    index: &Arc<Mutex<Vec<(PathBuf, u64)>>>,
) -> Result<(), String> {
    let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
    let device = enumerator
        .GetDefaultAudioEndpoint(eRender, eMultimedia)
        .map_err(|e| format!("default render device: {e}"))?;
    let client: IAudioClient = device
        .Activate(CLSCTX_ALL, None)
        .map_err(|e| format!("IAudioClient activate: {e}"))?;
    let wf_ptr = client.GetMixFormat().map_err(|e| format!("mix format: {e}"))?;
    let wf = *wf_ptr; // field reads only — the original stays valid until freed
    // fmt chunk bytes = raw WAVEFORMATEX + extension (cbSize).
    let fmt_len = 16.max(18 + wf.cbSize as usize);
    let fmt_bytes = std::slice::from_raw_parts(wf_ptr as *const u8, fmt_len).to_vec();

    // Pass the ORIGINAL format pointer, not a copy: GetMixFormat usually
    // returns a WAVEFORMATEXTENSIBLE whose extension bytes (SubFormat GUID)
    // live beyond the base struct — a base-only copy made WASAPI reject the
    // format with E_INVALIDARG (clips saved without sound).
    let init = client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK,
        2_000_000,
        0,
        wf_ptr,
        None,
    );
    CoTaskMemFree(Some(wf_ptr as *const _));
    init.map_err(|e| format!("loopback init: {e}"))?;
    let capture: IAudioCaptureClient = client.GetService().map_err(|e| format!("capture client: {e}"))?;
    client.Start().map_err(|e| format!("start: {e}"))?;

    let block_align = wf.nBlockAlign as usize;
    let seg_bytes = wf.nAvgBytesPerSec as usize * AUDIO_SEGMENT_SECONDS as usize;
    let mut seg_index: usize = 1;
    let mut written: usize = 0;
    let mut file: Option<(File, PathBuf)> = None;
    let mut seg_start_ms: u64 = 0;
    let mut result = Ok(());

    while !stop.load(Ordering::Relaxed) {
        let packet: u32 = match capture.GetNextPacketSize() {
            Ok(p) => p,
            Err(e) => {
                result = Err(format!("next packet: {e}"));
                break;
            }
        };
        if packet == 0 {
            std::thread::sleep(Duration::from_millis(POLL_MS));
            continue;
        }
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut frames: u32 = 0;
        let mut flags: u32 = 0;
        if let Err(e) = capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None) {
            result = Err(format!("get buffer: {e}"));
            break;
        }
        if file.is_none() {
            seg_start_ms = epoch_ms();
            let path = dir.join(format!("a_seg_{seg_index:06}.wav"));
            match File::create(&path) {
                Ok(mut f) => {
                    // Placeholder header; sizes patched when the segment closes.
                    let _ = f.write_all(&wav_header(&fmt_bytes, 0));
                    file = Some((f, path));
                }
                Err(e) => {
                    result = Err(format!("open segment: {e}"));
                    break;
                }
            }
            seg_index += 1;
        }
        let bytes = std::slice::from_raw_parts(data, frames as usize * block_align);
        if let Some((f, _)) = file.as_mut() {
            if let Err(e) = f.write_all(bytes) {
                capture.ReleaseBuffer(frames).ok();
                result = Err(format!("write segment: {e}"));
                break;
            }
            written += bytes.len();
        }
        capture.ReleaseBuffer(frames).ok();

        if written >= seg_bytes {
            close_segment(file.take(), fmt_bytes.len(), written, seg_start_ms, index);
            written = 0;
            prune_audio(&index, MAX_AUDIO_SEGMENTS);
        }
    }

    client.Stop().ok();
    // Finalize the in-flight segment so stop()'s snapshot includes it.
    if let Some(f) = file.take() {
        close_segment(Some(f), fmt_bytes.len(), written, seg_start_ms, index);
    }
    result
}

/// Patch the RIFF/data sizes and record (path, start) in the index.
fn close_segment(
    file: Option<(File, PathBuf)>,
    fmt_len: usize,
    data_len: usize,
    start_ms: u64,
    index: &Arc<Mutex<Vec<(PathBuf, u64)>>>,
) {
    let Some((mut f, path)) = file else { return };
    let data_len = data_len as u32;
    let riff_len = (36 + fmt_len as u32 + data_len).to_le_bytes();
    let data_len_bytes = data_len.to_le_bytes();
    let data_size_off = 20 + fmt_len as u64 + 4; // "RIFF"+sz+"WAVE"+"fmt "+sz + fmt + "data"
    if f.seek(SeekFrom::Start(4)).ok().is_some_and(|_| f.write_all(&riff_len).is_ok())
        && f.seek(SeekFrom::Start(data_size_off)).ok().is_some_and(|_| f.write_all(&data_len_bytes).is_ok())
    {
        let _ = f.flush();
        index.lock().unwrap_or_else(|e| e.into_inner()).push((path, start_ms));
    }
}

/// Drop the oldest indexed segments beyond `keep`, deleting their files, so
/// both the segment index and the buffer dir stay bounded (runs every 5s on
/// rotation). Newest entries — the ones save_clip can use — are kept.
fn prune_audio(index: &Arc<Mutex<Vec<(PathBuf, u64)>>>, keep: usize) {
    let mut idx = index.lock().unwrap_or_else(|e| e.into_inner());
    let overflow = idx.len().saturating_sub(keep);
    for (path, _) in idx.drain(0..overflow) {
        let _ = std::fs::remove_file(path);
    }
}

fn wav_header(fmt_bytes: &[u8], data_len: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(20 + fmt_bytes.len() + 8);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + fmt_bytes.len() as u32 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v.extend_from_slice(b"fmt ");
    v.extend_from_slice(&(fmt_bytes.len() as u32).to_le_bytes());
    v.extend_from_slice(fmt_bytes);
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    v
}

fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_prune_keeps_newest_and_deletes_files() {
        let dir = std::env::temp_dir().join(format!("muncher_audio_prune_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let index: Arc<Mutex<Vec<(PathBuf, u64)>>> = Arc::new(Mutex::new(Vec::new()));
        for i in 0..6 {
            let p = dir.join(format!("a_seg_{i:06}.wav"));
            std::fs::write(&p, b"x").unwrap();
            index.lock().unwrap().push((p, i as u64 * 1000));
        }
        prune_audio(&index, 3);
        let idx = index.lock().unwrap();
        assert_eq!(idx.len(), 3);
        assert_eq!(idx[0].1, 3000); // oldest three dropped
        assert!(idx.iter().all(|(p, _)| p.exists())); // kept files untouched
        assert!(!dir.join("a_seg_000000.wav").exists());
        assert!(!dir.join("a_seg_000002.wav").exists());
        // pruning below the cap is a no-op
        drop(idx);
        prune_audio(&index, 10);
        assert_eq!(index.lock().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
