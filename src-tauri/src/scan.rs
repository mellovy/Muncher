//! Game scanning: local folders (best-exe heuristic) and Steam (registry + acf + localconfig.vdf).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedGame {
    pub name: String,
    pub path: String,
    /// Steam header URL or local folder (for local scans: None).
    pub header: Option<String>,
    /// The game's own top-level dir (local scans only — the old app's
    /// scan-exes `folderPath`, used for safe folder deletion).
    pub folder_path: Option<String>,
    pub playtime_seconds: u64,
}

/// Steam install path: HKCU\Software\Valve\Steam\SteamPath via `reg query`,
/// falling back to Program Files candidates.
pub fn steam_install_path() -> Option<String> {
    if let Ok(output) = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                // e.g. "    SteamPath    REG_SZ    c:/program files (x86)/steam"
                if let Some(idx) = line.find("REG_SZ") {
                    let path = line[idx + "REG_SZ".len()..].trim();
                    if !path.is_empty() && Path::new(path).is_dir() {
                        return Some(path.to_string());
                    }
                }
            }
        }
    }
    for fallback in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        if Path::new(fallback).is_dir() {
            return Some(fallback.to_string());
        }
    }
    None
}

/// Scan one Steam install: parse libraryfolders.vdf, then appmanifest_*.acf per library;
/// import playtime minutes from userdata/*/config/localconfig.vdf (max across profiles).
/// Denylist: Steamworks Common Redistributables, Steam Linux Runtime, Proton*, *redistributables.
pub fn scan_steam_games() -> Vec<ScannedGame> {
    let mut games = Vec::new();
    let Some(steam) = steam_install_path() else {
        return games;
    };
    let steam = PathBuf::from(steam);

    let mut libraries: Vec<PathBuf> = std::fs::read_to_string(
        steam.join("steamapps").join("libraryfolders.vdf"),
    )
    .map(|txt| {
        vdf_values_for_key(&txt, "path")
            .into_iter()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .collect()
    })
    .unwrap_or_default();
    if libraries.is_empty() {
        libraries.push(steam.clone());
    }
    let mut seen_libs: HashSet<String> = HashSet::new();
    libraries.retain(|p| seen_libs.insert(p.to_string_lossy().to_lowercase()));

    // Playtime: max minutes per appid across all userdata profiles.
    let mut playtimes: HashMap<String, u64> = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(steam.join("userdata")) {
        for profile in rd.flatten() {
            let localconfig = profile.path().join("config").join("localconfig.vdf");
            if let Ok(txt) = std::fs::read_to_string(&localconfig) {
                for (appid, minutes) in playtime_minutes_from_localconfig(&txt) {
                    let slot = playtimes.entry(appid).or_insert(0);
                    if minutes > *slot {
                        *slot = minutes;
                    }
                }
            }
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    for lib in libraries {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !(fname.starts_with("appmanifest_") && fname.ends_with(".acf")) {
                continue;
            }
            let appid = fname["appmanifest_".len()..fname.len() - ".acf".len()].to_string();
            if appid.is_empty() || !seen.insert(appid.clone()) {
                continue;
            }
            let Ok(txt) = std::fs::read_to_string(&p) else {
                continue;
            };
            let Some(name) = vdf_values_for_key(&txt, "name").into_iter().next() else {
                continue;
            };
            if denylisted(&name) {
                continue;
            }
            let minutes = playtimes.get(&appid).copied().unwrap_or(0);
            games.push(ScannedGame {
                name,
                path: format!("steam://rungameid/{appid}"),
                header: Some(format!(
                    "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/header.jpg"
                )),
                folder_path: None,
                playtime_seconds: minutes * 60,
            });
        }
    }
    games
}

/// Names the old app refused to import as games.
fn denylisted(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    n == "steamworks common redistributables"
        || n.starts_with("steam linux runtime")
        || n.starts_with("proton")
        || n.ends_with("redistributables")
}

/// Tokenize Valve KeyValues text: quoted strings (with \\ and \" unescaped)
/// plus brace tokens. Regex-free on purpose — vdf nests ("tags", depots).
fn vdf_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '"' => {
                let mut s = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\'
                        && i + 1 < chars.len()
                        && (chars[i + 1] == '"' || chars[i + 1] == '\\')
                    {
                        s.push(chars[i + 1]);
                        i += 2;
                    } else {
                        s.push(chars[i]);
                        i += 1;
                    }
                }
                i += 1; // closing quote
                tokens.push(s);
            }
            '{' | '}' => {
                tokens.push(chars[i].to_string());
                i += 1;
            }
            _ => i += 1,
        }
    }
    tokens
}

