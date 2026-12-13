//! Let's Encrypt live lineages, renewal conf health, and cert path resolution.
//!
//! Handles certbot suffix lineages (`example.com-0001`), corrupt zero-byte renewal
//! configs, and plain PEM live dirs so issue/renew can recover instead of aborting.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const LE_LIVE: &str = "/etc/letsencrypt/live";
const LE_RENEWAL: &str = "/etc/letsencrypt/renewal";

#[derive(Debug, Clone)]
pub struct LeLineage {
    pub name: String,
    pub fullchain: PathBuf,
    pub privkey: PathBuf,
    pub renewal_conf: PathBuf,
    pub renewal_healthy: bool,
    pub live_layout_ok: bool,
}

fn readable_file(path: &Path) -> bool {
    path.is_file() && fs::File::open(path).is_ok()
}

fn renewal_conf_healthy(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < 8 {
        return false;
    }
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 64];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    let head = String::from_utf8_lossy(&buf[..n]);
    head.contains("archive_dir") || head.contains("authenticator") || head.contains("server")
}

fn live_layout_ok(dir: &Path) -> bool {
    let full = dir.join("fullchain.pem");
    let key = dir.join("privkey.pem");
    if !(readable_file(&full) && readable_file(&key)) {
        return false;
    }
    // Standard certbot layout uses symlinks; plain files are still usable on disk.
    true
}

fn lineage_from_dir(name: &str) -> Option<LeLineage> {
    let dir = PathBuf::from(LE_LIVE).join(name);
    if !dir.is_dir() {
        return None;
    }
    let fullchain = dir.join("fullchain.pem");
    let privkey = dir.join("privkey.pem");
    if !(readable_file(&fullchain) && readable_file(&privkey)) {
        return None;
    }
    let renewal_conf = PathBuf::from(LE_RENEWAL).join(format!("{name}.conf"));
    Some(LeLineage {
        name: name.to_string(),
        fullchain,
        privkey,
        renewal_conf: renewal_conf.clone(),
        renewal_healthy: renewal_conf_healthy(&renewal_conf),
        live_layout_ok: live_layout_ok(&dir),
    })
}

/// Enumerate certbot live lineages that may cover `primary` (exact or `primary-N`).
pub fn list_le_lineage_candidates(primary: &str) -> Vec<LeLineage> {
    let primary = primary.trim().to_ascii_lowercase();
    let live_root = Path::new(LE_LIVE);
    let mut names: Vec<String> = Vec::new();
    if live_root.is_dir()
        && let Ok(entries) = fs::read_dir(live_root)
    {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower == primary || lower.starts_with(&format!("{primary}-")) {
                names.push(name);
            }
        }
    }
    if !names.iter().any(|n| n.eq_ignore_ascii_case(&primary)) {
        names.push(primary.clone());
    }
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter_map(|n| lineage_from_dir(&n))
        .collect()
}

fn lineage_score(l: &LeLineage) -> u64 {
    let mut score = 0u64;
    if l.renewal_healthy {
        score += 1_000;
    }
    if l.live_layout_ok {
        score += 100;
    }
    if let Ok(meta) = fs::metadata(&l.fullchain)
        && let Ok(modified) = meta.modified()
        && let Ok(dur) = modified.duration_since(SystemTime::UNIX_EPOCH)
    {
        score += dur.as_secs() / 86400;
    }
    score
}

/// Best matching live cert paths for OLS vhssl and inspection.
pub fn resolve_letsencrypt_material(primary: &str) -> Option<(PathBuf, PathBuf, String)> {
    let mut candidates = list_le_lineage_candidates(primary);
    candidates.sort_by_key(|a| std::cmp::Reverse(lineage_score(a)));
    candidates
        .into_iter()
        .next()
        .map(|l| (l.fullchain.clone(), l.privkey.clone(), l.name.clone()))
}

pub fn push_letsencrypt_cert_candidates(out: &mut Vec<PathBuf>, domain: &str) {
    if let Some((full, key, _)) = resolve_letsencrypt_material(domain) {
        out.push(full);
        out.push(key);
    }
    out.push(PathBuf::from(format!("{LE_LIVE}/{domain}/fullchain.pem")));
    out.push(PathBuf::from(format!("{LE_LIVE}/{domain}/cert.pem")));
}

fn backup_broken_file(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Ok(());
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let backup = path.with_extension(format!("cpn-bak-{stamp}"));
    fs::rename(path, &backup).map_err(|e| format!("Could not backup {}: {e}", path.display()))?;
    Ok(())
}

