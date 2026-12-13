//! OLS/nginx ACME HTTP-01 context heal and vhssl cert path alignment for sites.

use crate::litespeed_stack::{any_litespeed_installed, restart_litespeed};
use crate::panel_https_front_config::certbot_webroot_for_site;
use crate::panel_ops_ssl_le_lineage::resolve_letsencrypt_material;
use crate::panel_site_vhost_wire::safe_vhost_name;
use crate::sites::{SiteRecord, list_sites};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const HTTPD_CONF: &str = "/usr/local/lsws/conf/httpd_config.conf";

fn legacy_acme_location(location: &str, docroot: &str) -> bool {
    let loc = location.replace('\\', "/");
    let doc = docroot.trim_end_matches('/').replace('\\', "/");
    if loc.contains("/usr/local/lsws/Example/html") {
        return true;
    }
    if loc.contains("/Example/html") && loc.contains("acme-challenge") {
        return true;
    }
    if loc.contains("acme-challenge")
        && !loc.contains(&doc)
        && !loc.contains("/var/lib/cpn/acme-webroot")
    {
        return true;
    }
    false
}

/// OLS `context /.well-known/acme-challenge/` block pointing at the site docroot.
pub fn ols_site_acme_challenge_context(docroot: &str) -> String {
    let root = docroot.trim_end_matches('/');
    format!(
        "context /.well-known/acme-challenge/ {{\n\
           location                {root}/.well-known/acme-challenge/\n\
           allowBrowse             1\n\
           addDefaultCharset       off\n\
           accessControl  {{\n\
             allow                 *\n\
           }}\n\
         }}\n"
    )
}

