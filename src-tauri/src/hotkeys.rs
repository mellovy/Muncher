//! Hotkeys:
//! - Ctrl+Shift+M toggle window: global-hotkey crate, manager on main thread before run_native.
//! - Clip hotkey (default Ctrl+Alt+C): deliberately NOT RegisterHotKey — games/anti-cheat
//!   swallow WM_HOTKEY. Port of the Electron approach: GetAsyncKeyState polling with
//!   edge detection, on a dedicated thread (native Rust poll, no PowerShell spawn needed).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub enum HotkeyEvent {
    ToggleWindow,
    ClipPressed,
}

/// VK codes for the selectable clip keys.
pub const CLIP_KEY_CHOICES: &[(&str, &str)] = &[
    ("Ctrl+Alt+C", "C"),
    ("Ctrl+Shift+C", "C"),
    ("Ctrl+Shift+K", "K"),
    ("Ctrl+Alt+X", "X"),
    ("Ctrl+Shift+F9", "F9"),
    ("F9", "F9"),
];

/// Modifier/key requirements parsed from an accelerator string.
/// Exact-match semantics (as the old app's poll script): a modifier in the
/// accelerator must be held; one not in it must NOT be held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

const VK_CTRL: u16 = 0x11;
const VK_ALT: u16 = 0x12;
const VK_SHIFT: u16 = 0x10;

/// Parse an old-app accelerator string into (mods, key VK). Case-insensitive.
/// Keys: C=0x43, K=0x4B, X=0x58, F9=0x78. Returns None for unknown keys/mods.
pub fn parse_accelerator(accelerator: &str) -> Option<(Mods, u32)> {
    let mut mods = Mods { ctrl: false, alt: false, shift: false };
    let mut key: Option<u32> = None;
    for part in accelerator.split('+') {
        match part.trim().to_ascii_lowercase().as_str() {
            "commandorcontrol" | "cmdorcontrol" | "ctrl" | "control" | "cmd" | "command" => {
                mods.ctrl = true
            }
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            "c" => key = Some(0x43),
            "k" => key = Some(0x4B),
            "x" => key = Some(0x58),
            "f9" => key = Some(0x78),
            "" => {} // tolerate stray '+' like "Ctrl++" edge inputs
            _ => return None,
        }
    }
    key.map(|k| (mods, k))
}

fn is_down(vk: u16) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Start the GetAsyncKeyState poll thread for the clip hotkey.
/// `accelerator` is the old app's string form (e.g. "CommandOrControl+Alt+C").
/// Edge-detected (fires on press), 40ms poll, 300ms debounce. None = the
/// accelerator didn't parse.
///
/// Stopping: dropping the returned Receiver stops the thread — the loop breaks
/// as soon as its send fails because the receiver is gone.
pub fn spawn_clip_poll(accelerator: &str) -> Option<Receiver<HotkeyEvent>> {
    let (mods, key) = parse_accelerator(accelerator)?;
    let (tx, rx) = channel::<HotkeyEvent>();
    let key_vk = key as u16;
    std::thread::Builder::new()
        .name("muncher-key-poll".into())
        .spawn(move || poll_loop(mods, key_vk, tx))
        .ok()?;
    Some(rx)
}