fn renewal_conf_uses_legacy_example_webroot(body: &str) -> bool {
    body.contains("/usr/local/lsws/Example/html") || body.contains("/Example/html")
}

fn rewrite_legacy_renewal_webroot_body(body: &str, docroot: &str) -> Option<String> {
    if !renewal_conf_uses_legacy_example_webroot(body) {
        return None;
    }
    let doc = docroot.trim_end_matches('/');
    let mut out = String::new();
    let mut in_map = false;
    let mut changed = false;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed == "[[webroot_map]]" {
            in_map = true;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_map {
            if trimmed.is_empty() || trimmed.starts_with('[') {
                in_map = false;
            } else if let Some((name, _)) = trimmed.split_once('=') {
                if !name.trim().is_empty() {
                    out.push_str(name.trim());
                    out.push_str(" = ");
                    out.push_str(doc);
                    out.push('\n');
                    changed = true;
                    continue;
                }
            }
        }
        if trimmed.starts_with("webroot_path") {
            out.push_str(&format!("webroot_path = {doc},"));
            out.push('\n');
            changed = true;
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if !changed {
        return None;
    }
    Some(out)
}

/// Point certbot renewal webroot_path / [[webroot_map]] at the site docroot when still on Example/html.
pub fn heal_legacy_renewal_webroots(primary: &str, docroot: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for lineage in list_le_lineage_candidates(primary) {
        let path = &lineage.renewal_conf;
        if !path.is_file() {
            continue;
        }
        let Ok(prev) = fs::read_to_string(path) else {
            continue;
        };
        let Some(out) = rewrite_legacy_renewal_webroot_body(&prev, docroot) else {
            continue;
        };
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let backup = path.with_extension(format!("cpn-webroot-heal-{stamp}"));
        let _ = fs::copy(path, &backup);
        if let Err(err) = fs::write(path, &out) {
            notes.push(format!(
                "renewal webroot heal failed for `{}`: {err}",
                lineage.name
            ));
            continue;
        }
        notes.push(format!(
            "renewal webroot healed for lineage `{}`",
            lineage.name
        ));
    }
    notes
}

/// Quarantine zero-byte / corrupt renewal confs so certbot can re-create them.
pub fn heal_broken_renewal_configs(primary: &str) -> Vec<String> {
    let mut notes = Vec::new();
    for lineage in list_le_lineage_candidates(primary) {
        if lineage.renewal_healthy {
            continue;
        }
        if lineage.renewal_conf.is_file() {
            if let Err(err) = backup_broken_file(&lineage.renewal_conf) {
                notes.push(format!(
                    "renewal {}: backup skipped ({err})",
                    lineage.renewal_conf.display()
                ));
            } else {
                notes.push(format!(
                    "renewed backup of broken renewal conf for lineage `{}`",
                    lineage.name
                ));
            }
        }
    }
    notes
}

/// Extra certbot flags when live material exists but certbot would refuse re-issue.
pub fn certbot_recover_flags(primary: &str) -> Vec<String> {
    let candidates = list_le_lineage_candidates(primary);
    if candidates.is_empty() {
        return Vec::new();
    }
    let best = candidates
        .iter()
        .max_by_key(|l| lineage_score(l))
        .expect("non-empty");
    let broken = !best.renewal_healthy || !best.live_layout_ok;
    let exists = best.fullchain.is_file();
    if !exists {
        return Vec::new();
    }
    let mut flags = Vec::new();
    flags.push("--cert-name".into());
    flags.push(best.name.clone());
    if broken {
        flags.push("--force-renewal".into());
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn rewrite_legacy_renewal_webroot_body_rewrites_example_html() {
        let body = "authenticator = webroot\nwebroot_path = /usr/local/lsws/Example/html,\n[[webroot_map]]\nlab.example.com = /usr/local/lsws/Example/html\n";
        let out = rewrite_legacy_renewal_webroot_body(body, "/home/lab/public_html")
            .expect("rewritten");
        assert!(out.contains("webroot_path = /home/lab/public_html,"));
        assert!(out.contains("lab.example.com = /home/lab/public_html"));
        assert!(!out.contains("Example/html"));
    }

    #[test]
    fn renewal_health_detects_tiny_files() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("cpn-le-renew-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let empty = dir.join("empty.conf");
        fs::write(&empty, b"").unwrap();
        assert!(!renewal_conf_healthy(&empty));
        let good = dir.join("good.conf");
        fs::write(
            &good,
            b"archive_dir = /etc/letsencrypt/archive/x\nauthenticator = webroot\n",
        )
        .unwrap();
        assert!(renewal_conf_healthy(&good));
        let _ = fs::remove_dir_all(&dir);
    }
}
