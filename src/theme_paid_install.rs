//! Root-only installation for entitlement-gated theme components.

use crate::account::data_dir;
use crate::panel_theme::sanitize_theme_extra_css;
use std::{fs, io::Write, path::Path, process::Command};

fn normalize_id(raw: &str) -> Result<String, String> {
    let id = raw.trim().to_ascii_lowercase();
    if id.is_empty()
        || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character))
    {
        return Err("Theme id is invalid".into());
    }
    Ok(id)
}

fn find_theme_root(extract_root: &Path, theme_id: &str) -> Option<std::path::PathBuf> {
    let mut pending = vec![extract_root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let direct = directory.join(theme_id);
        if direct.join("theme.json").is_file() {
            return Some(direct);
        }
        if directory
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value == theme_id)
            && directory.join("theme.json").is_file()
        {
            return Some(directory);
        }
        if let Ok(entries) = fs::read_dir(&directory) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    pending.push(entry.path());
                }
            }
        }
    }
    None
}

pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not create private animation file: {error}"))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("Could not write private animation file: {error}"))
}

pub(crate) fn secure_paid_theme_tree(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if path.is_dir() {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))
                .map_err(|error| format!("Could not secure paid theme directory: {error}"))?;
            for entry in fs::read_dir(path)
                .map_err(|error| format!("Could not inspect paid theme directory: {error}"))?
            {
                let entry =
                    entry.map_err(|error| format!("Could not inspect paid theme file: {error}"))?;
                let child = entry.path();
                if child.is_dir() {
                    secure_paid_theme_tree(&child)?;
                } else {
                    fs::set_permissions(&child, fs::Permissions::from_mode(0o600))
                        .map_err(|error| format!("Could not secure paid theme file: {error}"))?;
                }
            }
        }
    }
    Ok(())
}

/// Install one animation stylesheet decrypted from an instance-bound API envelope.
pub fn install_paid_animation_layer(
    theme_id: &str,
    css_file: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let id = normalize_id(theme_id)?;
    let file_name = css_file.trim();
    if file_name.is_empty()
        || !file_name.ends_with(".css")
        || !file_name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err("Paid animation stylesheet name is invalid".into());
    }
    let theme_dir = data_dir().join("installed-themes").join(&id);
    if !theme_dir.is_dir() {
        return Err("Install the static theme before unlocking its animation".into());
    }

    let unique = uuid::Uuid::new_v4();
    let tar_path = std::env::temp_dir().join(format!("cpn-theme-animation-{unique}.tar.gz"));
    let extract = std::env::temp_dir().join(format!("cpn-theme-animation-{unique}"));
    fs::create_dir_all(&extract)
        .map_err(|error| format!("Could not create protected animation staging: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&extract, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("Could not secure animation staging: {error}"))?;
    }
    write_private(&tar_path, bytes)?;
    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(&tar_path)
        .arg("-C")
        .arg(&extract)
        .status()
        .map_err(|error| format!("Could not extract protected animation: {error}"))?;
    let _ = fs::remove_file(&tar_path);
    if !status.success() {
        let _ = fs::remove_dir_all(&extract);
        return Err("Protected animation archive could not be extracted".into());
    }

    let source = find_theme_root(&extract, &id)
        .map(|root| root.join(file_name))
        .filter(|path| path.is_file())
        .ok_or_else(|| "Protected animation stylesheet is missing".to_string())?;
    let raw = fs::read_to_string(source)
        .map_err(|error| format!("Could not read protected animation stylesheet: {error}"))?;
    let cleaned = sanitize_theme_extra_css(&raw);
    if cleaned.trim().is_empty() {
        let _ = fs::remove_dir_all(&extract);
        return Err("Protected animation stylesheet failed security validation".into());
    }

    let destination = theme_dir.join(file_name);
    let temporary = theme_dir.join(format!(".{file_name}.tmp-{unique}"));
    write_private(&temporary, cleaned.as_bytes())?;
    fs::rename(&temporary, &destination)
        .map_err(|error| format!("Could not activate protected animation: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&destination, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure protected animation: {error}"))?;
    }
    let _ = fs::remove_dir_all(&extract);
    Ok(())
}
