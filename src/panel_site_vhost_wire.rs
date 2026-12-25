//! Best-effort OLS/LSE and nginx vhost wiring so site access/error logs are written.
//!
//! Log files are always placed outside the public docroot. Generated vhconf includes
//! /logs/, /.git/, and /cgi-bin/ denies. Custom API/SPA contexts are soft-preserved.

use crate::litespeed_stack::{any_litespeed_installed, restart_litespeed};
use crate::panel_ops_ssl_acme_vhost::{
    ensure_docroot_acme_webroot, heal_acme_challenge_contexts, ols_site_acme_challenge_context,
};
use crate::panel_site_vhost_secure::{
    ensure_sensitive_denies_in_vhconf, ols_sensitive_denies, ols_sensitive_rewrite_rules,
    patch_vhconf_log_paths, vhconf_should_preserve,
};
use crate::panel_website_logs::{ensure_site_log_files, site_access_log_path, site_error_log_path};
use crate::sites::{SiteModify, SiteRecord, modify_site, site_home_from_record};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const HTTPD_CONF: &str = "/usr/local/lsws/conf/httpd_config.conf";

pub(crate) fn safe_vhost_name(domain: &str) -> String {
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

use crate::package_limits::{UNLIMITED, is_unlimited};

#[derive(Debug, Clone, Copy, Default)]
pub struct PhpResourceCaps {
    pub cpu_percent: i64,
    pub memory_mb: i64,
}

fn mem_limit_m(memory_mb: i64) -> String {
    if is_unlimited(memory_mb) || memory_mb <= 0 {
        "2047M".to_string()
    } else {
        format!("{memory_mb}M")
    }
}

fn ols_vhconf(
    docroot: &str,
    access_log: &str,
    error_log: &str,
    unix_user: Option<&str>,
    caps: PhpResourceCaps,
) -> String {
    // Include a default lsphp handler so brand-new sites are not HTML-only.
    // Migrated hosts keep their rich vhost.conf (extUser/socket/proxies).
    let lsphp = [
        "/usr/local/lsws/lsphp85/bin/lsphp",
        "/usr/local/lsws/lsphp84/bin/lsphp",
        "/usr/local/lsws/lsphp83/bin/lsphp",
        "/usr/local/lsws/lsphp82/bin/lsphp",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
    .unwrap_or("/usr/local/lsws/lsphp85/bin/lsphp");
    let mem = mem_limit_m(caps.memory_mb);
    let children = crate::ols_stability_heal::recommended_lsapi_children_for_site(caps.memory_mb);
    let ext_user = unix_user
        .map(|u| format!("  extUser                   {u}\n"))
        .unwrap_or_default();
    let denies = ols_sensitive_denies(docroot);
    let rewrite = ols_sensitive_rewrite_rules();
    let acme = ols_site_acme_challenge_context(docroot);
    let sock_addr =
        crate::ols_socket_path::ols_php_socket_address(crate::ols_socket_path::CPN_LSPHP_SOCK);
    format!(
        "# CPN-managed vhconf (site logging outside docroot + public path denies)\n\
         docRoot                   {docroot}/\n\
         enableGzip                1\n\
         index  {{\n\
           useServer               0\n\
           indexFiles              index.html, index.php\n\
         }}\n\
         errorlog {error_log} {{\n\
           logLevel                ERROR\n\
           rollingSize             10M\n\
           useServer               0\n\
         }}\n\
         accessLog {access_log} {{\n\
           rollingSize             10M\n\
           keepDays                30\n\
           compressArchive         0\n\
           logReferer              1\n\
           logUserAgent            1\n\
           useServer               0\n\
         }}\n\
         extprocessor lsphp {{\n\
           type                    lsapi\n\
           address                 {sock_addr}\n\
           maxConns                {children}\n\
           env                     LSAPI_CHILDREN={children}\n\
           initTimeout             60\n\
           retryTimeout            0\n\
           persistConn             1\n\
           respBuffer              0\n\
           autoStart               1\n\
           path                    {lsphp}\n\
           backlog                 100\n\
           instances               1\n\
           priority                0\n\
           memSoftLimit            {mem}\n\
           memHardLimit            {mem}\n\
           {ext_user}\
           procSoftLimit           1400\n\
           procHardLimit           1500\n\
         }}\n\
         scripthandler  {{\n\
           add                     lsapi:lsphp php\n\
         }}\n\
         {denies}\
         {acme}\
         context / {{\n\
           allowBrowse             1\n\
           location                {docroot}/\n\
           rewrite  {{\n\
             enable                1\n\
             RewriteFile           .htaccess\n\
           }}\n\
         }}\n\
         {rewrite}",
        children = children,
        mem = mem,
        ext_user = ext_user,
        denies = denies,
        acme = acme,
        rewrite = rewrite,
        sock_addr = sock_addr,
    )
}

/// Apply secure log paths + sensitive denies without wiping custom contexts.
fn soft_secure_existing_vhconf(
    prev: &str,
    docroot: &str,
    access_log: &str,
    error_log: &str,
    memory_mb: i64,
) -> String {
    let patched = patch_vhconf_log_paths(prev, access_log, error_log);
    let secured = ensure_sensitive_denies_in_vhconf(&patched, docroot);
    let (acme_healed, _) = heal_acme_challenge_contexts(&secured, docroot);
    let children = crate::ols_stability_heal::recommended_lsapi_children_for_site(memory_mb);
    let (normalized, _) = crate::ols_stability_heal::normalize_vhconf_lsapi(&acme_healed, children);
    normalized
}

fn is_rich_vhost_file(path: &Path) -> bool {
    path.is_file() && fs::metadata(path).map(|m| m.len() > 2000).unwrap_or(false)
}

/// Soft-secure every present OLS conf for a site (`vhost.conf` and/or `vhconf.conf`).
///
/// Rich migrated `vhost.conf` used to be the only rewrite target, which left the
/// companion thin `vhconf.conf` on nested-legacy docroot log paths.
fn rewrite_site_vhost_log_confs(
    site: &SiteRecord,
    cpu: i64,
    mem: i64,
    allow_full_thin_replace: bool,
) -> Result<bool, String> {
    let vh_name = safe_vhost_name(&site.domain);
    let vh_dir = PathBuf::from(format!("/usr/local/lsws/conf/vhosts/{vh_name}"));
    let rich_vhost = vh_dir.join("vhost.conf");
    let vhconf = vh_dir.join("vhconf.conf");
    let use_rich = is_rich_vhost_file(&rich_vhost);
    let access_s = site_access_log_path(site).display().to_string();
    let error_s = site_error_log_path(site).display().to_string();
    let unix_user = site.unix_user.as_deref();
    let mut changed = false;

    for path in [&rich_vhost, &vhconf] {
        if !path.is_file() {
            continue;
        }
        let prev = fs::read_to_string(path).unwrap_or_default();
        let thin_replace = allow_full_thin_replace
            && path == &vhconf
            && !use_rich
            && !vhconf_should_preserve(&prev);
        let body = if thin_replace {
            ols_vhconf(
                &site.docroot,
                &access_s,
                &error_s,
                unix_user,
                PhpResourceCaps {
                    cpu_percent: cpu,
                    memory_mb: mem,
                },
            )
        } else {
            soft_secure_existing_vhconf(&prev, &site.docroot, &access_s, &error_s, mem)
        };
        if prev == body {
            continue;
        }
        fs::write(path, body).map_err(|e| {
            format!(
                "Could not refresh {}: {e}",
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("vhconf")
            )
        })?;
        changed = true;
    }
    Ok(changed)
}

/// Best-effort LiteSpeed template limits after package changes.
///
/// Always creates preferred log files before rewriting log paths so OLS does
/// not point at a missing directory (legacy nested `docroot == home` sites).
pub fn refresh_site_php_resource_limits(
    site: &SiteRecord,
    cpu: i64,
    mem: i64,
) -> Result<(), String> {
    if !any_litespeed_installed() {
        return Ok(());
    }
    // Create preferred log dir/files before any vhconf path rewrite.
    ensure_site_log_files(site)?;
    let changed = rewrite_site_vhost_log_confs(site, cpu, mem, true)?;
    if changed {
        reload_litespeed_async();
    }
    Ok(())
}

fn insert_map_before_catchall(conf: &str, listener: &str, map_line: &str) -> Option<String> {
    if conf.contains(map_line.trim()) {
        return None;
    }
    let marker = format!("listener {listener}");
    let start = conf.find(&marker)?;
    let rest = &conf[start..];
    let end_rel = rest.find("\n}")?;
    let block_end = start + end_rel;
    let before = &conf[..block_end];
    let after = &conf[block_end..];
    // Prefer inserting before a catch-all map … *
    if let Some(catch) = before.rfind("map ") {
        let catch_slice = &before[catch..];
        if catch_slice.contains('*') {
            let mut out = String::with_capacity(conf.len() + map_line.len() + 2);
            out.push_str(&before[..catch]);
            out.push_str(map_line);
            if !map_line.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&before[catch..]);
            out.push_str(after);
            return Some(out);
        }
    }
    let mut out = String::with_capacity(conf.len() + map_line.len() + 2);
    out.push_str(before);
    out.push('\n');
    out.push_str(map_line.trim_end());
    out.push('\n');
    out.push_str(after);
    Some(out)
}

fn ensure_ols_site_vhost(site: &SiteRecord) -> Result<bool, String> {
    if !any_litespeed_installed() || !Path::new(HTTPD_CONF).is_file() {
        return Ok(false);
    }
    let home = site_home_from_record(site);
    let vh_name = safe_vhost_name(&site.domain);
    let vh_dir = PathBuf::from(format!("/usr/local/lsws/conf/vhosts/{vh_name}"));
    fs::create_dir_all(&vh_dir).map_err(|e| format!("Could not create OLS vhost dir: {e}"))?;

    // Prefer a rich migrated `vhost.conf` over a thin CPN template.
    // Overwriting migrated configs with a minimal vhconf caused PHP/proxy 404/500s.
    let rich_vhost = vh_dir.join("vhost.conf");
    let use_rich = is_rich_vhost_file(&rich_vhost);
    let (cpu, mem) = crate::host_resource_limits::host_limits_for_account(&site.owner)
        .unwrap_or((UNLIMITED, UNLIMITED));
    // Soft-secure both confs when present so companion vhconf is not left on docroot logs.
    let mut changed = rewrite_site_vhost_log_confs(site, cpu, mem, true)?;
    let config_file = if use_rich {
        format!("$SERVER_ROOT/conf/vhosts/{vh_name}/vhost.conf")
    } else {
        // Ensure a thin template exists when neither rich nor prior vhconf was written.
        let vhconf = vh_dir.join("vhconf.conf");
        if !vhconf.is_file() {
            let access_s = site_access_log_path(site).display().to_string();
            let error_s = site_error_log_path(site).display().to_string();
            let body = ols_vhconf(
                &site.docroot,
                &access_s,
                &error_s,
                site.unix_user.as_deref(),
                PhpResourceCaps {
                    cpu_percent: cpu,
                    memory_mb: mem,
                },
            );
            fs::write(&vhconf, body).map_err(|e| format!("Could not write vhconf: {e}"))?;
            changed = true;
        }
        format!("$SERVER_ROOT/conf/vhosts/{vh_name}/vhconf.conf")
    };

    let mut conf = fs::read_to_string(HTTPD_CONF)
        .map_err(|e| format!("Could not read httpd_config.conf: {e}"))?;

    let vh_markers = [
        format!("virtualHost {vh_name}"),
        format!("virtualhost {vh_name}"),
    ];
    let has_vh = vh_markers.iter().any(|m| conf.contains(m));
    if !has_vh {
        // Nested child sites historically used parent account vhRoot.
        let vh_root = home.display();
        let vh_block = format!(
            "\nvirtualHost {vh_name} {{\n  vhRoot                  {vh_root}/\n  configFile              {config_file}\n  allowSymbolLink         1\n  enableScript            1\n  restrained              1\n}}\n"
        );
        conf.push_str(&vh_block);
        changed = true;
    } else if use_rich {
        // Retarget an existing thin vhconf pointer to the rich vhost.conf.
        let thin = format!("$SERVER_ROOT/conf/vhosts/{vh_name}/vhconf.conf");
        let rich = format!("$SERVER_ROOT/conf/vhosts/{vh_name}/vhost.conf");
        if conf.contains(&thin) && !conf.contains(&rich) {
            conf = conf.replace(&thin, &rich);
            changed = true;
        }
    }

    let map_line = format!(
        "  map                      {vh_name} {domain}\n",
        domain = site.domain
    );
    // Wire HTTP and HTTPS. Skipping SSL left migrated sites HTTP-only or 404 on :443.
    for listener in ["SSL", "Default", "CPNHttp"] {
        if let Some(updated) = insert_map_before_catchall(&conf, listener, &map_line) {
            conf = updated;
            changed = true;
        }
    }

    if changed {
        fs::write(HTTPD_CONF, conf)
            .map_err(|e| format!("Could not update httpd_config.conf: {e}"))?;
        // Never block the panel request on a full LiteSpeed restart.
        reload_litespeed_async();
    }
    Ok(changed)
}

fn reload_litespeed_async() {
    std::thread::spawn(|| {
        if Path::new("/usr/local/lsws/bin/lswsctrl").is_file() {
            let _ = Command::new("/usr/local/lsws/bin/lswsctrl")
                .arg("restart")
                .status();
            return;
        }
        let _ = restart_litespeed();
    });
}

fn ensure_nginx_site_logs(site: &SiteRecord) -> Result<bool, String> {
    let nginx_bin = Path::new("/usr/sbin/nginx");
    if !nginx_bin.is_file() {
        return Ok(false);
    }
    // Only write a snippet when nginx is the site engine or no LiteSpeed is present.
    let engine = site.engine.as_deref().unwrap_or("");
    if any_litespeed_installed() && engine != "nginx" {
        return Ok(false);
    }
    let access = site_access_log_path(site);
    let error = site_error_log_path(site);
    let conf_path = PathBuf::from(format!("/etc/nginx/conf.d/cpn-{}.conf", site.domain));
    let body = format!(
        "# CPN managed site logging for {domain}\n\
         server {{\n\
           listen 80;\n\
           server_name {domain};\n\
           root {docroot};\n\
           access_log {access};\n\
           error_log {error};\n\
           location ^~ /logs/ {{ deny all; return 403; }}\n\
           location ^~ /.git/ {{ deny all; return 403; }}\n\
           location ^~ /cgi-bin/ {{ deny all; return 403; }}\n\
           location / {{\n\
             try_files $uri $uri/ /index.html;\n\
           }}\n\
         }}\n",
        domain = site.domain,
        docroot = site.docroot,
        access = access.display(),
        error = error.display(),
    );
    let prev = fs::read_to_string(&conf_path).unwrap_or_default();
    if prev == body {
        return Ok(false);
    }
    if let Some(parent) = conf_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("nginx conf.d: {e}"))?;
    }
    fs::write(&conf_path, body).map_err(|e| format!("Could not write nginx site conf: {e}"))?;
    let _ = Command::new("nginx").arg("-t").status();
    let _ = Command::new("systemctl").args(["reload", "nginx"]).status();
    Ok(true)
}

