//! Installed Design themes from Control-Panel-Network/CPN-Themes.
//!
//! Packages land under `/var/lib/cpn/installed-themes/<id>/` (theme.json + manifest).

use crate::account::{data_dir, now_unix};
use crate::panel_theme::{
    DesignTokens, ThemeBackground, sanitize_theme_extra_css, theme_asset_public_url,
    validate_theme_asset_path,
};
use crate::plugins_catalog::curl_bytes;
use crate::themes_catalog::{ThemeCatalogEntry, themes_repo_slug};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const CATALOG_TARBALL: &str =
    "https://codeload.github.com/Control-Panel-Network/CPN-Themes/tar.gz/refs/heads/main";
const SCHEMA_VERSION: u32 = 1;

fn default_free_pricing() -> String {
    "free".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledThemeManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub installed_at_unix: u64,
    pub source: String,
    pub catalog_repo: String,
    #[serde(default = "default_free_pricing")]
    pub pricing: String,
    #[serde(default)]
    pub grant_plugin: String,
    pub tokens: DesignTokens,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<ThemeBackground>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<crate::theme_animation::ThemeAnimation>,
    #[serde(default)]
    pub has_theme_css: bool,
}

fn installed_root() -> PathBuf {
    data_dir().join("installed-themes")
}

fn theme_dir(id: &str) -> PathBuf {
    installed_root().join(id)
}

fn manifest_path(id: &str) -> PathBuf {
    theme_dir(id).join("manifest.json")
}

fn theme_json_path(id: &str) -> PathBuf {
    theme_dir(id).join("theme.json")
}

fn normalize_theme_id(raw: &str) -> Result<String, String> {
    let id = raw.trim().to_ascii_lowercase();
    if id.is_empty()
        || !id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err("Theme id is invalid".into());
    }
    Ok(id)
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Could not create theme dir: {e}"))?;
    }
    let raw = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Could not serialize theme data: {e}"))?;
    fs::write(path, raw).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("Could not create {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("Could not read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("Could not read theme entry: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("Could not copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

fn find_theme_src(extract_root: &Path, theme_id: &str) -> Option<PathBuf> {
    let mut stack = vec![extract_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let candidate = dir.join(theme_id);
        if candidate.is_dir() && candidate.join("theme.json").is_file() {
            return Some(candidate);
        }
        let themes_nested = dir.join("themes").join(theme_id);
        if themes_nested.is_dir() && themes_nested.join("theme.json").is_file() {
            return Some(themes_nested);
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                }
            }
        }
    }
    None
}

pub fn theme_is_installed(id: &str) -> bool {
    let Ok(id) = normalize_theme_id(id) else {
        return false;
    };
    theme_json_path(&id).is_file()
}

fn theme_css_path(id: &str) -> PathBuf {
    theme_dir(id).join("theme.css")
}

fn catalog_assets_root() -> PathBuf {
    data_dir().join("theme-catalog-assets")
}

fn catalog_theme_assets_dir(id: &str) -> PathBuf {
    catalog_assets_root().join(id)
}

/// Resolve a safe theme asset file from installed package, else catalog cache.
pub fn resolve_theme_asset_file(theme_id: &str, file_name: &str) -> Result<PathBuf, String> {
    let id = normalize_theme_id(theme_id)?;
    let Ok(Some(rel)) =
        validate_theme_asset_path(Some(format!("assets/{file_name}")), "theme asset")
    else {
        return Err("Theme asset path is invalid".into());
    };
    let file = rel.trim_start_matches("assets/");
    let installed = theme_dir(&id).join("assets").join(file);
    if installed.is_file() {
        return Ok(installed);
    }
    let cached = catalog_theme_assets_dir(&id).join(file);
    if cached.is_file() {
        return Ok(cached);
    }
    Err(format!("Theme asset `{file}` was not found for `{id}`"))
}

pub fn theme_asset_content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

