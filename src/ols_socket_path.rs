//! OpenLiteSpeed PHP socket paths.
//!
//! OLS 1.9.5 moved external application sockets from `/tmp/lshttpd` to
//! `$SERVER_ROOT/extapp-sock`. New CPN vhosts write the new path when that
//! directory or OLS version is present. Heal rewrites only legacy address
//! lines and leaves PHP-FPM sockets unchanged.

use crate::litespeed_stack::{any_litespeed_installed, detect_version_label, restart_litespeed};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CPN_LSPHP_SOCK: &str = "cpn-lsphp.sock";
const TMP_LSPHTTPD: &str = "tmp/lshttpd/";
const EXTAPP_SOCK_DIR: &str = "/usr/local/lsws/extapp-sock";
const HTTPD_CONF: &str = "/usr/local/lsws/conf/httpd_config.conf";
const VHOSTS_DIR: &str = "/usr/local/lsws/conf/vhosts";
const BACKUP_ROOT: &str = "/home/backup/cpn-ols-sock-heal";

fn is_root() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: geteuid has no preconditions.
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn parse_ols_version(label: &str) -> Option<(u32, u32, u32)> {
    let mut digits = String::new();
    let mut started = false;
    for ch in label.chars() {
        if ch.is_ascii_digit() || (started && ch == '.') {
            started = true;
            digits.push(ch);
        } else if started {
            break;
        }
    }
    let mut parts = digits.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn ols_version_supports_extapp_sock() -> bool {
    parse_ols_version(&detect_version_label())
        .map(|ver| ver >= (1, 9, 5))
        .unwrap_or(false)
}

/// True when new OLS PHP sockets should live under `extapp-sock`.
pub fn prefer_extapp_sock() -> bool {
    if cfg!(windows) {
        return false;
    }
    Path::new(EXTAPP_SOCK_DIR).is_dir() || ols_version_supports_extapp_sock()
}

/// Address written into CPN-managed OLS PHP external apps.
pub fn ols_php_socket_address(sock_name: &str) -> String {
    let name = sock_name.trim().trim_start_matches('/');
    if prefer_extapp_sock() {
        format!("uds://usr/local/lsws/extapp-sock/{name}")
    } else {
        format!("uds://tmp/lshttpd/{name}")
    }
}

fn is_sock_basename(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn is_token_boundary(prev: Option<char>) -> bool {
    match prev {
        None => true,
        Some(ch) => !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '/'),
    }
}

fn scheme_len_at(input: &str) -> Option<usize> {
    let lower6 = input.get(..6.min(input.len()))?.to_ascii_lowercase();
    if input.len() >= 6 && lower6.starts_with("uds://") {
        return Some(6);
    }
    let lower5 = input.get(..5.min(input.len()))?.to_ascii_lowercase();
    if input.len() >= 5 && lower5.starts_with("unix:") {
        return Some(5);
    }
    None
}

fn match_legacy_socket_at(input: &str) -> Option<(usize, String)> {
    let scheme_len = scheme_len_at(input)?;
    let rest = input.get(scheme_len..)?;
    let slash_bytes = rest.bytes().take_while(|b| *b == b'/').count();
    let path = rest.get(slash_bytes..)?;
    let prefix = path.get(..TMP_LSPHTTPD.len())?;
    if !prefix.eq_ignore_ascii_case(TMP_LSPHTTPD) {
        return None;
    }
    let name_src = path.get(TMP_LSPHTTPD.len()..)?;
    let name_len = name_src
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || matches!(*c, '.' | '_' | '-')))
        .map(|(i, _)| i)
        .unwrap_or(name_src.len());
    if name_len == 0 {
        return None;
    }
    let name = &name_src[..name_len];
    if !is_sock_basename(name) {
        return None;
    }
    // Nested paths such as /tmp/lshttpd/swap/foo stay unchanged.
    if name_src[name_len..].starts_with('/') {
        return None;
    }
    let consumed = scheme_len + slash_bytes + TMP_LSPHTTPD.len() + name_len;
    Some((consumed, format!("uds://usr/local/lsws/extapp-sock/{name}")))
}

/// Rewrite legacy `/tmp/lshttpd/<name>` socket addresses to `extapp-sock`.
///
/// Leaves `/run/php-fpm/` and nested `/tmp/lshttpd/` paths unchanged.
pub fn rewrite_legacy_tmp_socket_addrs(input: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut changed = 0usize;
    while i < input.len() {
        let prev = if i == 0 {
            None
        } else {
            input[..i].chars().next_back()
        };
        if is_token_boundary(prev)
            && let Some((consumed, replacement)) = match_legacy_socket_at(&input[i..])
        {
            out.push_str(&replacement);
            i += consumed;
            changed += 1;
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        if ch == '\0' {
            break;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, changed)
}

fn collect_conf_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let httpd = PathBuf::from(HTTPD_CONF);
    if httpd.is_file() {
        files.push(httpd);
    }
    let root = Path::new(VHOSTS_DIR);
    if !root.is_dir() {
        return files;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) == Some("conf") {
                files.push(path);
            }
        }
    }
    files
}