/// Ensure log files exist and the active web stack writes access/error logs for this site.
pub fn ensure_site_vhost_logging(site: &SiteRecord) -> Result<String, String> {
    ensure_site_log_files(site)?;
    let _ = ensure_docroot_acme_webroot(&site.docroot);
    let mut notes = Vec::new();
    if let Ok(acme) = crate::panel_ops_ssl_acme_vhost::heal_site_acme_vhost(site)
        && acme.contains("healed")
    {
        notes.push(acme);
    }
    if let Ok(true) = crate::panel_ops_ssl_acme_vhost::heal_nginx_site_acme_conf(site) {
        notes.push("nginx ACME webroot location updated".into());
    }
    match ensure_ols_site_vhost(site) {
        Ok(true) => notes.push("OpenLiteSpeed/LiteSpeed vhost log paths updated".to_string()),
        Ok(false) => {}
        Err(err) => notes.push(format!("LiteSpeed wire skipped: {err}")),
    }
    match ensure_nginx_site_logs(site) {
        Ok(true) => notes.push("nginx site log paths updated".to_string()),
        Ok(false) => {}
        Err(err) => notes.push(format!("nginx wire skipped: {err}")),
    }
    let vh_name = safe_vhost_name(&site.domain);
    if !site.vhost_wired
        && (Path::new(&format!(
            "/usr/local/lsws/conf/vhosts/{vh_name}/vhconf.conf"
        ))
        .is_file()
            || Path::new(&format!("/usr/local/lsws/conf/vhosts/{vh_name}/vhost.conf")).is_file()
            || Path::new(&format!("/etc/nginx/conf.d/cpn-{}.conf", site.domain)).is_file())
    {
        let _ = modify_site(
            &site.domain,
            SiteModify {
                vhost_wired: Some(true),
                ..Default::default()
            },
        );
    }
    if notes.is_empty() {
        Ok("Site log files ready".into())
    } else {
        Ok(notes.join("; "))
    }
}

