//! Site access/error log directories: always outside the public document root.
//!
//! Standard layout keeps logs at `{site_home}/logs/` beside `public_html`.
//! Legacy homes that equal the docroot (logs would be web-reachable) use an
//! apex sibling (`/home/<apex>/logs/<leaf>/`) or `/var/log/cpn-sites/<domain>/`.

use crate::sites::{SiteRecord, hosting_home_root, site_home_from_record};
use std::path::{Path, PathBuf};

const CPN_SITES_LOG_ROOT: &str = "/var/log/cpn-sites";

fn normalize_path_str(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_string()
}

fn path_is_under_or_eq(child: &Path, parent: &Path) -> bool {
    let child_s = normalize_path_str(child);
    let parent_s = normalize_path_str(parent);
    if parent_s.is_empty() {
        return false;
    }
    child_s == parent_s || child_s.starts_with(&(parent_s + "/"))
}

fn is_hosting_root(path: &Path) -> bool {
    let n = normalize_path_str(path);
    if n == "/home" {
        return true;
    }
    n == normalize_path_str(&hosting_home_root())
}

/// Join path parts with `/` when `base` is a Unix-style absolute path (keeps unit
/// tests stable on Windows for `/home/...` fixtures).
fn join_parts(base: &Path, parts: &[&str]) -> PathBuf {
    let base_s = normalize_path_str(base);
    if base_s.starts_with('/') {
        let mut s = base_s;
        for part in parts {
            s.push('/');
            s.push_str(part.trim_matches('/'));
        }
        return PathBuf::from(s);
    }
    let mut out = base.to_path_buf();
    for part in parts {
        out.push(part);
    }
    out
}

fn safe_log_leaf(domain: &str) -> String {
    domain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Logical site home from a registered docroot (does not require the path to exist).
fn logical_site_home(site: &SiteRecord) -> PathBuf {
    let path = Path::new(&site.docroot);
    let leaf = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if leaf == "public_html"
        && let Some(parent) = path.parent()
    {
        return parent.to_path_buf();
    }
    if matches!(leaf, "demo-public" | "public" | "html" | "www" | "htdocs")
        && let Some(parent) = path.parent()
    {
        return parent.to_path_buf();
    }
    // Legacy: registered docroot is the site home (even when missing on this OS).
    if normalize_path_str(path).starts_with('/') || path.is_absolute() {
        return path.to_path_buf();
    }
    site_home_from_record(site)
}

/// Preferred log directory for `(domain, docroot, home)`, always outside `docroot`.
pub fn site_logs_dir_for(domain: &str, docroot: &Path, home: &Path) -> PathBuf {
    let candidate = join_parts(home, &["logs"]);
    if !path_is_under_or_eq(&candidate, docroot) {
        return candidate;
    }
    // Nested subdomain home under an apex: `/home/<apex>/logs/<leaf>/`.
    if let Some(parent) = home.parent() {
        if !is_hosting_root(parent) {
            let leaf = home
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(domain);
            let nested = join_parts(parent, &["logs", leaf]);
            if !path_is_under_or_eq(&nested, docroot) {
                return nested;
            }
        }
    }
    // Apex (or last resort): host-wide tree outside any site docroot.
    PathBuf::from(CPN_SITES_LOG_ROOT).join(safe_log_leaf(domain))
}

/// Preferred log directory for a registered site (never under its docroot).
pub fn site_logs_dir(site: &SiteRecord) -> PathBuf {
    let home = logical_site_home(site);
    site_logs_dir_for(&site.domain, Path::new(&site.docroot), &home)
}

/// Preferred access log path.
pub fn site_access_log_path(site: &SiteRecord) -> PathBuf {
    join_parts(&site_logs_dir(site), &["access.log"])
}

/// Preferred error log path.
pub fn site_error_log_path(site: &SiteRecord) -> PathBuf {
    join_parts(&site_logs_dir(site), &["error.log"])
}

fn is_site_log_filename(name: &str) -> bool {
    matches!(
        name,
        "access.log" | "access_log" | "error.log" | "error_log"
    )
}

/// True when `path` is a direct access/error file in this site's preferred logs jail.
/// Nested child trees under the same apex logs root are not allowed for the parent.
pub fn path_in_site_logs_dir(site: &SiteRecord, path: &Path) -> bool {
    let logs = site_logs_dir(site);
    let s = normalize_path_str(path);
    if s.contains("..") {
        return false;
    }
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !is_site_log_filename(name) {
        return false;
    }
    if let Ok(canon_logs) = logs.canonicalize() {
        if let Ok(canon_path) = path.canonicalize() {
            return canon_path.parent() == Some(canon_logs.as_path());
        }
    }
    path.parent().map(normalize_path_str).as_deref() == Some(normalize_path_str(&logs).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sites::SiteRecord;

    fn sample_site(domain: &str, docroot: &str) -> SiteRecord {
        SiteRecord {
            schema_version: 1,
            domain: domain.into(),
            owner: "Admin".into(),
            docroot: docroot.into(),
            enabled: true,
            engine: None,
            notes: String::new(),
            created_at_unix: 0,
            updated_at_unix: 0,
            vhost_wired: false,
            ssl: Default::default(),
            internal_ip: None,
            owner_suspend_message: String::new(),
            suspended_by: None,
            php_version: None,
            aliases: Vec::new(),
            staging_of: None,
            unix_user: None,
        }
    }

    #[test]
    fn public_html_keeps_logs_beside_docroot() {
        let site = sample_site("example.com", "/home/example.com/public_html");
        assert_eq!(
            normalize_path_str(&site_logs_dir(&site)),
            "/home/example.com/logs"
        );
    }

    #[test]
    fn legacy_nested_docroot_moves_logs_under_apex() {
        let site = sample_site(
            "app.example.com",
            "/home/example.com/app.example.com",
        );
        assert_eq!(
            normalize_path_str(&site_logs_dir(&site)),
            "/home/example.com/logs/app.example.com"
        );
        assert!(!path_is_under_or_eq(
            &site_logs_dir(&site),
            Path::new(&site.docroot)
        ));
    }

    #[test]
    fn legacy_apex_docroot_uses_var_log_cpn_sites() {
        let site = sample_site("example.com", "/home/example.com");
        assert_eq!(
            normalize_path_str(&site_logs_dir(&site)),
            "/var/log/cpn-sites/example.com"
        );
    }

    #[test]
    fn logs_dir_for_matches_record_helper() {
        let doc = Path::new("/home/apex.example/child.apex.example");
        let home = Path::new("/home/apex.example/child.apex.example");
        assert_eq!(
            normalize_path_str(&site_logs_dir_for("child.apex.example", doc, home)),
            "/home/apex.example/logs/child.apex.example"
        );
    }
}
