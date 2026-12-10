//! CPN Design themes catalog fetch/cache.
//!
//! Catalog archive: https://github.com/Control-Panel-Network/CPN-Themes

use crate::account::{data_dir, now_unix};
use crate::panel_theme::{DesignTokens, ThemeBackground};
use crate::plugins_catalog::curl_bytes;
use crate::theme_animation::ThemeAnimation;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const CACHE_SECS: u64 = 3600;
const CATALOG_REPO: &str = "Control-Panel-Network/CPN-Themes";
const CATALOG_TARBALL: &str =
    "https://codeload.github.com/Control-Panel-Network/CPN-Themes/tar.gz/refs/heads/main";

fn default_free_pricing() -> String {
    "free".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeCatalogEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    #[serde(default = "default_free_pricing")]
    pub pricing: String,
    #[serde(default)]
    pub grant_plugin: String,
    #[serde(default)]
    pub purchase_url: String,
    #[serde(default)]
    pub store_url: String,
    pub tokens: DesignTokens,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ThemeBackground>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<ThemeAnimation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ThemesCache {
    fetched_at_unix: u64,
    entries: Vec<ThemeCatalogEntry>,
}

pub fn themes_repo_url() -> &'static str {
    "https://github.com/Control-Panel-Network/CPN-Themes"
}

pub fn themes_repo_slug() -> &'static str {
    CATALOG_REPO
}

fn cache_path() -> PathBuf {
    data_dir().join("theme-catalog-cache.json")
}
fn catalog_assets_root() -> PathBuf {
    data_dir().join("theme-catalog-assets")
}

fn cache_extracted_theme_assets(theme_id: &str, theme_src: &Path) {
    let id = theme_id.trim().to_ascii_lowercase();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return;
    }
    let src_assets = theme_src.join("assets");
    if !src_assets.is_dir() {
        return;
    }
    let dest = catalog_assets_root().join(&id);
    if fs::create_dir_all(&dest).is_err() {
        return;
    }
    for name in [
        "preview.webp",
        "bg.webp",
        "preview.png",
        "bg.png",
        "preview.jpg",
        "bg.jpg",
        "preview.jpeg",
        "bg.jpeg",
        "preview.svg",
        "bg.svg",
    ] {
        let from = src_assets.join(name);
        if from.is_file() {
            let _ = fs::copy(&from, dest.join(name));
        }
    }
}

fn cache_is_fresh(cache: &ThemesCache) -> bool {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|v| v.as_secs())
        .unwrap_or(0);
    now.saturating_sub(cache.fetched_at_unix) < CACHE_SECS
}

fn load_cache() -> Option<ThemesCache> {
    let raw = fs::read_to_string(cache_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_cache(entries: &[ThemeCatalogEntry]) -> Result<(), String> {
    let cache = ThemesCache {
        fetched_at_unix: now_unix(),
        entries: entries.to_vec(),
    };
    let path = cache_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create data dir: {error}"))?;
    }
    let raw = serde_json::to_string_pretty(&cache)
        .map_err(|error| format!("Could not serialize theme cache: {error}"))?;
    fs::write(&path, raw).map_err(|error| format!("Could not write theme cache: {error}"))?;
    Ok(())
}

#[derive(Debug, Deserialize)]
struct ThemeJsonFile {
    #[serde(default)]
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    version: String,
    #[serde(default = "default_free_pricing")]
    pricing: String,
    #[serde(default)]
    grant_plugin: String,
    tokens: DesignTokens,
    #[serde(default)]
    background: Option<ThemeBackground>,
    #[serde(default)]
    animation: Option<ThemeAnimation>,
}

fn parse_theme_file(fallback_id: &str, body: &str) -> Result<ThemeCatalogEntry, String> {
    let parsed: ThemeJsonFile =
        serde_json::from_str(body).map_err(|error| format!("Invalid theme.json: {error}"))?;
    let id = if parsed.id.trim().is_empty() {
        fallback_id.to_string()
    } else {
        parsed.id.trim().to_string()
    };
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err("Theme id is invalid".into());
    }
    let tokens = parsed.tokens.validate()?;
    let background = match parsed.background {
        Some(bg) => {
            let validated = bg.validate()?;
            if validated.is_empty() {
                None
            } else {
                Some(validated)
            }
        }
        None => None,
    };
    let animation = match parsed.animation {
        Some(animation) => Some(animation.validate()?),
        None => None,
    };
    Ok(ThemeCatalogEntry {
        id,
        name: parsed.name.trim().to_string(),
        description: if parsed.description.trim().is_empty() {
            "No description provided.".into()
        } else {
            parsed.description.trim().to_string()
        },
        author: if parsed.author.trim().is_empty() {
            "Control Panel Network".into()
        } else {
            parsed.author.trim().to_string()
        },
        version: if parsed.version.trim().is_empty() {
            "1.0.0".into()
        } else {
            parsed.version.trim().to_string()
        },
        pricing: if parsed.pricing.trim().is_empty() {
            default_free_pricing()
        } else {
            parsed.pricing.trim().to_ascii_lowercase()
        },
        grant_plugin: parsed.grant_plugin.trim().to_ascii_lowercase(),
        purchase_url: String::new(),
        store_url: String::new(),
        tokens,
        background,
        animation,
    })
}

