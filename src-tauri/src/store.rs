//! Library persistence: one JSON file at %APPDATA%/muncher/library.json.
//! Same directory the Electron app used as userData (so clips defaults line up).

use crate::model::LibraryData;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("muncher")
}

pub fn library_path() -> PathBuf {
    data_dir().join("library.json")
}

pub fn default_clips_dir() -> PathBuf {
    data_dir().join("clips")
}

pub fn load() -> LibraryData {
    match std::fs::read_to_string(library_path()) {
        Ok(txt) => {
            let mut data = match serde_json::from_str(&txt) {
                Ok(d) => d,
                Err(e) => {
                    // Never silently clobber a library we can't parse: keep the
                    // bad file for recovery, then fall back to defaults.
                    eprintln!("[store] library parse failed: {e}");
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let _ = std::fs::copy(
                        library_path(),
                        data_dir().join(format!("library.json.corrupt-{ts}")),
                    );
                    LibraryData::with_defaults()
                }
            };
            migrate(&mut data);
            data
        }
        Err(_) => LibraryData::with_defaults(),
    }
}

/// The Electron app defaulted to green #7EE787; the new default is crimson.
/// Reset legacy green so the red default actually shows for existing users.
fn migrate(data: &mut LibraryData) {
    if data.layout.trim().is_empty() {
        data.layout = "grid".to_string();
    }
    if let Some(a) = &data.accent_color {
        if a.eq_ignore_ascii_case("#7EE787") {
            data.accent_color = Some("#E5484D".to_string());
        }
    }
    // Storefront launchers (Steam/Riot client shortcuts) imported by earlier
    // scans are not games.
    data.games.retain(|g| !crate::scan::is_launcher_target(&g.path));
}

pub fn save(data: &LibraryData) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir())?;
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(library_path(), json)
}

/// Export to a user-chosen file (compat shape with exportedAt). Returns chosen path.
pub fn export_to(path: std::path::PathBuf, data: &LibraryData) -> std::io::Result<PathBuf> {
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    std::fs::write(&path, json)?;
    Ok(path)
}