fn poll_loop(mods: Mods, key_vk: u16, tx: Sender<HotkeyEvent>) {
    let mut latched = false;
    let mut last_fire = Instant::now() - Duration::from_secs(3600);
    loop {
        // Match exactly like the old PowerShell script: required mods down,
        // the rest up, key down.
        let matched = is_down(key_vk)
            && is_down(VK_CTRL) == mods.ctrl
            && is_down(VK_ALT) == mods.alt
            && is_down(VK_SHIFT) == mods.shift;
        if matched && !latched {
            latched = true;
            // Debounce a held key re-firing in quick succession; consecutive
            // genuine presses are always well over 300ms apart in practice.
            if last_fire.elapsed() >= Duration::from_millis(300) {
                last_fire = Instant::now();
                if tx.send(HotkeyEvent::ClipPressed).is_err() {
                    break; // receiver dropped — stop polling
                }
            }
        } else if !matched {
            latched = false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// Receiver for ToggleWindow events, parked here until the app takes it
/// (dropping it at the end of main() would kill the pump thread instantly).
static TOGGLE_RX: Mutex<Option<Receiver<HotkeyEvent>>> = Mutex::new(None);

/// Take the global-toggle event receiver. Call once from the app layer
/// (after run_native's UI is up); events sent before this are buffered.
/// While it sits here or after the app drops it, the pump thread keeps
/// running — sends only fail (and stop the pump) once the receiver is
/// taken AND dropped.
pub fn take_global_toggle_rx() -> Option<Receiver<HotkeyEvent>> {
    TOGGLE_RX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
}

/// Global Ctrl+Shift+M (CommandOrControl+Shift+M) toggle. MUST be called on the
/// main thread before eframe::run_native (the manager's message pump binds to
/// the calling thread). The receiver is PARKED in a global, NOT returned —
/// retrieve it with take_global_toggle_rx() so an early caller can't drop it.
/// Returns None if registration failed or init already ran (idempotent).
pub fn init_global_toggle() -> Option<Receiver<HotkeyEvent>> {
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

    static INITIALIZED: OnceLock<()> = OnceLock::new();
    if INITIALIZED.set(()).is_err() {
        return None; // already initialized
    }

    let manager = GlobalHotKeyManager::new().ok()?;
    let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM);
    manager.register(hotkey).ok()?;
    // Leaking is deliberate: dropping the manager unregisters the hotkey.
    let _manager: &'static GlobalHotKeyManager = Box::leak(Box::new(manager));

    let (tx, rx) = channel::<HotkeyEvent>();
    TOGGLE_RX
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(rx);

    let id = hotkey.id();
    std::thread::Builder::new()
        .name("muncher-toggle-pump".into())
        .spawn(move || {
            for ev in GlobalHotKeyEvent::receiver().iter() {
                if ev.id() == id && ev.state == HotKeyState::Pressed && tx.send(HotkeyEvent::ToggleWindow).is_err() {
                    break;
                }
            }
        })
        .ok()?;
    None // receiver is parked in TOGGLE_RX — take_global_toggle_rx() fetches it
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_parse_all_choices() {
        for (accel, _) in CLIP_KEY_CHOICES {
            assert!(parse_accelerator(accel).is_some(), "{accel} should parse");
        }
    }

    #[test]
    fn accelerator_parse_details() {
        let (m, k) = parse_accelerator("CommandOrControl+Alt+C").unwrap();
        assert_eq!(k, 0x43);
        assert!(m.ctrl && m.alt && !m.shift);

        let (m, k) = parse_accelerator("Ctrl+Shift+C").unwrap();
        assert_eq!(k, 0x43);
        assert!(m.ctrl && m.shift && !m.alt);

        let (m, k) = parse_accelerator("Ctrl+Shift+K").unwrap();
        assert_eq!(k, 0x4B);
        assert!(m.ctrl && m.shift && !m.alt);

        let (m, k) = parse_accelerator("Ctrl+Alt+X").unwrap();
        assert_eq!(k, 0x58);
        assert!(m.ctrl && m.alt && !m.shift);

        let (m, k) = parse_accelerator("Ctrl+Shift+F9").unwrap();
        assert_eq!(k, 0x78);
        assert!(m.ctrl && m.shift && !m.alt);

        let (m, k) = parse_accelerator("F9").unwrap();
        assert_eq!(k, 0x78);
        assert!(!m.ctrl && !m.alt && !m.shift);

        // case-insensitive + spacing
        let (m, k) = parse_accelerator(" ctrl + shift + k ").unwrap();
        assert_eq!(k, 0x4B);
        assert!(m.ctrl && m.shift);

        // unknown key / junk
        assert!(parse_accelerator("Ctrl+Shift+Q").is_none());
        assert!(parse_accelerator("").is_none());
        assert!(parse_accelerator("Ctrl").is_none());
    }
}
