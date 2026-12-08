//! Game launching + playtime session tracking.
//!
//! Protocol paths (steam://) -> OS open, no PID, session confirmed after flat 3s, no playtime.
//! Local exe -> detached spawn, tracked child; exit -> SessionEnded event, launcher restored.
//! A launch is "confirmed" once the child has survived 2s (guards crash-on-start).

use crate::model::Session;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub enum LaunchEvent {
    /// Child survived 2s — safe to start replay buffer for this exe.
    LaunchConfirmed { exe_path: String, pid: Option<u32> },
    /// Child exited — record playtime, restore window.
    SessionEnded { exe_path: String, session: Session },
    /// Spawn failed with a user-facing reason.
    LaunchFailed { exe_path: String, reason: String },
}

/// Map a spawn error to the old app's user-facing reasons:
/// ENOENT -> "FILE NOT FOUND", EACCES/EPERM -> "PERMISSION DENIED — TRY RUNNING AS ADMIN",
/// ENOTDIR -> "INVALID PATH".
pub fn spawn_error_reason(err: &std::io::Error, exe_path: &str) -> String {
    match err.raw_os_error() {
        Some(2) | Some(3) => return "FILE NOT FOUND".into(),
        Some(5) | Some(4005) => return "PERMISSION DENIED — TRY RUNNING AS ADMIN".into(),
        Some(267) => return "INVALID PATH".into(),
        _ => {}
    }
    match err.kind() {
        std::io::ErrorKind::NotFound => return "FILE NOT FOUND".into(),
        std::io::ErrorKind::PermissionDenied => {
            return "PERMISSION DENIED — TRY RUNNING AS ADMIN".into()
        }
        std::io::ErrorKind::NotADirectory => return "INVALID PATH".into(),
        _ => {}
    }
    if err.to_string().to_lowercase().contains("steam")
        || exe_path.to_lowercase().contains("steam")
    {
        return "STEAM MAY NOT BE RUNNING".into();
    }
    err.to_string()
}

/// Launch a game. Protocol paths are handed to the OS; real paths are spawned detached
/// with cwd=parent dir. Events stream back over `tx` (watcher threads inside).
pub fn launch(exe_path: &str, tx: Sender<LaunchEvent>) -> Result<(), String> {
    if crate::model::is_protocol_path(exe_path) {
        open::that(exe_path).map_err(|e| e.to_string())?;
        let path = exe_path.to_string();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            let _ = tx.send(LaunchEvent::LaunchConfirmed {
                exe_path: path,
                pid: None,
            });
        });
        return Ok(());
    }

    let mut cmd = std::process::Command::new(exe_path);
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(parent) = std::path::Path::new(exe_path).parent() {
        cmd.current_dir(parent);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        cmd.creation_flags(0x0000_0008 | 0x0000_0200);
    }

    let started = Instant::now();
    let start_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut child = cmd.spawn().map_err(|e| spawn_error_reason(&e, exe_path))?;
    let pid = child.id();
    let path = exe_path.to_string();
    std::thread::spawn(move || {
        // Confirm once the child has survived 2s.
        std::thread::sleep(Duration::from_secs(2));
        if matches!(child.try_wait(), Ok(None)) {
            let _ = tx.send(LaunchEvent::LaunchConfirmed {
                exe_path: path.clone(),
                pid: Some(pid),
            });
        }
        if let Ok(_status) = child.wait() {
            let _ = tx.send(LaunchEvent::SessionEnded {
                exe_path: path,
                session: Session {
                    start: start_ms,
                    seconds: started.elapsed().as_secs_f64().round() as u64,
                },
            });
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_reason_mapping() {
        assert_eq!(
            spawn_error_reason(&std::io::Error::from_raw_os_error(2), r"C:\x\gone.exe"),
            "FILE NOT FOUND"
        );
        assert_eq!(
            spawn_error_reason(&std::io::Error::from_raw_os_error(3), r"C:\x\gone.exe"),
            "FILE NOT FOUND"
        );
        assert_eq!(
            spawn_error_reason(&std::io::Error::from_raw_os_error(5), r"C:\x.exe"),
            "PERMISSION DENIED — TRY RUNNING AS ADMIN"
        );
        assert_eq!(
            spawn_error_reason(&std::io::Error::from_raw_os_error(4005), r"C:\x.exe"),
            "PERMISSION DENIED — TRY RUNNING AS ADMIN"
        );
        assert_eq!(
            spawn_error_reason(&std::io::Error::from_raw_os_error(267), r"C:\x.exe"),
            "INVALID PATH"
        );
        assert_eq!(
            spawn_error_reason(
                &std::io::Error::new(std::io::ErrorKind::NotFound, "not found"),
                r"C:\x.exe"
            ),
            "FILE NOT FOUND"
        );
        assert_eq!(
            spawn_error_reason(
                &std::io::Error::new(std::io::ErrorKind::Other, "steam.exe missing"),
                r"C:\x.exe"
            ),
            "STEAM MAY NOT BE RUNNING"
        );
        assert_eq!(
            spawn_error_reason(
                &std::io::Error::new(std::io::ErrorKind::Other, "boom"),
                r"C:\Steam\x.exe"
            ),
            "STEAM MAY NOT BE RUNNING"
        );
        assert_eq!(
            spawn_error_reason(
                &std::io::Error::new(std::io::ErrorKind::Other, "boom"),
                r"C:\x.exe"
            ),
            "boom"
        );
    }
}