pub fn load_installed_theme_extra_css(id: &str) -> Option<String> {
    let Ok(id) = normalize_theme_id(id) else {
        return None;
    };
    let raw = fs::read_to_string(theme_css_path(&id)).ok()?;
    let cleaned = sanitize_theme_extra_css(&raw);
    if cleaned.trim().is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

pub fn load_installed_theme(id: &str) -> Result<InstalledThemeManifest, String> {
    let id = normalize_theme_id(id)?;
    if let Ok(raw) = fs::read_to_string(manifest_path(&id))
        && let Ok(mut manifest) = serde_json::from_str::<InstalledThemeManifest>(&raw)
    {
        if let Ok(theme_raw) = fs::read_to_string(theme_json_path(&id))
            && let Ok(entry) = crate::themes_catalog::parse_theme_json_for_install(&id, &theme_raw)
        {
            if manifest.background.is_none() {
                manifest.background = entry.background.clone();
            }
            if manifest.animation.is_none() {
                manifest.animation = entry.animation.clone();
            }
            if manifest.pricing.trim().is_empty() || manifest.pricing == "free" {
                manifest.pricing = entry.pricing;
            }
            if manifest.grant_plugin.trim().is_empty() {
                manifest.grant_plugin = entry.grant_plugin;
            }
        }
        manifest.has_theme_css = theme_css_path(&id).is_file();
        return Ok(manifest);
    }
    let raw = fs::read_to_string(theme_json_path(&id))
        .map_err(|_| format!("Theme `{id}` is not installed"))?;
    let entry = crate::themes_catalog::parse_theme_json_for_install(&id, &raw)?;
    Ok(InstalledThemeManifest {
        schema_version: SCHEMA_VERSION,
        id: entry.id.clone(),
        name: entry.name.clone(),
        version: entry.version.clone(),
        description: entry.description.clone(),
        author: entry.author.clone(),
        installed_at_unix: now_unix(),
        source: "catalog".into(),
        catalog_repo: themes_repo_slug().into(),
        pricing: entry.pricing,
        grant_plugin: entry.grant_plugin,
        tokens: entry.tokens,
        background: entry.background,
        animation: entry.animation,
        has_theme_css: theme_css_path(&id).is_file(),
    })
}

pub fn list_installed_themes() -> Vec<InstalledThemeManifest> {
    let root = installed_root();
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(id) = path.file_name().and_then(|v| v.to_str()) else {
            continue;
        };
        if let Ok(manifest) = load_installed_theme(id) {
            out.push(manifest);
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Install (or reinstall/update) a theme package from CPN-Themes or the paid API.
pub fn install_theme(theme_id: &str) -> Result<InstalledThemeManifest, String> {
    let id = normalize_theme_id(theme_id)?;
    // Paid themes: entitle then download package from api.newstargeted.com.
    if let Ok(paid) = crate::theme_entitlements::fetch_paid_themes_catalog()
        && let Some(meta) = paid.iter().find(|p| p.id.eq_ignore_ascii_case(&id))
    {
        let bytes =
            crate::theme_entitlements::download_paid_theme_package(&id, &meta.grant_plugin)?;
        return install_theme_from_archive_bytes(&id, &bytes, "paid-api", "api.newstargeted.com");
    }
    let bytes = curl_bytes(CATALOG_TARBALL)?;
    install_theme_from_archive_bytes(&id, &bytes, "catalog", themes_repo_slug())
}

fn install_theme_from_archive_bytes(
    id: &str,
    bytes: &[u8],
    source: &str,
    catalog_repo: &str,
) -> Result<InstalledThemeManifest, String> {
    let tar_path =
        std::env::temp_dir().join(format!("cpn-theme-install-{}.tar.gz", std::process::id()));
    let extract = std::env::temp_dir().join(format!("cpn-theme-install-{}", std::process::id()));
    let _ = fs::remove_dir_all(&extract);
    fs::create_dir_all(&extract).map_err(|e| format!("Could not create temp dir: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&extract, fs::Permissions::from_mode(0o700));
    }
    let _ = fs::remove_file(&tar_path);
    crate::theme_paid_install::write_private(&tar_path, bytes)?;
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(&tar_path)
        .arg("-C")
        .arg(&extract)
        .status()
        .map_err(|e| format!("Could not extract theme archive: {e}"))?;
    let _ = fs::remove_file(&tar_path);
    if !status.success() {
        let _ = fs::remove_dir_all(&extract);
        return Err("Failed to extract theme archive".into());
    }
    let Some(src) = find_theme_src(&extract, id) else {
        let _ = fs::remove_dir_all(&extract);
        return Err(format!("Theme `{id}` was not found in the theme archive"));
    };
    let raw = fs::read_to_string(src.join("theme.json"))
        .map_err(|e| format!("Could not read theme.json: {e}"))?;
    let entry = crate::themes_catalog::parse_theme_json_for_install(id, &raw)?;
    let dest = theme_dir(id);
    if dest.exists() {
        let _ = fs::remove_dir_all(&dest);
    }
    copy_dir_recursive(&src, &dest)?;
    if source == "paid-api" {
        crate::theme_paid_install::secure_paid_theme_tree(&dest)?;
    }
    let _ = fs::remove_dir_all(&extract);
    let has_theme_css = dest.join("theme.css").is_file();
    let manifest = InstalledThemeManifest {
        schema_version: SCHEMA_VERSION,
        id: entry.id.clone(),
        name: entry.name.clone(),
        version: entry.version.clone(),
        description: entry.description.clone(),
        author: entry.author.clone(),
        installed_at_unix: now_unix(),
        source: source.into(),
        catalog_repo: catalog_repo.into(),
        pricing: entry.pricing.clone(),
        grant_plugin: entry.grant_plugin.clone(),
        tokens: entry.tokens.clone(),
        background: entry.background.clone(),
        animation: entry.animation.clone(),
        has_theme_css,
    };
    write_json(&manifest_path(id), &manifest)?;
    let mut theme_json = serde_json::json!({
        "schema_version": 1,
        "id": entry.id,
        "name": entry.name,
        "description": entry.description,
        "author": entry.author,
        "version": entry.version,
        "pricing": entry.pricing,
        "grant_plugin": entry.grant_plugin,
        "tokens": entry.tokens,
    });
    if let Some(bg) = entry.background.as_ref()
        && let Some(obj) = theme_json.as_object_mut()
    {
        obj.insert(
            "background".into(),
            serde_json::to_value(bg).unwrap_or(serde_json::Value::Null),
        );
    }
    if let Some(animation) = entry.animation.as_ref()
        && let Some(obj) = theme_json.as_object_mut()
    {
        obj.insert(
            "animation".into(),
            serde_json::to_value(animation).unwrap_or(serde_json::Value::Null),
        );
    }
    write_json(&theme_json_path(id), &theme_json)?;
    Ok(manifest)
}

pub fn uninstall_theme(theme_id: &str) -> Result<(), String> {
    let id = normalize_theme_id(theme_id)?;
    let dest = theme_dir(&id);
    if !dest.exists() {
        return Err(format!("Theme `{id}` is not installed"));
    }
    fs::remove_dir_all(&dest).map_err(|e| format!("Could not remove theme `{id}`: {e}"))?;
    Ok(())
}

/// Catalog row enriched with install/active/entitlement state for Theme Store UI.
#[derive(Debug, Clone, Serialize)]
pub struct ThemeStoreRow {
    #[serde(flatten)]
    pub entry: ThemeCatalogEntry,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub update_available: bool,
    pub active: bool,
    pub status: String,
    pub locked: bool,
    pub entitled: bool,
    pub animation_entitled: bool,
    /// Authenticated same-origin preview image URL when a package image exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_url: Option<String>,
}

pub fn enrich_catalog_for_store(
    entries: &[ThemeCatalogEntry],
    active_theme_id: Option<&str>,
) -> Vec<ThemeStoreRow> {
    let installed = list_installed_themes();
    entries
        .iter()
        .map(|entry| {
            let local = installed
                .iter()
                .find(|m| m.id.eq_ignore_ascii_case(&entry.id));
            let installed_flag = local.is_some();
            let installed_version = local.map(|m| m.version.clone());
            let update_available = local
                .map(|m| m.version.trim() != entry.version.trim() && !entry.version.is_empty())
                .unwrap_or(false);
            let active = active_theme_id
                .map(|a| a.eq_ignore_ascii_case(&entry.id))
                .unwrap_or(false);
            let is_paid = crate::theme_entitlements::theme_is_paid(&entry.pricing);
            let entitled = if is_paid {
                crate::theme_entitlements::local_theme_entitled(&entry.id)
            } else {
                true
            };
            let locked = is_paid && !entitled;
            let animation_entitled = entry
                .animation
                .as_ref()
                .map(|animation| {
                    crate::theme_animation::animation_locally_entitled(&animation.grant_plugin)
                })
                .unwrap_or(false);
            let status = if active {
                "Active".to_string()
            } else if locked {
                "Locked".to_string()
            } else if update_available {
                "Update available".to_string()
            } else if installed_flag {
                "Installed".to_string()
            } else if entitled && is_paid {
                "Entitled".to_string()
            } else {
                "Available".to_string()
            };
            let preview_path = entry
                .background
                .as_ref()
                .and_then(|bg| bg.preview_image.clone().or_else(|| bg.image.clone()));
            let preview_url = preview_path.and_then(|path| {
                let file = path.trim_start_matches("assets/");
                if resolve_theme_asset_file(&entry.id, file).is_ok() {
                    theme_asset_public_url(&entry.id, &path)
                } else {
                    None
                }
            });
            ThemeStoreRow {
                entry: entry.clone(),
                installed: installed_flag,
                installed_version,
                update_available,
                active,
                status,
                locked,
                entitled,
                animation_entitled,
                preview_url,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;

    #[test]
    fn normalize_rejects_path_traversal() {
        assert!(normalize_theme_id("../etc").is_err());
        assert!(normalize_theme_id("ocean-blue").is_ok());
    }

    #[test]
    fn uninstall_missing_theme_errors() {
        with_test_data_dir(|| {
            let err = uninstall_theme("missing-theme").unwrap_err();
            assert!(err.contains("not installed"));
        });
    }
}