fn backup_stamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

fn backup_conf(path: &Path, backup_dir: &Path) -> Result<(), String> {
    let rel = path
        .strip_prefix("/usr/local/lsws/conf")
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let dest = backup_dir.join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("backup mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(path, &dest).map_err(|e| format!("backup {}: {e}", path.display()))?;
    Ok(())
}

/// Rewrite legacy OLS PHP socket addresses in server and vhost configs.
pub fn heal_ols_socket_paths() -> Result<String, String> {
    if cfg!(windows) {
        return Ok("OLS socket path heal skipped on Windows".into());
    }
    if !is_root() {
        return Ok("OLS socket path heal skipped (not root)".into());
    }
    if !any_litespeed_installed() {
        return Ok("OLS socket path heal skipped (LiteSpeed not installed)".into());
    }
    if !prefer_extapp_sock() {
        return Ok("OLS socket path heal skipped (extapp-sock not available)".into());
    }

    let backup_dir = PathBuf::from(BACKUP_ROOT).join(backup_stamp());
    let mut files_changed = 0usize;
    let mut addrs_changed = 0usize;
    for path in collect_conf_files() {
        let prev = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(_) => continue,
        };
        let (next, count) = rewrite_legacy_tmp_socket_addrs(&prev);
        if count == 0 || next == prev {
            continue;
        }
        if files_changed == 0 {
            fs::create_dir_all(&backup_dir)
                .map_err(|e| format!("Could not create {}: {e}", backup_dir.display()))?;
        }
        backup_conf(&path, &backup_dir)?;
        fs::write(&path, next).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
        files_changed += 1;
        addrs_changed += count;
    }

    if files_changed == 0 {
        return Ok(
            "OLS socket paths already use extapp-sock or have no legacy /tmp/lshttpd addresses"
                .into(),
        );
    }
    let restart = restart_litespeed();
    Ok(format!(
        "OLS socket path heal: {addrs_changed} address(es) in {files_changed} file(s); backup {}; {restart}",
        backup_dir.display()
    ))
}

pub fn heal_ols_socket_paths_logged() -> String {
    match heal_ols_socket_paths() {
        Ok(detail) => detail,
        Err(error) => format!("OLS socket path heal failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_uds_and_unix_legacy_addresses() {
        let conf = "\
  address                 uds://tmp/lshttpd/cpn-lsphp.sock\n\
  address                 UDS://tmp/lshttpd/sitephp.sock\n\
  address                 unix:/tmp/lshttpd/newst3922.sock\n\
  address                 uds:///run/php-fpm/cpn-webmail.sock\n\
  address                 uds://tmp/lshttpd/swap/nested.sock\n";
        let (out, count) = rewrite_legacy_tmp_socket_addrs(conf);
        assert_eq!(count, 3);
        assert!(out.contains("uds://usr/local/lsws/extapp-sock/cpn-lsphp.sock"));
        assert!(out.contains("uds://usr/local/lsws/extapp-sock/sitephp.sock"));
        assert!(out.contains("uds://usr/local/lsws/extapp-sock/newst3922.sock"));
        assert!(out.contains("uds:///run/php-fpm/cpn-webmail.sock"));
        assert!(out.contains("uds://tmp/lshttpd/swap/nested.sock"));
    }

    #[test]
    fn leaves_already_migrated_addresses_alone() {
        let conf = "address uds://usr/local/lsws/extapp-sock/cpn-lsphp.sock\n";
        let (out, count) = rewrite_legacy_tmp_socket_addrs(conf);
        assert_eq!(count, 0);
        assert_eq!(out, conf);
    }

    #[test]
    fn parse_ols_version_from_banner() {
        assert_eq!(parse_ols_version("LiteSpeed/1.9.5 Open"), Some((1, 9, 5)));
        assert_eq!(parse_ols_version("1.9.6"), Some((1, 9, 6)));
        assert!(parse_ols_version("LiteSpeed/1.9.5 Open").unwrap() >= (1, 9, 5));
        assert!(parse_ols_version("1.8.3").unwrap() < (1, 9, 5));
    }

    #[test]
    fn generated_address_uses_sock_name() {
        let addr = ols_php_socket_address(CPN_LSPHP_SOCK);
        assert!(addr.ends_with("/cpn-lsphp.sock"));
        assert!(addr.starts_with("uds://"));
        assert!(!addr.contains('\u{2014}'));
    }
}