pub fn ensure_docroot_acme_webroot(docroot: &str) -> Result<(), String> {
    let challenge = PathBuf::from(docroot)
        .join(".well-known")
        .join("acme-challenge");
    fs::create_dir_all(&challenge)
        .map_err(|e| format!("Could not create {}: {e}", challenge.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Some(parent) = challenge.parent() {
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::set_permissions(&challenge, fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

fn context_marker_matches(conf: &str, start: usize, uri: &str) -> bool {
    let marker = format!("context {uri}");
    if !conf[start..].starts_with(&marker) {
        return false;
    }
    let after = start + marker.len();
    if after >= conf.len() {
        return true;
    }
    matches!(conf.as_bytes()[after], b' ' | b'{' | b'\n' | b'\r' | b'\t')
}

fn find_context_block(conf: &str, uri: &str) -> Option<std::ops::Range<usize>> {
    let marker = format!("context {uri}");
    let mut search_from = 0usize;
    while let Some(rel) = conf[search_from..].find(&marker) {
        let start = search_from + rel;
        let line_start = conf[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        if conf[line_start..start].chars().any(|c| !c.is_whitespace()) {
            search_from = start + marker.len();
            continue;
        }
        if !context_marker_matches(conf, start, uri) {
            search_from = start + marker.len();
            continue;
        }
        let bytes = conf.as_bytes();
        let mut i = start;
        let mut depth = 0i32;
        let mut seen_open = false;
        while i < conf.len() {
            match bytes[i] {
                b'{' => {
                    depth += 1;
                    seen_open = true;
                }
                b'}' => {
                    depth -= 1;
                    if seen_open && depth == 0 {
                        let mut end = i + 1;
                        if conf[end..].starts_with('\n') {
                            end += 1;
                        }
                        return Some(start..end);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        return None;
    }
    None
}

fn context_location(conf: &str, uri: &str) -> Option<String> {
    let range = find_context_block(conf, uri)?;
    for line in conf[range].lines() {
        let t = line.trim();
        if t.starts_with("location") {
            let mut parts = t.split_whitespace();
            let _ = parts.next();
            return parts.next().map(|s| s.to_string());
        }
    }
    None
}

/// Normalize legacy Example/html ACME contexts to the site docroot (idempotent).
pub fn heal_acme_challenge_contexts(conf: &str, docroot: &str) -> (String, bool) {
    let wanted = ols_site_acme_challenge_context(docroot);
    let uri = "/.well-known/acme-challenge/";
    let legacy_uri = "/.well-known/acme-challenge";
    let mut out = conf.to_string();
    let mut changed = false;
    while let Some(range) = find_context_block(&out, legacy_uri) {
        out.replace_range(range, "");
        changed = true;
    }
    if let Some(range) = find_context_block(&out, uri) {
        let existing = &out[range.clone()];
        let loc = context_location(existing, uri).unwrap_or_default();
        if legacy_acme_location(&loc, docroot) || loc.is_empty() {
            out.replace_range(range, &wanted);
            changed = true;
        }
    } else if let Some(pos) = out.find("context / {").or_else(|| out.find("context /{")) {
        out.insert_str(pos, &wanted);
        changed = true;
    } else {
        out.push_str(&wanted);
        changed = true;
    }
    (out, changed)
}

fn patch_vhssl_paths(conf: &str, fullchain: &str, privkey: &str) -> (String, bool) {
    if !conf.contains("vhssl") {
        return (conf.to_string(), false);
    }
    let mut changed = false;
    let mut out = String::new();
    let mut in_vhssl = false;
    for line in conf.lines() {
        let trimmed = line.trim_start();
        let indent_len = line.len() - trimmed.len();
        let indent = &line[..indent_len];
        if trimmed.starts_with("vhssl") && trimmed.contains('{') {
            in_vhssl = true;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_vhssl {
            if trimmed.starts_with("certFile") {
                out.push_str(indent);
                out.push_str("certFile                ");
                out.push_str(fullchain);
                out.push('\n');
                changed = true;
                continue;
            }
            if trimmed.starts_with("keyFile") {
                out.push_str(indent);
                out.push_str("keyFile                 ");
                out.push_str(privkey);
                out.push('\n');
                changed = true;
                continue;
            }
            if trimmed == "}" || trimmed.starts_with('}') {
                in_vhssl = false;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if conf.ends_with('\n') || conf.is_empty() {
        (out, changed)
    } else {
        while out.ends_with('\n') {
            out.pop();
        }
        (out, changed)
    }
}

fn align_vhssl_for_domain(conf: &str, domain: &str) -> (String, bool) {
    let Some((full, key, _)) = resolve_letsencrypt_material(domain) else {
        return (conf.to_string(), false);
    };
    let full_s = full.display().to_string();
    let key_s = key.display().to_string();
    patch_vhssl_paths(conf, &full_s, &key_s)
}

fn site_vhost_conf_paths(site: &SiteRecord) -> Vec<PathBuf> {
    let vh_name = safe_vhost_name(&site.domain);
    let base = PathBuf::from(format!("/usr/local/lsws/conf/vhosts/{vh_name}"));
    vec![base.join("vhost.conf"), base.join("vhconf.conf")]
}

/// Heal ACME + vhssl for one site; reload LiteSpeed when a conf file changed.
pub fn heal_site_acme_vhost(site: &SiteRecord) -> Result<String, String> {
    if site.docroot.trim().is_empty() {
        return Ok("skipped (no docroot)".into());
    }
    let _ = ensure_docroot_acme_webroot(&site.docroot);
    if !any_litespeed_installed() {
        return Ok("skipped (LiteSpeed not installed)".into());
    }
    let mut notes = Vec::new();
    let mut changed_any = false;
    for path in site_vhost_conf_paths(site) {
        if !path.is_file() {
            continue;
        }
        let prev = fs::read_to_string(&path)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let (acme, acme_changed) = heal_acme_challenge_contexts(&prev, &site.docroot);
        let (body, ssl_changed) = align_vhssl_for_domain(&acme, &site.domain);
        if body == prev {
            continue;
        }
        let backup = path.with_extension("cpn-acme-heal.bak");
        if !backup.is_file() {
            let _ = fs::copy(&path, &backup);
        }
        fs::write(&path, &body).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
        changed_any = changed_any || acme_changed || ssl_changed;
        notes.push(format!(
            "healed {}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("vhconf")
        ));
    }
    if changed_any {
        if Path::new("/usr/local/lsws/bin/lswsctrl").is_file() {
            let _ = Command::new("/usr/local/lsws/bin/lswsctrl")
                .arg("graceful")
                .status();
        } else {
            let _ = restart_litespeed();
        }
    }
    let renewal_webroot = certbot_webroot_for_site(&site.domain, &site.docroot);
    for renewal_note in crate::panel_ops_ssl_le_lineage::heal_legacy_renewal_webroots(
        &site.domain,
        &renewal_webroot,
    ) {
        notes.push(renewal_note);
    }
    if notes.is_empty() {
        Ok("ACME vhost already correct".into())
    } else {
        Ok(notes.join("; "))
    }
}

/// Tip/upgrade and light heal: every registered site.
pub fn heal_all_site_acme_vhosts() -> Result<String, String> {
    let sites = list_sites()?;
    let mut healed = 0usize;
    let mut ok = 0usize;
    let mut err = 0usize;
    for site in sites {
        if !site.enabled {
            continue;
        }
        match heal_site_acme_vhost(&site) {
            Ok(msg) => {
                ok += 1;
                if msg.contains("healed") {
                    healed += 1;
                }
            }
            Err(_) => err += 1,
        }
    }
    Ok(format!(
        "site ACME/vhssl heal: {healed} updated, {ok} ok, {err} errors"
    ))
}

fn nginx_acme_location_block(docroot: &str) -> String {
    format!(
        "  location ^~ /.well-known/acme-challenge/ {{\n\
           alias {docroot}/.well-known/acme-challenge/;\n\
           allow all;\n\
         }}\n"
    )
}

/// Ensure nginx site snippets expose HTTP-01 under the docroot when nginx is used.
pub fn heal_nginx_site_acme_conf(site: &SiteRecord) -> Result<bool, String> {
    let conf_path = PathBuf::from(format!("/etc/nginx/conf.d/cpn-{}.conf", site.domain));
    if !conf_path.is_file() {
        return Ok(false);
    }
    let prev =
        fs::read_to_string(&conf_path).map_err(|e| format!("Could not read nginx conf: {e}"))?;
    if prev.contains("/.well-known/acme-challenge/") && prev.contains(&site.docroot) {
        return Ok(false);
    }
    let block = nginx_acme_location_block(site.docroot.trim_end_matches('/'));
    let insert_at = prev
        .find("location /")
        .or_else(|| prev.find("location ^~"))
        .unwrap_or(prev.len());
    let mut next = String::with_capacity(prev.len() + block.len() + 4);
    next.push_str(&prev[..insert_at]);
    next.push_str(&block);
    next.push_str(&prev[insert_at..]);
    fs::write(&conf_path, next).map_err(|e| format!("Could not update nginx conf: {e}"))?;
    let _ = Command::new("nginx").arg("-t").status();
    let _ = Command::new("systemctl").args(["reload", "nginx"]).status();
    Ok(true)
}

#[allow(dead_code)]
pub(crate) fn httpd_conf_present() -> bool {
    Path::new(HTTPD_CONF).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_example_html_acme_paths() {
        assert!(legacy_acme_location(
            "/usr/local/lsws/Example/html/.well-known/acme-challenge/",
            "/home/example/public_html"
        ));
        assert!(!legacy_acme_location(
            "/home/example/public_html/.well-known/acme-challenge/",
            "/home/example/public_html"
        ));
    }

    #[test]
    fn heal_replaces_legacy_context() {
        let conf = r#"docRoot /home/ex/public_html/
context /.well-known/acme-challenge/ {
  location /usr/local/lsws/Example/html/.well-known/acme-challenge/
  allowBrowse 1
}
context / {
  allowBrowse 1
}
"#;
        let (out, changed) = heal_acme_challenge_contexts(conf, "/home/ex/public_html");
        assert!(changed);
        assert!(out.contains("/home/ex/public_html/.well-known/acme-challenge/"));
        assert!(!out.contains("Example/html"));
    }

    #[test]
    fn heal_strips_legacy_no_trailing_slash_acme_context() {
        let conf = r#"docRoot /home/ex/public_html/
context /.well-known/acme-challenge {
  location                /usr/local/lsws/Example/html/.well-known/acme-challenge
  allowBrowse             1
}
context /.well-known/acme-challenge/ {
  location                /home/ex/public_html/.well-known/acme-challenge/
  allowBrowse             1
}
"#;
        let (out, changed) = heal_acme_challenge_contexts(conf, "/home/ex/public_html");
        assert!(changed);
        assert!(!out.contains("Example/html"));
        assert!(!out.contains("context /.well-known/acme-challenge {"));
        assert!(out.contains("/home/ex/public_html/.well-known/acme-challenge/"));
    }

    #[test]
    fn vhssl_paths_rewritten() {
        let conf = r#"vhssl  {
  keyFile                 /old/privkey.pem
  certFile                /old/fullchain.pem
  certChain               1
}
"#;
        let (out, changed) = patch_vhssl_paths(
            conf,
            "/etc/letsencrypt/live/example.com-0001/fullchain.pem",
            "/etc/letsencrypt/live/example.com-0001/privkey.pem",
        );
        assert!(changed);
        assert!(out.contains("example.com-0001/fullchain.pem"));
        assert!(out.contains("example.com-0001/privkey.pem"));
    }
}