/// Import from file. Validates the payload parses as JSON and carries a
/// `games` array (the one field every real export has) before deserializing.
pub fn import_from(path: &std::path::Path) -> Result<LibraryData, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&txt).map_err(|e| format!("invalid file: {e}"))?;
    if !value.get("games").map_or(false, |g| g.is_array()) {
        return Err("invalid file: missing \"games\" array".into());
    }
    let mut data: LibraryData =
        serde_json::from_value(value).map_err(|e| format!("invalid file: {e}"))?;
    migrate(&mut data);
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str, contents: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("muncher_store_{}_{}", std::process::id(), name));
        std::fs::write(&p, contents).unwrap();
        p
    }

    #[test]
    fn import_accepts_old_export_shape() {
        let json = r#"{"games":[{"id":"g1","name":"Hades","path":"C:\\Games\\Hades\\Hades.exe","folder":"f","playtime":60,"sessions":[{"start":1700000000000,"seconds":1200}],"lastPlayed":1700000000000,"headerCustom":true,"pathMissing":true}],"folders":[{"id":"f","name":"Roguelikes","pin":true}],"gamesFolder":"C:\\Games","theme":"light","sortBy":"name-desc","perPage":12,"replayEnabled":true,"replayClipSeconds":45,"clipHotkeyAccelerator":"Ctrl+Alt+K","clipViewMode":"grid","exportedAt":"2024-01-01T00:00:00Z","version":1}"#;
        let p = temp_file("good.json", json);
        let data = import_from(&p).unwrap();
        assert_eq!(data.games.len(), 1);
        let g = &data.games[0];
        assert_eq!(g.name, "Hades");
        assert_eq!(g.playtime, 60);
        assert_eq!(g.last_played, Some(1700000000000));
        assert!(g.header_custom);
        assert!(g.path_missing);
        assert_eq!(g.sessions[0].seconds, 1200);
        assert_eq!(data.sort_by, "name-desc");
        assert_eq!(data.per_page, 12);
        assert!(data.folders[0].pin);
        let _ = std::fs::remove_file(&p);

        // serialize back retains camelCase
        let out = serde_json::to_value(&data).unwrap();
        assert_eq!(out["games"][0]["lastPlayed"], 1700000000000u64);
        assert_eq!(out["games"][0]["headerCustom"], true);
        assert_eq!(out["games"][0]["pathMissing"], true);
        assert_eq!(out["sortBy"], "name-desc");
        assert_eq!(out["replayClipSeconds"], 45);
        assert_eq!(out["clipViewMode"], "grid");
    }

    #[test]
    fn import_rejects_json_without_games_array() {
        let p = temp_file("nogames.json", r#"{"hello":"world"}"#);
        assert!(import_from(&p).is_err());
        let p2 = temp_file("gamesnotarray.json", r#"{"games":42}"#);
        assert!(import_from(&p2).is_err());
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(&p2);
    }

    #[test]
    fn import_rejects_garbage() {
        let p = temp_file("garbage.json", "not json at all");
        assert!(import_from(&p).is_err());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    #[ignore] // manual: parses the live %APPDATA%/muncher/library.json
    fn parse_live_library() {
        let p = std::path::Path::new(&std::env::var("APPDATA").unwrap())
            .join("muncher")
            .join("library.json");
        let txt = std::fs::read_to_string(&p).unwrap();
        match serde_json::from_str::<LibraryData>(&txt) {
            Ok(d) => println!("OK games={}", d.games.len()),
            Err(e) => panic!("PARSE FAIL: {e}"),
        }
    }

    #[test]
    fn migrate_drops_launcher_entries() {
        let mut data = LibraryData::with_defaults();
        let mut steam_client = crate::model::Game::default();
        steam_client.name = "Steam".into();
        steam_client.path = r"C:\Program Files (x86)\Steam\steam.exe".into();
        let mut riot = crate::model::Game::default();
        riot.name = "Riot Client".into();
        riot.path = r"C:\Riot Games\Riot Client\RiotClientServices.exe".into();
        let mut real = crate::model::Game::default();
        real.name = "TEKKEN 8".into();
        real.path = "steam://rungameid/1778820".into();
        data.games = vec![steam_client, riot, real];
        migrate(&mut data);
        assert_eq!(data.games.len(), 1);
        assert_eq!(data.games[0].name, "TEKKEN 8");
    }

    #[test]
    fn legacy_green_accent_migrates_to_crimson() {
        let mut data = crate::model::LibraryData::with_defaults();
        data.accent_color = Some("#7EE787".into());
        migrate(&mut data);
        assert_eq!(data.accent_color.as_deref(), Some("#E5484D"));

        // deliberate custom accents are left alone
        data.accent_color = Some("#123456".into());
        migrate(&mut data);
        assert_eq!(data.accent_color.as_deref(), Some("#123456"));
    }

    #[test]
    fn games_folder_survives_round_trip() {
        // Same serializer save() uses; full camelCase round-trip through disk.
        let mut data = LibraryData::with_defaults();
        data.games_folder = Some(r"C:\Users\Mello\Desktop\Others\Games".into());
        let p = temp_file("roundtrip.json", &serde_json::to_string(&data).unwrap());
        let loaded = import_from(&p).unwrap();
        assert_eq!(loaded.games_folder.as_deref(), Some(r"C:\Users\Mello\Desktop\Others\Games"));
        let _ = std::fs::remove_file(&p);

        // A payload without gamesFolder deserializes to None (not an error).
        let p2 = temp_file("nofolder.json", r#"{"games":[]}"#);
        assert_eq!(import_from(&p2).unwrap().games_folder, None);
        let _ = std::fs::remove_file(&p2);
    }
}