/// Public parser for install/apply paths that load `theme.json` from disk.
pub fn parse_theme_json_for_install(
    fallback_id: &str,
    body: &str,
) -> Result<ThemeCatalogEntry, String> {
    parse_theme_file(fallback_id, body)
}

fn walk_themes(dir: &Path, out: &mut Vec<ThemeCatalogEntry>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let theme_file = path.join("theme.json");
        if theme_file.is_file() {
            let Some(id) = path.file_name().and_then(|v| v.to_str()) else {
                continue;
            };
            if let Ok(raw) = fs::read(&theme_file) {
                let body = if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    String::from_utf8_lossy(&raw[3..]).into_owned()
                } else {
                    String::from_utf8_lossy(&raw).into_owned()
                };
                if let Ok(theme) = parse_theme_file(id, &body) {
                    cache_extracted_theme_assets(&theme.id, &path);
                    out.push(theme);
                    continue;
                }
            }
        }
        // Recurse into nested folders (e.g. themes/<id>/).
        walk_themes(&path, out);
    }
}

fn extract_theme_entries(tarball: &Path) -> Result<Vec<ThemeCatalogEntry>, String> {
    let tmp = std::env::temp_dir().join(format!("cpn-theme-cat-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|error| format!("Could not create temp dir: {error}"))?;
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(tarball)
        .arg("-C")
        .arg(&tmp)
        .status()
        .map_err(|error| format!("Could not extract themes archive: {error}"))?;
    if !status.success() {
        let _ = fs::remove_dir_all(&tmp);
        return Err("Failed to extract themes archive".into());
    }
    let mut entries = Vec::new();
    let Ok(roots) = fs::read_dir(&tmp) else {
        let _ = fs::remove_dir_all(&tmp);
        return Err("Themes archive was empty".into());
    };
    for root in roots.flatten() {
        let root_path = root.path();
        if root_path.is_dir() {
            walk_themes(&root_path, &mut entries);
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    entries.sort_by_key(|a| a.name.to_lowercase());
    Ok(entries)
}

/// Fetch (or return cached) design themes from the CPN-Themes GitHub archive.
pub fn fetch_themes_catalog(force_refresh: bool) -> Result<(Vec<ThemeCatalogEntry>, u64), String> {
    if !force_refresh
        && let Some(cache) = load_cache()
        && cache_is_fresh(&cache)
    {
        return Ok((cache.entries, cache.fetched_at_unix));
    }
    let bytes = curl_bytes(CATALOG_TARBALL)?;
    let tar_path =
        std::env::temp_dir().join(format!("cpn-themes-catalog-{}.tar.gz", std::process::id()));
    fs::write(&tar_path, &bytes).map_err(|error| format!("Could not write tarball: {error}"))?;
    let entries = extract_theme_entries(&tar_path);
    let _ = fs::remove_file(&tar_path);
    let entries = entries?;
    if entries.is_empty() {
        return Err("Themes catalog contained no theme.json packages".into());
    }
    write_cache(&entries)?;
    Ok((entries, now_unix()))
}

pub fn find_theme(id: &str, force_refresh: bool) -> Result<ThemeCatalogEntry, String> {
    let want = id.trim();
    let (entries, _) = fetch_themes_catalog(force_refresh)?;
    let merged = merge_with_paid_catalog(entries);
    merged
        .into_iter()
        .find(|t| t.id.eq_ignore_ascii_case(want))
        .ok_or_else(|| format!("Theme `{want}` was not found in the theme catalog"))
}

/// Merge free GitHub catalog rows with paid api.newstargeted.com themes (best-effort).
pub fn merge_with_paid_catalog(mut free: Vec<ThemeCatalogEntry>) -> Vec<ThemeCatalogEntry> {
    let paid = crate::theme_entitlements::fetch_paid_themes_catalog().unwrap_or_default();
    for meta in paid {
        if free.iter().any(|e| e.id.eq_ignore_ascii_case(&meta.id)) {
            continue;
        }
        free.push(ThemeCatalogEntry {
            id: meta.id,
            name: meta.name,
            description: if meta.description.trim().is_empty() {
                "Paid CPN theme.".into()
            } else {
                meta.description
            },
            author: meta.author,
            version: meta.version,
            pricing: "paid".into(),
            grant_plugin: meta.grant_plugin,
            purchase_url: meta.purchase_url,
            store_url: meta.store_url,
            tokens: meta.tokens,
            background: meta.background,
            animation: None,
        });
    }
    free.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    free
}

pub fn themes_next_refresh_unix(fetched_at: u64) -> u64 {
    fetched_at.saturating_add(CACHE_SECS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_theme_json_validates_tokens() {
        let body = r##"{
          "id": "ocean-blue",
          "name": "Ocean Blue",
          "description": "Blue accents",
          "author": "Control Panel Network",
          "version": "1.0.0",
          "tokens": {
            "accent": "#2563eb",
            "accent_focus": "#1d4ed8",
            "radius_px": 12,
            "density": "comfortable",
            "font_scale": 1.0
          },
          "background": {
            "color_mode": "dark",
            "body": "linear-gradient(160deg, #0b1c33 0%, #123456 100%)",
            "surface": "#0f172a",
            "ink": "#e2e8f0",
            "image": "assets/bg.webp",
            "preview_image": "assets/preview.webp"
          }
        }"##;
        let theme = parse_theme_file("ocean-blue", body).unwrap();
        assert_eq!(theme.id, "ocean-blue");
        assert_eq!(theme.pricing, "free");
        assert!(theme.grant_plugin.is_empty());
        assert_eq!(theme.tokens.accent, "#2563eb");
        assert!(theme.background.is_some());
        assert_eq!(
            theme.background.as_ref().unwrap().color_mode.as_deref(),
            Some("dark")
        );
        assert_eq!(
            theme.background.as_ref().unwrap().image.as_deref(),
            Some("assets/bg.webp")
        );
    }

    #[test]
    fn parse_theme_json_validates_paid_animation_metadata() {
        let body = r##"{
          "id": "winter-christmas",
          "name": "Winter Christmas",
          "tokens": {
            "accent": "#a61f3d",
            "accent_focus": "#86162f",
            "radius_px": 14,
            "density": "comfortable",
            "font_scale": 1.02
          },
          "animation": {
            "css": "animation.css",
            "grant_plugin": "cpn-themes-premium-pack",
            "label": "Animated snowfall",
            "purchase_url": "https://shop.newstargeted.com/shop/product/cpn-themes-premium-pack",
            "delivery": "protected-api"
          }
        }"##;
        let theme = parse_theme_file("winter-christmas", body).unwrap();
        let animation = theme.animation.unwrap();
        assert_eq!(animation.css, "animation.css");
        assert_eq!(animation.grant_plugin, "cpn-themes-premium-pack");
        assert_eq!(animation.delivery, "protected-api");
    }
}
