//! Data model — schema-compatible with the Electron app's localStorage JSON
//! (`launcher-data`) so backup exports from the old app import cleanly.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LibraryData {
    pub games: Vec<Game>,
    pub folders: Vec<Folder>,
    pub games_folder: Option<String>,
    pub theme: String, // "dark" | "light"
    pub sort_by: String,
    pub per_page: u32,
    /// per_page == "All" in the old app (stored as the string "all"); a bool
    /// here keeps per_page numeric while old JSON still loads.
    pub per_page_all: bool,
    pub accent_color: Option<String>,
    pub replay_enabled: bool,
    pub replay_clip_seconds: u32,
    pub clips_dir: Option<String>,
    pub record_clip_audio: bool,
    pub clip_hotkey_accelerator: String,
    pub clips: Vec<Clip>,
    pub clip_view_mode: String,
    pub layout: String, // library layout: "grid" | "list" | "shelf"
    pub tutorial_done: bool,
}

impl LibraryData {
    pub fn with_defaults() -> Self {
        Self {
            theme: "dark".into(),
            sort_by: "name-asc".into(),
            per_page: 24,
            replay_clip_seconds: 30,
            clip_hotkey_accelerator: "CommandOrControl+Alt+C".into(),
            clip_view_mode: "list".into(),
            layout: "grid".into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub path: String, // exe path or steam:// URL
    pub folder_path: Option<String>,
    pub header: Option<String>, // file path, https URL, or data: URL
    pub folder: String,         // folder id this game belongs to
    pub playtime: u64,          // seconds
    pub tags: Vec<String>,
    pub favorite: bool,
    pub hidden: bool, // excluded from the launcher UI
    pub notes: Option<String>,
    pub header_custom: bool,
    pub color: Option<String>,
    pub path_missing: bool,
    pub last_played: Option<u64>, // epoch ms
    pub sessions: Vec<Session>,   // cap 50
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub start: u64,  // epoch ms
    pub seconds: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub pin: bool,
    pub locked: bool,
    pub pin_code: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub game_name: String,
    pub path: String,
    pub duration: f64,
}

/// True if the path is a protocol URL (steam:// etc.) rather than a real file.
pub fn is_protocol_path(path: &str) -> bool {
    if let Some(idx) = path.find("://") {
        let scheme = &path[..idx];
        !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
            && !scheme.eq_ignore_ascii_case("file")
    } else {
        false
    }
}