/// Values of every `"key" "value"` pair at any nesting depth (brace-matched,
/// so a nested block's contents can never be mistaken for a value).
fn vdf_values_for_key(text: &str, key: &str) -> Vec<String> {
    let tokens = vdf_tokens(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == key
            && i + 1 < tokens.len()
            && tokens[i + 1] != "{"
            && tokens[i + 1] != "}"
        {
            out.push(tokens[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

/// Per-appid playtime (minutes) from one userdata/*/config/localconfig.vdf.
fn playtime_minutes_from_localconfig(text: &str) -> Vec<(String, u64)> {
    let tokens = vdf_tokens(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == "apps" && tokens.get(i + 1).map_or(false, |t| t == "{") {
            // Walk the apps block contents [start..end).
            let start = i + 2;
            let mut depth = 0usize;
            let mut end = start;
            while end < tokens.len() {
                match tokens[end].as_str() {
                    "{" => depth += 1,
                    "}" => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
                end += 1;
            }
            let mut k = start;
            while k + 1 < end {
                if tokens[k + 1] != "{" {
                    k += 1;
                    continue;
                }
                // appid sub-block: contents start at k+2, scan at its depth 0 for Playtime.
                let appid = tokens[k].clone();
                let mut depth = 0usize;
                let mut m = k + 2;
                let mut minutes: Option<u64> = None;
                while m < end {
                    match tokens[m].as_str() {
                        "{" => depth += 1,
                        "}" => {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        }
                        "Playtime" if depth == 0 => {
                            if let Some(v) = tokens.get(m + 1).and_then(|t| t.parse().ok()) {
                                minutes = Some(v);
                            }
                        }
                        _ => {}
                    }
                    m += 1;
                }
                if let Some(min) = minutes {
                    out.push((appid, min));
                }
                k = m + 1;
            }
            break; // only one apps block per localconfig
        }
        i += 1;
    }
    out
}

const JUNK_EXE_MARKERS: &[&str] = &[
    "unins",
    "uninstall",
    "crashpad",
    "vcredist",
    "dxsetup",
    "redist",
    "setup",
    "installer",
    "easyanticheat",
    "battleye",
    "python",
    "curl",
    "7z",
    "directx",
    "helper",
    "updater",
    "unitycrashhandler",
];

const SIZE_MB: u64 = 1024 * 1024;
const WALK_DEPTH_CAP: usize = 12;

fn is_junk_exe(basename_lower: &str) -> bool {
    JUNK_EXE_MARKERS.iter().any(|m| basename_lower.contains(m))
}

/// Storefront launchers (shortcut targets) — never imported as games.
const LAUNCHER_TARGETS: &[&str] = &["steam.exe", "riotclientservices.exe", "riotclientux.exe"];

/// True when this path points at a storefront launcher (Steam/Riot client).
pub fn is_launcher_target(path: &str) -> bool {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| LAUNCHER_TARGETS.contains(&n.to_lowercase().as_str()))
        .unwrap_or(false)
}

/// Whether a directory is a safe "shared games root" to sweep for sibling game
/// folders: not a drive root, not Windows/Program Files/AppData/system, not a
/// special user-profile dir (Desktop/Documents/Downloads/...), not home.
fn scannable_games_root(root: &Path) -> bool {
    if root.parent().is_none() {
        return false; // drive root
    }
    let lower = root.to_string_lossy().to_lowercase();
    const BLOCKED: &[&str] = &[
        "\\windows\\",
        "\\program files",
        "\\programdata",
        "\\appdata",
        "\\temp\\",
    ];
    if BLOCKED.iter().any(|b| lower.contains(b)) {
        return false;
    }
    if let Some(home) = dirs::home_dir() {
        if root == home || root.parent() == Some(home.as_path()) {
            return false; // home itself or a standard user folder (Desktop, Documents…)
        }
    }
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    !matches!(
        name.as_str(),
        "desktop" | "documents" | "downloads" | "pictures" | "videos" | "music" | "users" | "public"
    )
}

/// +200 exact stem/folder match, +100 containment either way, -3 per dir
/// depth, + size in MB. Exact beats partial beats size at equal depth.
fn exe_score(stem: &str, folder_name: &str, depth: usize, size: u64) -> i64 {
    let stem = stem.to_lowercase();
    let folder = folder_name.to_lowercase();
    let mut score = (size / SIZE_MB) as i64;
    if stem == folder {
        score += 200;
    } else if stem.contains(&folder) || folder.contains(&stem) {
        score += 100;
    }
    score - 3 * depth as i64
}

/// Scan a local games folder one level deep plus top-level shortcuts:
/// - subdir = one game candidate, best-exe heuristic (exact/partial folder-name
///   match 200/100, -3*depth, +size/1MB);
/// - *.lnk = one game per shortcut, target exe resolved via the shell's own
///   resolver (WScript.Shell), `folderPath` = target exe's parent dir;
/// - *.url = one game per internet shortcut; `steam://rungameid/<id>` gets the
///   Steam CDN header, other URLs stay protocol paths.
/// Junk-exe filter: unins*/uninstall/crashpad/vcredist/dxsetup/redist/setup/
/// installer/easyanticheat/battleye/python/curl/7z/directx/helper/updater.
pub fn scan_local_folder(folder: &Path) -> Vec<ScannedGame> {
    let mut games = Vec::new();
    let Ok(rd) = std::fs::read_dir(folder) else {
        return games;
    };
    // Lazily resolved once, only when a .lnk actually shows up.
    let mut lnk_targets: Option<HashMap<String, String>> = None;
    // Shared game roots discovered from shortcut targets (swept after the loop).
    let mut sibling_roots: Vec<PathBuf> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        let Some(fname) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        if path.is_dir() {
            let mut best: Option<(i64, PathBuf)> = None;
            let mut junk_best: Option<(i64, PathBuf)> = None;
            walk_exes(&path, 0, &fname, &mut best, &mut junk_best);
            // Old-app parity: when every exe in the tree is junk (e.g. only a
            // Setup.exe), still pick the best junk one instead of dropping the game.
            if let Some((_, exe)) = best.or(junk_best) {
                games.push(ScannedGame {
                    name: fname,
                    path: exe.to_string_lossy().into_owned(),
                    header: None,
                    folder_path: Some(path.to_string_lossy().into_owned()),
                    playtime_seconds: 0,
                });
            }
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        if ext.eq_ignore_ascii_case("lnk") {
            let targets = lnk_targets.get_or_insert_with(|| resolve_lnk_targets(folder));
            let Some(target) = targets.get(&fname) else {
                continue; // unresolved shortcut -> skip, never guess
            };
            if is_launcher_target(target) {
                continue; // Steam / Riot Client are launchers, not games
            }
            // Deliberate shortcuts are respected as-is: no junk-exe filtering
            // here (unlike folder scans) — e.g. Roblox Studio is a valid entry.
            if let Some(root) = Path::new(target)
                .parent()
                .and_then(|p| p.parent())
                .filter(|r| scannable_games_root(r))
            {
                if !sibling_roots.iter().any(|r| r == root) {
                    sibling_roots.push(root.to_path_buf());
                }
            }
            games.push(ScannedGame {
                name: name.to_string(),
                path: target.clone(),
                header: None,
                folder_path: Path::new(target)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned()),
                playtime_seconds: 0,
            });
        } else if ext.eq_ignore_ascii_case("url") {
            let Some(url) = std::fs::read(&path)
                .ok()
                .and_then(|bytes| parse_url_shortcut(&read_text_any(&bytes)))
            else {
                continue;
            };
            games.push(ScannedGame {
                name: name.to_string(),
                header: steam_appid_from_url(&url).map(|id| {
                    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg")
                }),
                path: url,
                folder_path: None,
                playtime_seconds: 0,
            });
        }
    }

    // Shortcut targets often live in a shared games root (e.g. a Games
    // collection) where only some game dirs have shortcuts. Sweep those roots
    // for sibling game dirs so nothing stays buried. Junk-only dirs are ignored.
    let have: HashSet<String> = games
        .iter()
        .filter_map(|g| g.folder_path.as_ref())
        .map(|p| p.to_lowercase())
        .collect();
    for root in sibling_roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in rd.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let dir_str = dir.to_string_lossy().into_owned();
            if have.contains(&dir_str.to_lowercase()) {
                continue;
            }
            // A game already lives inside this dir (weak name match missed it) —
            // don't import the dir as a second game.
            let dir_prefix = format!("{}\\", dir_str.to_lowercase());
            if games
                .iter()
                .any(|g| g.path.to_lowercase().starts_with(&dir_prefix))
            {
                continue;
            }
            let Some(name) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
                continue;
            };
            let mut best: Option<(i64, PathBuf)> = None;
            let mut junk_best: Option<(i64, PathBuf)> = None;
            walk_exes(&dir, 0, &name, &mut best, &mut junk_best);
            if let Some((_, exe)) = best {
                games.push(ScannedGame {
                    name,
                    path: exe.to_string_lossy().into_owned(),
                    header: None,
                    folder_path: Some(dir_str),
                    playtime_seconds: 0,
                });
            }
        }
    }
    games
}

/// Resolve every top-level *.lnk in `folder` to its target path using the
/// shell's own resolver (WScript.Shell) in one PowerShell round-trip.
/// Returns {file name -> target path}; empty map on any failure.
fn resolve_lnk_targets(folder: &Path) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let dir = folder.to_string_lossy().replace('\'', "''");
    let script = format!(
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8;\
         $sh=New-Object -ComObject WScript.Shell;\
         Get-ChildItem -LiteralPath '{dir}' -Filter *.lnk -File -ErrorAction SilentlyContinue |\
         ForEach-Object {{ $t=$sh.CreateShortcut($_.FullName).TargetPath;\
         if($t){{ $_.Name + [char]9 + $t }} }}"
    );
    let Ok(outp) = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
    else {
        return out;
    };
    if !outp.status.success() {
        return out;
    }
    for line in String::from_utf8_lossy(&outp.stdout).lines() {
        let line = line.trim_start_matches('\u{feff}');
        if let Some((name, target)) = line.split_once('\t') {
            let target = target.trim();
            if !target.is_empty() {
                out.insert(name.trim().to_string(), target.to_string());
            }
        }
    }
    out
}

