//! Banner art: Steam store search + hero/header resolution, download to disk.
//! Blocking HTTP (ureq) — call from worker threads only.

use std::path::PathBuf;
use std::time::Duration;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const CDN: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps";

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build()
}

/// Percent-encode a query value (no url crate in the locked dep set).
fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Lowercase alnum-only normalization for store-search scoring.
/// Same normalization the old app used for scan dedup (`normalizeGameName`).
pub fn normalize_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

/// Exact match 200, prefix 100, contains 50, minus |len diff|.
fn score_item(query: &str, candidate: &str) -> i64 {
    let base = if candidate == query {
        200
    } else if candidate.starts_with(query) {
        100
    } else if candidate.contains(query) {
        50
    } else {
        0
    };
    base - (query.len() as i64 - candidate.len() as i64).abs()
}

/// Search Steam store for `name`; best-scored appid (exact 200 / prefix 100 / contains 50,
/// minus |len diff|). Returns None if nothing found.
pub fn search_steam_appid(name: &str) -> Option<u32> {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&cc=us&l=english",
        percent_encode(name)
    );
    let body = agent()
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .ok()?
        .into_reader();
    let v: serde_json::Value = serde_json::from_reader(body).ok()?;
    // storesearch returns items at top level; the old app read res.data.items
    // because axios wraps the body in .data. Accept both shapes.
    let items = v
        .get("items")
        .and_then(|i| i.as_array())
        .or_else(|| {
            v.get("data")
                .and_then(|d| d.get("items"))
                .and_then(|i| i.as_array())
        })?;
    if items.is_empty() {
        return None;
    }
    let norm = normalize_name(name);
    let mut best: Option<(i64, u32)> = None;
    for item in items {
        let id = item.get("id").and_then(|v| v.as_u64());
        let cand = item.get("name").and_then(|v| v.as_str());
        let (Some(id), Some(cand)) = (id, cand) else { continue };
        let s = score_item(&norm, &normalize_name(cand));
        if best.map_or(true, |(bs, _)| s > bs) {
            best = Some((s, id as u32));
        }
    }
    best.map(|(_, id)| id)
        .or_else(|| items[0].get("id").and_then(|v| v.as_u64()).map(|id| id as u32))
}

fn header_url(appid: u32) -> String {
    format!("{CDN}/{appid}/header.jpg")
}

/// Resolve best art for a game name: prefers library_hero.jpg (HEAD-checked) else header.jpg.
pub fn fetch_banner_url(name: &str) -> Option<String> {
    let appid = search_steam_appid(name)?;
    let hero = format!("{CDN}/{appid}/library_hero.jpg");
    let hero_ok = agent()
        .head(&hero)
        .set("User-Agent", USER_AGENT)
        .call()
        .map(|r| r.status() == 200)
        .unwrap_or(false);
    if hero_ok {
        Some(hero)
    } else {
        Some(header_url(appid))
    }
}

/// header.jpg URL for a name (no hero check).
pub fn fetch_header_url(name: &str) -> Option<String> {
    search_steam_appid(name).map(header_url)
}

/// Download a URL to a local file (banners dir), returning the file path.
/// Data: URLs (already-local custom art) pass through untouched.
pub fn download_banner(url: &str, dest_dir: &std::path::Path, game_id: &str) -> Option<PathBuf> {
    if url.starts_with("data:") {
        return None; // caller passes data: URLs through unchanged
    }
    let resp = agent().get(url).set("User-Agent", USER_AGENT).call().ok()?;
    std::fs::create_dir_all(dest_dir).ok()?;
    let dest = dest_dir.join(format!("{game_id}.jpg"));
    let mut file = std::fs::File::create(&dest).ok()?;
    if std::io::copy(&mut resp.into_reader(), &mut file).is_err() {
        let _ = std::fs::remove_file(&dest); // no truncated jpgs
        return None;
    }
    Some(dest)
}

/// Default banners dir: <data_dir>/banners
pub fn banners_dir() -> PathBuf {
    crate::store::data_dir().join("banners")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encode_escapes_spaces_and_unicode() {
        assert_eq!(percent_encode("team fortress 2"), "team%20fortress%202");
        assert_eq!(percent_encode("half-life"), "half-life");
        assert_eq!(percent_encode("héllo"), "h%C3%A9llo");
    }

    #[test]
    fn normalize_strips_non_alnum() {
        assert_eq!(normalize_name("Half-Life 2!"), "halflife2");
        assert_eq!(normalize_name("DOOM (2016)"), "doom2016");
    }

    #[test]
    fn scoring_prefers_exact_then_prefix_then_contains() {
        assert_eq!(score_item("halflife2", "halflife2"), 200);
        assert_eq!(score_item("halflife", "halflife2"), 99);
        assert_eq!(score_item("life", "halflife2"), 45);
        assert!(score_item("halflife2", "halflife2") > score_item("halflife", "halflife2"));
    }
}