/// Tip/upgrade heal: preferred log dirs + soft-secure log paths for every registered site.
///
/// Independent of package Unix-user slice apply (many nested legacy sites have no
/// `unix_user` and previously skipped the package-enforce refresh path).
pub fn heal_all_site_vhost_logging() -> Result<String, String> {
    let sites = crate::sites::list_sites()?;
    let mut ok = 0usize;
    let mut err = 0usize;
    for site in sites {
        match ensure_site_vhost_logging(&site) {
            Ok(_) => ok += 1,
            Err(_) => err += 1,
        }
    }
    Ok(format!(
        "site vhost logging heal: {ok} ok, {err} errors (of {} sites)",
        ok + err
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_name_keeps_fqdn() {
        assert_eq!(
            safe_vhost_name("test2.newstargeted.com"),
            "test2.newstargeted.com"
        );
        assert_eq!(safe_vhost_name("bad name!"), "bad_name_");
    }

    #[test]
    fn insert_map_before_star() {
        let conf = r#"listener CPNHttp {
  address                 *:80
  secure                  0
  map                     CPN *
}
"#;
        let updated = insert_map_before_catchall(
            conf,
            "CPNHttp",
            "  map                      test2.newstargeted.com test2.newstargeted.com\n",
        )
        .expect("insert");
        assert!(updated.contains("test2.newstargeted.com"));
        let star = updated.find("map                     CPN *").unwrap();
        let domain = updated.find("test2.newstargeted.com").unwrap();
        assert!(domain < star);
    }

    #[test]
    fn insert_map_into_ssl_listener() {
        let conf = r#"listener SSL {
  address                 *:443
  secure                  1
  map                     apex.example.com apex.example.com
}
"#;
        let updated = insert_map_before_catchall(
            conf,
            "SSL",
            "  map                      child.example.com child.example.com\n",
        )
        .expect("insert ssl");
        assert!(updated.contains("child.example.com"));
        assert!(updated.contains("listener SSL"));
    }

    #[test]
    fn ols_template_denies_logs_and_marks_managed() {
        let body = ols_vhconf(
            "/home/example.com/public_html",
            "/home/example.com/logs/access.log",
            "/home/example.com/logs/error.log",
            Some("exuser"),
            PhpResourceCaps {
                cpu_percent: -1,
                memory_mb: -1,
            },
        );
        assert!(body.contains("CPN-managed vhconf"));
        assert!(body.contains("context /logs/"));
        assert!(body.contains("context /.well-known/acme-challenge/"));
        assert!(body.contains("allowBrowse             0"));
        assert!(body.contains("/home/example.com/logs/access.log"));
        assert!(body.contains("RewriteRule ^/(logs|cgi-bin"));
        assert!(!body.contains("CyberPanel"));
    }

    #[test]
    fn soft_secure_keeps_api_context() {
        let prev = r#"docRoot /home/ex/app/
errorlog /home/ex/app/logs/error.log {
  logLevel ERROR
}
accessLog /home/ex/app/logs/access.log {
  keepDays 30
}
context /api/ {
  type                    proxy
  handler                 backend
}
context / {
  allowBrowse             1
  location                /home/ex/app/
}
"#;
        let out = soft_secure_existing_vhconf(
            prev,
            "/home/ex/app",
            "/home/ex/logs/app/access.log",
            "/home/ex/logs/app/error.log",
            -1,
        );
        assert!(out.contains("context /api/"));
        assert!(out.contains("context /logs/"));
        assert!(out.contains("/home/ex/logs/app/access.log"));
        assert!(!out.contains("/home/ex/app/logs/access.log"));
    }

    #[test]
    fn soft_secure_rewrites_vh_root_log_macros() {
        let prev = r#"docRoot /home/apex/child.example/
errorlog $VH_ROOT/logs/$VH_NAME.error_log {
  logLevel ERROR
}
accesslog $VH_ROOT/logs/$VH_NAME.access_log {
  keepDays 30
}
context /api/ {
  type                    proxy
}
context / {
  allowBrowse             1
}
"#;
        let out = soft_secure_existing_vhconf(
            prev,
            "/home/apex/child.example",
            "/home/apex/logs/child.example/access.log",
            "/home/apex/logs/child.example/error.log",
            -1,
        );
        assert!(out.contains("/home/apex/logs/child.example/error.log"));
        assert!(out.contains("/home/apex/logs/child.example/access.log"));
        assert!(!out.contains("$VH_ROOT/logs/"));
        assert!(out.contains("context /api/"));
        assert!(out.contains("allowBrowse             0"));
    }

    #[test]
    fn ensure_before_soft_secure_creates_log_targets() {
        use crate::sites::SiteRecord;
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let apex = std::env::temp_dir().join(format!("cpn-vh-refresh-logs-{stamp}"));
        let leaf = apex.join("app.example.com");
        fs::create_dir_all(&leaf).unwrap();
        let site = SiteRecord {
            schema_version: 1,
            domain: "app.example.com".into(),
            owner: "Admin".into(),
            docroot: leaf.to_string_lossy().into(),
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
            mail_support: true,
            mail_dns_mode: Default::default(),
        };
        // Same precondition refresh_site_php_resource_limits must satisfy.
        ensure_site_log_files(&site).unwrap();
        let access = site_access_log_path(&site);
        let error = site_error_log_path(&site);
        assert!(access.parent().unwrap().is_dir());
        assert!(access.is_file());
        assert!(error.is_file());
        let prev = format!(
            "docRoot {}\nerrorlog {}/logs/error.log {{\n  logLevel ERROR\n}}\naccessLog {}/logs/access.log {{\n  keepDays 7\n}}\ncontext /api/ {{\n  type proxy\n}}\ncontext / {{\n  allowBrowse 1\n}}\n",
            leaf.display(),
            leaf.display(),
            leaf.display()
        );
        let access_s = access.display().to_string();
        let error_s = error.display().to_string();
        let out = soft_secure_existing_vhconf(&prev, &site.docroot, &access_s, &error_s, -1);
        assert!(out.contains(&access_s) || out.contains(&access_s.replace('\\', "/")));
        assert!(out.contains("context /api/"));
        assert!(out.contains("context /logs/"));
        let _ = fs::remove_dir_all(&apex);
    }
}