/// Decode shortcut text: UTF-16 (BOM) or UTF-8 (BOM tolerated).
fn read_text_any(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(
            &rest
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        ),
        [0xFE, 0xFF, rest @ ..] => String::from_utf16_lossy(
            &rest
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        ),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// First non-empty `URL=` line of a .url (InternetShortcut) file.
fn parse_url_shortcut(text: &str) -> Option<String> {
    text.lines().map(str::trim).find_map(|line| {
        let (key, value) = line.split_once('=')?;
        let value = value.trim();
        (key.trim().eq_ignore_ascii_case("URL") && !value.is_empty()).then(|| value.to_string())
    })
}

/// Steam store appid from a `steam://rungameid/<id>` URL.
fn steam_appid_from_url(url: &str) -> Option<&str> {
    const PREFIX: &str = "steam://rungameid/";
    let rest = url.get(PREFIX.len()..)?;
    if !url[..PREFIX.len()].eq_ignore_ascii_case(PREFIX) {
        return None;
    }
    let id = &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())];
    (!id.is_empty()).then_some(id)
}

fn walk_exes(
    dir: &Path,
    depth: usize,
    folder_name: &str,
    best: &mut Option<(i64, PathBuf)>,
    junk_best: &mut Option<(i64, PathBuf)>,
) {
    if depth > WALK_DEPTH_CAP {
        return; // ponytail: depth cap, same ceiling as folder_size
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_exes(&p, depth + 1, folder_name, &mut *best, &mut *junk_best);
            continue;
        }
        let is_exe = p
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e.eq_ignore_ascii_case("exe"));
        if !is_exe {
            continue;
        }
        let Some(basename) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let junk = is_junk_exe(&basename.to_lowercase());
        let stem = p.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let score = exe_score(stem, folder_name, depth, size);
        let slot: &mut Option<(i64, PathBuf)> = if junk { &mut *junk_best } else { &mut *best };
        if slot.as_ref().map_or(true, |(bs, _)| score > *bs) {
            *slot = Some((score, p));
        }
    }
}

