//! Manage dashboard tab bodies (Domains, Logs, Config, Files, Plugins).
//! Overview: `panel_website_manage_overview`. SSL: `panel_website_manage_ssl`.

pub use crate::panel_website_manage_overview::tab_overview;
pub use crate::panel_website_manage_ssl::tab_ssl;

use crate::panel_ops_ftp::detect_ftp;
use crate::panel_ops_php::detect_php;
use crate::panel_website_logs_ui::logs_tab_html;
use crate::panel_website_manage_ui::{html_escape, section, tile};
use crate::service_detect::detect_web_server_label;
use crate::sites::{SiteRecord, list_sites, resolve_parent_domain};
use std::path::{Path, PathBuf};

fn child_sites(parent: &str) -> Vec<SiteRecord> {
    let Ok(all) = list_sites() else {
        return Vec::new();
    };
    all.into_iter()
        .filter(|site| {
            resolve_parent_domain(&site.domain)
                .ok()
                .flatten()
                .as_deref()
                == Some(parent)
        })
        .collect()
}

pub fn tab_domains(site: &SiteRecord) -> String {
    let domain_q = html_escape(&site.domain);
    let parent = resolve_parent_domain(&site.domain)
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut tiles = String::from(r#"<div class="manage-tile-grid">"#);
    if parent.is_empty() {
        tiles.push_str(&tile(
            &format!("/subdomains/create?parent={domain_q}"),
            "Add Sub-domain",
            "Create a nested site under this domain",
        ));
        tiles.push_str(&tile(
            "/subdomains",
            "List Sub-domains",
            "Open the Sub-domains registry",
        ));
    } else {
        tiles.push_str(&tile(
            "/websites",
            "List Websites",
            "Open the main Websites registry",
        ));
        tiles.push_str(&tile(
            "/subdomains",
            "List Sub-domains",
            "Open the Sub-domains registry",
        ));
    }
    tiles.push_str(&tile(
        &format!("/websites/manage?domain={domain_q}&tab=alias"),
        "Domain Alias",
        "Add, list, and remove ServerAlias hostnames",
    ));
    tiles.push_str(&tile(
        &format!("/websites/manage?domain={domain_q}&tab=cron"),
        "Cron Jobs",
        "Per-site schedules jailed to the site home",
    ));
    tiles.push_str("</div>");

    let mut list = String::new();
    if parent.is_empty() {
        let children = child_sites(&site.domain);
        if children.is_empty() {
            list.push_str(
                r#"<p class="manage-muted">No subdomains registered under this domain yet.</p>"#,
            );
        } else {
            list.push_str(r#"<ul>"#);
            for child in &children {
                let st = if child.enabled { "Active" } else { "Suspended" };
                list.push_str(&format!(
                    r#"<li><a href="/websites/manage?domain={d}">{d}</a> · {st} · SSL {ssl}</li>"#,
                    d = html_escape(&child.domain),
                    st = st,
                    ssl = html_escape(child.ssl.provider.label()),
                ));
            }
            list.push_str("</ul>");
        }
    } else {
        list.push_str(&format!(
            r#"<p class="manage-muted">Parent domain: <a href="/websites/manage?domain={p}">{p}</a></p>"#,
            p = html_escape(&parent),
        ));
    }
    if !site.aliases.is_empty() {
        list.push_str(
            r#"<p class="manage-muted" style="margin-top:12px;"><strong>Aliases:</strong> "#,
        );
        list.push_str(
            &site
                .aliases
                .iter()
                .map(|a| format!("<code>{}</code>", html_escape(a)))
                .collect::<Vec<_>>()
                .join(", "),
        );
        list.push_str(&format!(
            r#" · <a href="/websites/manage?domain={domain_q}&amp;tab=alias">Manage</a></p>"#
        ));
    }

    format!(
        "{tiles}{listed}",
        tiles = section("Domains", &tiles),
        listed = section("Registered under this site", &list),
    )
}

pub fn tab_logs(site: &SiteRecord) -> String {
    let _ = crate::panel_site_vhost_wire::ensure_site_vhost_logging(site);
    logs_tab_html(site)
}

fn vhost_candidates(domain: &str) -> Vec<PathBuf> {
    vec![
        PathBuf::from(format!("/usr/local/lsws/conf/vhosts/{domain}/vhost.conf")),
        PathBuf::from(format!("/etc/httpd/conf.d/{domain}.conf")),
        PathBuf::from(format!("/etc/apache2/sites-available/{domain}.conf")),
        PathBuf::from(format!("/etc/nginx/conf.d/{domain}.conf")),
        PathBuf::from(format!("/etc/nginx/sites-available/{domain}")),
        PathBuf::from(format!("/var/lib/cpn/vhosts/{domain}.conf")),
    ]
}

fn first_readable(paths: &[PathBuf]) -> Option<(PathBuf, String)> {
    for path in paths {
        if path.is_file()
            && let Ok(raw) = std::fs::read(path)
        {
            let take = raw.len().min(24_000);
            let text = String::from_utf8_lossy(&raw[..take]).into_owned();
            return Some((path.clone(), text));
        }
    }
    None
}

pub fn tab_config(site: &SiteRecord) -> String {
    let stack = detect_web_server_label();
    let domain_q = html_escape(&site.domain);
    let mut tiles = String::from(r#"<div class="manage-tile-grid">"#);
    tiles.push_str(&tile(
        "/server/php/configs",
        "Web Server Manager",
        &format!("Detected stack: {stack}"),
    ));
    tiles.push_str(&tile(
        &format!("/websites/manage?domain={domain_q}&tab=config#vhost"),
        "vHost Conf",
        "Read-only preview with backup note",
    ));
    tiles.push_str(&tile(
        &format!("/websites/manage?domain={domain_q}&tab=config#rewrite"),
        "Rewrite Rules",
        "Show .htaccess when present",
    ));
    tiles.push_str(&tile(
        "/server/php/extensions",
        "Change PHP",
        "Installed PHP detection",
    ));
    tiles.push_str("</div>");

    let php = detect_php();
    let php_line = format!(
        r#"<p class="manage-muted">PHP: {} · {}</p>"#,
        html_escape(php.version.as_deref().unwrap_or("not detected")),
        html_escape(&php.detail),
    );

    let vhost_block = match first_readable(&vhost_candidates(&site.domain)) {
        Some((path, body)) => {
            let escaped = html_escape(&body);
            format!(
                r#"<div id="vhost"><h3>vHost Conf</h3>
<p class="manage-muted">Read-only from <code>{}</code>. Edits require admin permission and a backup (write UI ships next).</p>
<pre class="manage-log-pre">{escaped}</pre></div>"#,
                html_escape(&path.display().to_string()),
            )
        }
        None => r#"<div id="vhost"><h3>vHost Conf</h3>
<p class="manage-muted">No vhost file found yet for this domain. Files appear after panel recipes wire the web stack.</p></div>"#.into(),
    };

    let htaccess = Path::new(&site.docroot).join(".htaccess");
    let rewrite_block = if htaccess.is_file() {
        match std::fs::read_to_string(&htaccess) {
            Ok(body) => format!(
                r#"<div id="rewrite"><h3>Rewrite Rules</h3>
<p class="manage-muted">From <code>{}</code></p>
<pre class="manage-log-pre">{}</pre></div>"#,
                html_escape(&htaccess.display().to_string()),
                html_escape(&body.chars().take(12_000).collect::<String>()),
            ),
            Err(err) => format!(
                r#"<div id="rewrite"><h3>Rewrite Rules</h3><p class="manage-muted">{}</p></div>"#,
                html_escape(&err.to_string())
            ),
        }
    } else {
        r#"<div id="rewrite"><h3>Rewrite Rules</h3>
<p class="manage-muted">No <code>.htaccess</code> in the document root yet.</p></div>"#
            .into()
    };

    let ssh = format!(
        r#"<div><h3>SSH / SFTP</h3>
<p class="manage-muted">Connect with the hosting account that owns this site. Document root: <code>{doc}</code>. Credentials are never shown in the panel.</p></div>"#,
        doc = html_escape(&site.docroot),
    );

    let is_sub = resolve_parent_domain(&site.domain)
        .ok()
        .flatten()
        .is_some();
    let cf = crate::panel_ops_cloudflare::cloudflare_configured();
    let mail_checked = if site.mail_support { " checked" } else { "" };
    let host_sel = if matches!(site.mail_dns_mode, crate::sites::MailDnsMode::Host) {
        " selected"
    } else {
        ""
    };
    let routing_sel = if matches!(
        site.mail_dns_mode,
        crate::sites::MailDnsMode::CloudflareEmailRouting
    ) {
        " selected"
    } else {
        ""
    };
    let mail_blurb = if is_sub {
        "Sub-domains default to mail off. Enable to publish mail DNS for this hostname, or leave off and use the parent mail host for client apps."
    } else {
        "Main website mail DNS. Host mail uses local Postfix/Dovecot; Cloudflare Email Routing publishes Cloudflare MX/SPF/DKIM instead."
    };
    let mail_block = format!(
        r#"<div id="mail-support"><h3>Mail support</h3>
<p class="manage-muted">{blurb}</p>
<form method="post" action="/websites/mail-support" class="stack-form" style="max-width:520px;">
  <input type="hidden" name="domain" value="{domain}">
  <label style="display:flex;align-items:flex-start;gap:8px;">
    <input type="checkbox" name="mail_support" value="1" style="margin-top:4px;"{checked}>
    <span><strong>Enable mail support</strong></span>
  </label>
  <label for="mail_dns_mode">Mail DNS mode</label>
  <select id="mail_dns_mode" name="mail_dns_mode">
    <option value="host"{host_sel}>Host mail (mail.&lt;domain&gt;)</option>
    <option value="cloudflare_email_routing"{routing_sel}{cf_disabled}>Cloudflare Email Routing</option>
  </select>
  <p class="manage-muted">{cf_note}</p>
  <button type="submit" class="btn-primary">Save mail settings</button>
</form></div>"#,
        blurb = html_escape(mail_blurb),
        domain = html_escape(&site.domain),
        checked = mail_checked,
        host_sel = host_sel,
        routing_sel = routing_sel,
        cf_disabled = if cf { "" } else { " disabled" },
        cf_note = if cf {
            "Cloudflare is connected. Turning mail off removes CPN-managed mail DNS records only."
        } else {
            "Cloudflare not connected (Local DNS). Email Routing needs a Cloudflare token under Cloudflare DNS."
        },
    );

    format!(
        "{tiles}{php}{vhost}{rewrite}{mail}{ssh}{suspend_msg}",
        tiles = section("Configurations", &tiles),
        php = php_line,
        vhost = vhost_block,
        rewrite = rewrite_block,
        mail = mail_block,
        ssh = ssh,
        suspend_msg = crate::panel_hub_pages_site_messages::site_suspend_message_form(
            &site.domain,
            &site.owner_suspend_message,
        ),
    )
}

pub fn tab_files(site: &SiteRecord) -> String {
    let domain_q = html_escape(&site.domain);
    let ftp = detect_ftp();
    let mut tiles = String::from(r#"<div class="manage-tile-grid">"#);
    tiles.push_str(&tile(
        &format!("/websites/files?domain={domain_q}"),
        "File Manager",
        "Open the full-page site File Manager (jailed to this site home)",
    ));
    tiles.push_str(&tile(
        &format!("/websites/manage?domain={domain_q}&tab=files#basedir"),
        "open_basedir",
        "PHP open_basedir hint for this docroot",
    ));
    tiles.push_str(&tile(
        "/ftp/create",
        "Create SFTP Acct",
        "Jailed OpenSSH SFTP",
    ));
    tiles.push_str(&tile(
        "/ftp/delete",
        "Delete SFTP Acct",
        "Remove jailed user",
    ));
    tiles.push_str("</div>");

    let basedir = format!(
        r#"<div id="basedir"><h3>open_basedir</h3>
<p class="manage-muted">Suggested scope for this site: <code>{docroot}</code> (and optional tmp). Apply via PHP configs when ready.</p>
<p class="manage-muted">FTP stack: {ftp}</p></div>"#,
        docroot = html_escape(&site.docroot),
        ftp = html_escape(&format!("{}: {}", ftp.stack, ftp.detail)),
    );

    format!(
        "{tiles}{basedir}",
        tiles = section("Files", &tiles),
        basedir = basedir,
    )
}

pub fn tab_plugins(site: &SiteRecord) -> String {
    let domain_q = html_escape(&site.domain);
    let mut tiles = String::from(r#"<div class="manage-tile-grid">"#);
    tiles.push_str(&tile(
        &format!("/plugins?domain={domain_q}"),
        "Plugins",
        "Site plugins, Plugin Store, and host packages for this domain",
    ));
    tiles.push_str(&tile(
        &format!("/backups?scope=site&domain={domain_q}"),
        "Backups",
        "Selective backups for this site",
    ));
    tiles.push_str("</div>");
    section("Plugins", &tiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> SiteRecord {
        SiteRecord {
            schema_version: 1,
            domain: "cpn-lab-test.example".into(),
            owner: "Admin".into(),
            docroot: "/tmp/cpn-manage-missing".into(),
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
        }
    }

    #[test]
    fn domains_has_tiles() {
        let html = tab_domains(&site());
        assert!(html.contains("Add Sub-domain"));
        assert!(html.contains("List Sub-domains"));
        assert!(html.contains("Cron Jobs"));
        assert!(html.contains("tab=alias"));
        assert!(html.contains("tab=cron"));
        assert!(!html.to_lowercase().contains("scaffold"));
    }

    #[test]
    fn plugins_tab_is_single_plugins_entry() {
        let html = tab_plugins(&site());
        assert!(html.contains("<strong>Plugins</strong>"));
        assert!(html.contains("manage-section-title\">Plugins</h2>"));
        assert!(html.contains("/plugins?domain="));
        assert!(html.contains("/backups?scope=site"));
        assert!(!html.contains("Site Apps"));
        assert!(!html.contains("/apps?"));
        assert!(!html.to_lowercase().contains("cyberpanel"));
    }

    #[test]
    fn logs_tab_opens_modal_not_inline_dump() {
        let html = tab_logs(&site());
        assert!(html.contains("manage-log-dialog"));
        assert!(html.contains("/api/websites/manage/logs"));
        assert!(html.contains("data-log-kind=\"access\""));
        assert!(html.contains("data-log-kind=\"error\""));
        assert!(html.contains("/settings/logs"));
        assert!(!html.to_lowercase().contains("cyberpanel"));
    }
}