/// Which of these paths no longer exist (protocol URLs skipped).
pub fn check_paths(paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .filter(|p| !crate::model::is_protocol_path(p) && !Path::new(p.as_str()).exists())
        .cloned()
        .collect()
}

/// `{epoch_ms}-{counter:x}` id, same shape as ui::util::new_id (the grid's
/// recent/oldest-added sorts parse the ms prefix).
fn new_scan_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    format!("{}-{:x}", ms, N.fetch_add(1, Ordering::Relaxed))
}

/// Merge scanned games into the library with the old app's addNewGames
/// semantics: an exact-path match is skipped silently, a normalized-name match
/// (lowercase alnum only — "HADES!!" collides with "Hades") counts as a skipped
/// duplicate, everything else is appended as a new Game. Existing games are
/// never modified (their playtime/fields can't be clobbered). Scanned playtime
/// (Steam minutes) is kept for the new entry.
/// Returns (added, duplicates).
pub fn import_scanned(
    games: &mut Vec<crate::model::Game>,
    scanned: &[ScannedGame],
) -> (usize, usize) {
    let mut existing_paths: HashSet<String> = games.iter().map(|g| g.path.clone()).collect();
    let mut existing_norms: HashSet<String> = games
        .iter()
        .map(|g| crate::banner::normalize_name(&g.name))
        .collect();
    // One game per folder: a dir that already holds a game must not be
    // re-imported under a different name (e.g. shortcut resolution failing
    // on one run makes the sibling sweep pick a different exe).
    let mut existing_folders: HashSet<String> = games
        .iter()
        .filter_map(|g| g.folder_path.as_ref())
        .map(|p| p.to_lowercase())
        .collect();
    let (mut added, mut duplicates) = (0usize, 0usize);
    for s in scanned {
        if existing_paths.contains(&s.path) {
            continue;
        }
        if let Some(fp) = &s.folder_path {
            if !existing_folders.insert(fp.to_lowercase()) {
                duplicates += 1;
                continue;
            }
        }
        if !existing_norms.insert(crate::banner::normalize_name(&s.name)) {
            duplicates += 1;
            continue;
        }
        existing_paths.insert(s.path.clone());
        games.push(crate::model::Game {
            id: new_scan_id(),
            name: s.name.clone(),
            path: s.path.clone(),
            folder_path: s.folder_path.clone(),
            header: s.header.clone(),
            playtime: s.playtime_seconds,
            ..Default::default()
        });
        added += 1;
    }
    (added, duplicates)
}

/// Recursive byte size of a folder (symlinks skipped, depth cap 12).
/// Missing folder -> None. Run from a worker thread.
pub fn folder_size(path: &Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?; // missing -> None
    if !meta.is_dir() {
        return Some(0);
    }
    Some(folder_size_walk(path, 0))
}

fn folder_size_walk(dir: &Path, depth: usize) -> u64 {
    if depth > WALK_DEPTH_CAP {
        return 0; // ponytail: depth cap, oversized trees undercount
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            total += folder_size_walk(&entry.path(), depth + 1);
        } else {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY_VDF: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"contentid"		"12345"
		"totalsize"		"0"
		"apps"
		{
			"570"		"100"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"label"		""
		"contentid"		"67890"
		"totalsize"		"0"
		"tags"
		{
			"1"		"awesome"
		}
		"apps"
		{
			"440"		"200"
		}
	}
}
"#;

    #[test]
    fn vdf_parser_handles_nested_blocks() {
        let paths = vdf_values_for_key(LIBRARY_VDF, "path");
        assert_eq!(
            paths,
            vec!["C:\\Program Files (x86)\\Steam", "D:\\SteamLibrary"]
        );
        // tags values must not leak in
        assert_eq!(vdf_values_for_key(LIBRARY_VDF, "awesome").len(), 0);
    }

    #[test]
    fn appmanifest_name_extracted() {
        let acf = r#"
"AppState"
{
	"appid"		"440"
	"universe"		"1"
	"name"		"Team Fortress 2"
	"StateFlags"		"4"
	"installdir"		"Team Fortress 2"
	"InstalledDepots"
	{
		"441"
		{
			"manifest"		"123"
		}
	}
}
"#;
        let names = vdf_values_for_key(acf, "name");
        assert_eq!(names.first().map(String::as_str), Some("Team Fortress 2"));
    }

    #[test]
    fn playtime_parsed_from_localconfig() {
        let lc = r#"
"UserLocalConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"apps"
				{
					"440"
					{
						"Playtime"		"300"
						"LastPlayed"		"1600000000"
					}
					"570"
					{
						"Playtime"		"45"
						"cloud" { "x" "y" }
					}
				}
			}
		}
	}
}
"#;
        let mut got: HashMap<String, u64> =
            playtime_minutes_from_localconfig(lc).into_iter().collect();
        assert_eq!(got.remove("440"), Some(300));
        assert_eq!(got.remove("570"), Some(45));
        assert!(got.is_empty());
    }

    #[test]
    fn denylist_matches_spec() {
        assert!(denylisted("Steamworks Common Redistributables"));
        assert!(denylisted("Steam Linux Runtime 3.0 (sniper)"));
        assert!(denylisted("Proton 9.0 (beta)"));
        assert!(denylisted("DirectX June 2010 Redistributables"));
        assert!(!denylisted("Team Fortress 2"));
        assert!(!denylisted("Half-Life 2"));
    }

    #[test]
    fn best_exe_scoring_table() {
        assert_eq!(exe_score("mygame", "MyGame", 0, 0), 200);
        assert_eq!(exe_score("mygame2", "MyGame", 0, 0), 100);
        assert_eq!(exe_score("other", "MyGame", 0, 40 * SIZE_MB), 40);
        // exact beats partial beats size
        assert!(exe_score("mygame", "MyGame", 0, 0) > exe_score("mygame2", "MyGame", 0, 0));
        assert!(
            exe_score("mygame2", "MyGame", 0, 0) > exe_score("other", "MyGame", 0, 40 * SIZE_MB)
        );
        // depth penalty
        assert_eq!(exe_score("mygame", "MyGame", 3, 0), 191);
        // containment either direction
        assert_eq!(exe_score("super", "superhot", 0, 0), 100);
    }

    #[test]
    fn junk_filter_skips_uninstaller_names() {
        for junk in [
            "Uninstall.exe",
            "unins000.exe",
            "vcredist_x64.exe",
            "EasyAntiCheat_Setup.exe",
            "dxwebsetup.exe",
            "7zFM.exe",
            "crashpad_handler.exe",
            "GameUpdater.exe",
            "RobloxStudioInstaller.exe",
        ] {
            assert!(is_junk_exe(&junk.to_lowercase()), "{junk} should be junk");
        }
        assert!(!is_junk_exe("mygame.exe"));
        assert!(!is_junk_exe("hades.exe"));
    }

    #[test]
    fn protocol_path_classification() {
        assert!(crate::model::is_protocol_path("steam://rungameid/570"));
        assert!(crate::model::is_protocol_path("http://example.com/x"));
        assert!(!crate::model::is_protocol_path("file:///C:/games/x.exe"));
        assert!(!crate::model::is_protocol_path(r"C:\Games\x.exe"));
        assert!(!crate::model::is_protocol_path(""));
    }

    #[test]
    fn scan_local_folder_picks_best_exe() {
        let root = std::env::temp_dir().join(format!("muncher_scan_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("My Game");
        std::fs::create_dir_all(game.join("helper")).unwrap();
        std::fs::create_dir_all(root.join("Empty")).unwrap();
        std::fs::write(game.join("My Game.exe"), b"MZ").unwrap();
        std::fs::write(game.join("Uninstall.exe"), b"MZ").unwrap();
        std::fs::write(game.join("helper").join("side.exe"), b"MZ").unwrap();
        std::fs::write(
            root.join("Foo.url"),
            "[InternetShortcut]\r\nURL=steam://rungameid/570\r\nIconIndex=0\r\n",
        )
        .unwrap();

        let mut games = scan_local_folder(&root);
        games.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(games.len(), 2, "empty subdirs are skipped, urls are games");
        let url_game = games.iter().find(|g| g.name == "Foo").unwrap();
        assert_eq!(url_game.path, "steam://rungameid/570");
        assert_eq!(
            url_game.header.as_deref(),
            Some("https://cdn.cloudflare.steamstatic.com/steam/apps/570/header.jpg")
        );
        assert!(url_game.folder_path.is_none());
        let dir_game = games.iter().find(|g| g.name == "My Game").unwrap();
        assert!(dir_game.path.ends_with("My Game.exe"), "got {}", dir_game.path);
        assert_eq!(dir_game.playtime_seconds, 0);
        assert!(dir_game.header.is_none());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn url_shortcut_parsing() {
        let txt = "[InternetShortcut]\r\nURL=steam://rungameid/1449200\r\nIconIndex=0\r\n";
        assert_eq!(
            parse_url_shortcut(txt).as_deref(),
            Some("steam://rungameid/1449200")
        );
        assert_eq!(parse_url_shortcut("[InternetShortcut]\nIconFile=x.ico"), None);
        assert_eq!(
            parse_url_shortcut("  url = https://example.com/game  \n").as_deref(),
            Some("https://example.com/game")
        );
        let utf16 = [
            0xFF, 0xFE, b'U', 0, b'R', 0, b'L', 0, b'=', 0, b'x', 0, b':', 0,
        ];
        assert_eq!(parse_url_shortcut(&read_text_any(&utf16)).as_deref(), Some("x:"));
    }

    #[test]
    fn steam_appid_from_url_parsing() {
        assert_eq!(steam_appid_from_url("steam://rungameid/1449200"), Some("1449200"));
        assert_eq!(steam_appid_from_url("STEAM://RUNGAMEID/42"), Some("42"));
        assert_eq!(steam_appid_from_url("steam://rungameid/"), None);
        assert_eq!(steam_appid_from_url("https://store.steampowered.com/app/42"), None);
        assert_eq!(steam_appid_from_url("steam://rungameid/12abc"), Some("12"));
    }

    #[test]
    #[ignore] // manual: scans the real user games folder
    fn scan_real_user_folder() {
        let folder = Path::new(r"C:\Users\Mello\Desktop\Others\Games");
        if !folder.is_dir() {
            return;
        }
        let games = scan_local_folder(folder);
        for g in &games {
            println!("{} -> {} | folder={:?}", g.name, g.path, g.folder_path);
        }
        assert!(!games.is_empty());
    }

    #[test]
    fn check_paths_filters_missing_and_protocols() {
        let existing =
            std::env::temp_dir().join(format!("muncher_exists_{}.txt", std::process::id()));
        std::fs::write(&existing, b"x").unwrap();
        let missing = r"Z:\__definitely_missing__\muncher.exe".to_string();
        let out = check_paths(&[
            existing.to_string_lossy().into_owned(),
            missing.clone(),
            "steam://rungameid/570".to_string(),
        ]);
        assert_eq!(out, vec![missing]);
        let _ = std::fs::remove_file(&existing);
    }

    #[test]
    fn folder_size_sums_recursively() {
        let root = std::env::temp_dir().join(format!("muncher_size_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let sub = root.join("a").join("b");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(root.join("a").join("f1.bin"), vec![0u8; 1000]).unwrap();
        std::fs::write(sub.join("f2.bin"), vec![0u8; 500]).unwrap();
        assert_eq!(folder_size(&root), Some(1500));
        assert_eq!(folder_size(&root.join("missing")), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn sg(name: &str, path: &str) -> ScannedGame {
        ScannedGame {
            name: name.into(),
            path: path.into(),
            ..Default::default()
        }
    }

    #[test]
    fn import_scanned_dedups_and_never_clobbers() {
        use crate::model::Game;
        let mut lib = vec![Game {
            id: "1".into(),
            name: "Hades".into(),
            path: r"C:\H\hades.exe".into(),
            playtime: 3600,
            ..Default::default()
        }];
        let scanned = vec![
            sg("Hades", r"C:\H\hades.exe"),       // exact path -> skipped silently
            sg("HADES!!", r"D:\Steam\hades.exe"), // normalized-name dup -> counted
            sg("Celeste", r"C:\G\Celeste\Celeste.exe"), // new
        ];
        let (added, dups) = import_scanned(&mut lib, &scanned);
        assert_eq!((added, dups), (1, 1));
        assert_eq!(lib.len(), 2);
        // Existing game untouched (no clobber).
        assert_eq!(lib[0].playtime, 3600);
        assert_eq!(lib[0].path, r"C:\H\hades.exe");
        // New game: fresh ms-prefixed id, scanned fields carried over.
        let c = &lib[1];
        assert_eq!(c.name, "Celeste");
        assert_eq!(c.path, r"C:\G\Celeste\Celeste.exe");
        assert!(c.id.split('-').next().unwrap().parse::<u64>().is_ok());
        assert!(c.folder.is_empty());
    }

    #[test]
    fn import_scanned_empty_folder_scan_is_noop() {
        use crate::model::Game;
        let mut lib = vec![Game::default()];
        let (added, dups) = import_scanned(&mut lib, &[]);
        assert_eq!((added, dups), (0, 0));
        assert_eq!(lib.len(), 1);
    }

    #[test]
    fn scan_local_folder_picks_nested_exact_and_filters_junk() {
        let root = std::env::temp_dir().join(format!("muncher_scanfix_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Exact-match exe nested two dirs deep, junk + a shallow partial-match
        // decoy alongside (200-6+4 beats 100+0).
        let celeste = root.join("Celeste");
        std::fs::create_dir_all(celeste.join("Bin").join("Win64")).unwrap();
        std::fs::write(celeste.join("Bin").join("Win64").join("Celeste.exe"), vec![0u8; 5_000_000])
            .unwrap();
        std::fs::write(celeste.join("Uninstall.exe"), b"MZ").unwrap();
        std::fs::write(celeste.join("redist_x64.exe"), b"MZ").unwrap();
        std::fs::write(celeste.join("CelesteEditor.exe"), b"MZ").unwrap();
        // Subdir with no exe at all -> skipped entirely (a junk-ONLY dir still
        // imports via the fallback; covered by scan_local_folder_junk_only_still_imports).
        let empty = root.join("EmptyGame");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(empty.join("readme.txt"), b"no exe").unwrap();
        std::fs::write(empty.join("data.bin"), b"x").unwrap();
        // Top-level file -> ignored.
        std::fs::write(root.join("stray.exe"), b"MZ").unwrap();

        let games = scan_local_folder(&root);
        assert_eq!(games.len(), 1, "no-exe subdir and top-level file excluded");
        let g = &games[0];
        assert_eq!(g.name, "Celeste");
        assert!(g.path.ends_with("Celeste.exe"), "got {}", g.path);
        assert_eq!(g.folder_path.as_deref(), Some(celeste.to_string_lossy().as_ref()));
        assert_eq!(g.playtime_seconds, 0);
        assert!(g.header.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_local_folder_junk_only_still_imports() {
        // Old-app parity: a game dir whose ONLY exe is junk (Setup.exe) must
        // still import, else whole libraries silently vanish from the scan.
        let root = std::env::temp_dir().join(format!("muncher_junkonly_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("OnlySetup");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("Setup.exe"), b"MZ").unwrap();
        std::fs::write(game.join("data.pak"), b"x").unwrap();

        let games = scan_local_folder(&root);
        assert_eq!(games.len(), 1);
        assert!(games[0].path.ends_with("Setup.exe"), "got {}", games[0].path);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_local_folder_missing_dir_is_empty_not_panic() {
        let missing = std::env::temp_dir().join(format!("muncher_nope_{}", std::process::id()));
        assert!(scan_local_folder(&missing).is_empty());
        assert!(scan_local_folder(&std::env::temp_dir().join("definitely-not-here-42")).is_empty());
    }
}
