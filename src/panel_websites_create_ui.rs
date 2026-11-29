//! Create Website page: Cloudflare zone picker vs local DNS, ACL owner/docroot fields.

use crate::account_mgmt::list_accounts;
use crate::packages::is_panel_admin;
use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_cloudflare_verify::list_accessible_zones;
use crate::sites::normalize_domain;

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn section_heading(title: &str, blurb: &str) -> String {
    format!(
        r#"
      <div class="dashboard-heading">
        <div>
          <p class="eyebrow">CPN PANEL</p>
          <h1>{title}</h1>
          <p>{blurb}</p>
        </div>
      </div>"#,
        title = html_escape(title),
        blurb = html_escape(blurb),
    )
}

fn notice_block(kind: &str, message: Option<&str>) -> String {
    let Some(message) = message.filter(|value| !value.is_empty()) else {
        return String::new();
    };
    let class = if kind == "error" {
        "panel-notice error"
    } else {
        "panel-notice ok"
    };
    format!(
        r#"<p class="{class}" role="status">{msg}</p>"#,
        msg = html_escape(message)
    )
}

/// True when the FQDN equals a zone or is a subdomain under it.
pub fn domain_under_cloudflare_zone(domain: &str, zone: &str) -> bool {
    let d = domain.trim().to_ascii_lowercase();
    let z = zone.trim().to_ascii_lowercase();
    if d.is_empty() || z.is_empty() {
        return false;
    }
    d == z || d.ends_with(&format!(".{z}"))
}

/// Resolve submitted domain from free-text or Cloudflare zone + optional subdomain.
pub fn resolve_create_domain(
    domain_raw: &str,
    cf_zone: &str,
    cf_subdomain: &str,
    cloudflare_mode: bool,
) -> Result<String, String> {
    if cloudflare_mode {
        let zone = cf_zone.trim().to_ascii_lowercase();
        if zone.is_empty() {
            return Err("Select a Cloudflare zone (domain)".into());
        }
        let sub = cf_subdomain.trim().trim_matches('.').to_ascii_lowercase();
        let combined = if sub.is_empty() {
            zone.clone()
        } else if sub == zone || sub.ends_with(&format!(".{zone}")) {
            sub
        } else {
            format!("{sub}.{zone}")
        };
        let domain = normalize_domain(&combined)?;
        if !domain_under_cloudflare_zone(&domain, &zone) {
            return Err(
                "Domain must be the selected Cloudflare zone or a subdomain under it".into(),
            );
        }
        return Ok(domain);
    }
    normalize_domain(domain_raw)
}

/// Enforce Cloudflare allowlist when the operator has Cloudflare credentials.
pub fn require_domain_in_cloudflare_zones(domain: &str) -> Result<(), String> {
    if !cloudflare_configured() {
        return Ok(());
    }
    let zones = list_accessible_zones(100)
        .map_err(|e| format!("Cloudflare is connected but zones could not be listed: {e}"))?;
    if zones.is_empty() {
        return Err(
            "Cloudflare is connected but no active zones were found. Add a zone in Cloudflare first."
                .into(),
        );
    }
    if zones
        .iter()
        .any(|z| domain_under_cloudflare_zone(domain, z))
    {
        return Ok(());
    }
    Err(format!(
        "Domain `{domain}` is not under an accessible Cloudflare zone. Pick a zone from Create Website."
    ))
}

fn domain_fields_html(cloudflare_mode: bool, zones: &[String], zone_error: Option<&str>) -> String {
    if cloudflare_mode {
        let mut options = String::from(r#"<option value="">Select Cloudflare zone…</option>"#);
        for zone in zones {
            options.push_str(&format!(
                r#"<option value="{v}">{v}</option>"#,
                v = html_escape(zone)
            ));
        }
        let err = zone_error
            .map(|e| {
                format!(
                    r#"<p class="panel-notice error" role="status">{msg}</p>"#,
                    msg = html_escape(e)
                )
            })
            .unwrap_or_default();
        let empty_hint = if zones.is_empty() {
            r#"<p class="muted">No active Cloudflare zones returned. Add a zone in Cloudflare, then reload this page.</p>"#
        } else {
            ""
        };
        format!(
            r#"<p class="muted"><strong>DNS mode:</strong> Cloudflare connected. Choose an apex zone for a main website. Use <a href="/subdomains/create">Create Sub-domain</a> for nested sites.</p>
          {err}
          {empty_hint}
          <label for="cf_zone">Cloudflare zone</label>
          <select id="cf_zone" name="cf_zone" required {disabled}>
            {options}
          </select>
          <input type="hidden" name="cf_subdomain" value="">
          <p class="muted">Creates the apex zone only (example.com). For <code>blog.example.com</code>, use Create Sub-domain.</p>"#,
            err = err,
            empty_hint = empty_hint,
            options = options,
            disabled = if zones.is_empty() { "disabled" } else { "" },
        )
    } else {
        r#"<p class="muted"><strong>DNS mode:</strong> Local DNS (Cloudflare not connected). Enter a main domain only. Nested sites use <a href="/subdomains/create">Create Sub-domain</a>.</p>
          <label for="domain">Domain</label>
          <input id="domain" name="domain" type="text" required placeholder="example.com" autocomplete="off">"#
            .to_string()
    }
}

fn owner_fields_html(viewer: &str, admin: bool) -> String {
    if admin {
        let accounts = list_accounts().unwrap_or_default();
        let mut options = String::new();
        let mut saw_self = false;
        for acct in &accounts {
            let selected = if acct.username.eq_ignore_ascii_case(viewer) {
                saw_self = true;
                " selected"
            } else {
                ""
            };
            options.push_str(&format!(
                r#"<option value="{v}"{selected}>{v}</option>"#,
                v = html_escape(&acct.username),
                selected = selected
            ));
        }
        if !saw_self {
            options.insert_str(
                0,
                &format!(
                    r#"<option value="{v}" selected>{v}</option>"#,
                    v = html_escape(viewer)
                ),
            );
        }
        format!(
            r#"<label for="owner">Owner</label>
          <select id="owner" name="owner" required>
            {options}
          </select>
          <p class="muted">Admins may assign the site to any panel account.</p>"#,
            options = options
        )
    } else {
        format!(
            r#"<label for="owner">Owner</label>
          <input id="owner" name="owner" type="text" value="{v}" readonly autocomplete="username">
          <p class="muted">Package accounts own sites as themselves. Owner cannot be changed.</p>"#,
            v = html_escape(viewer)
        )
    }
}

fn docroot_fields_html(admin: bool) -> String {
    if admin {
        r#"<label for="docroot">Docroot (optional)</label>
          <input id="docroot" name="docroot" type="text" placeholder="/home/example.com/public_html">
          <p class="muted"><strong>Warning:</strong> Leave blank to use the default under the domain home. A custom docroot can break package ACL paths and File Manager jails. Override only when you know the path layout.</p>"#
            .to_string()
    } else {
        r#"<input type="hidden" name="docroot" value="">
          <p class="muted">Document root uses the package default under the domain home. Custom docroots are reserved for administrators (changing them can break ACL and package paths).</p>"#
            .to_string()
    }
}

/// Full Create Website page body (form only).
pub fn websites_create_main(username: &str, notice: Option<&str>, error: Option<&str>) -> String {
    let admin = is_panel_admin(username);
    let cf = cloudflare_configured();
    let (zones, zone_error) = if cf {
        match list_accessible_zones(100) {
            Ok(z) => (z, None),
            Err(e) => (Vec::new(), Some(e)),
        }
    } else {
        (Vec::new(), None)
    };
    // Prefer the zone picker when Cloudflare is connected and zones loaded.
    let use_cf_picker = cf && zone_error.is_none() && !zones.is_empty();
    let domain_html = if cf && !use_cf_picker {
        let fallback_err = zone_error
            .as_deref()
            .unwrap_or("Cloudflare is connected but no zones are available yet.");
        format!(
            r#"<p class="panel-notice error" role="status">{msg}</p>
          <p class="muted"><strong>DNS mode:</strong> Cloudflare connected, but the zone picker is unavailable. Enter a domain that belongs to one of your Cloudflare zones (server will verify).</p>
          <label for="domain">Domain</label>
          <input id="domain" name="domain" type="text" required placeholder="example.com" autocomplete="off">"#,
            msg = html_escape(fallback_err)
        )
    } else {
        domain_fields_html(use_cf_picker, &zones, None)
    };

    format!(
        r#"{heading}
      {ok}
      {err}
      <article class="section-card">
        <h2>Create Website</h2>
        <p>Creates a main domain home and document root. Nested sites belong under <a href="/subdomains/create">Create Sub-domain</a>.</p>
        <p class="muted"><a href="/websites/list">Back to website list</a> · <a href="/subdomains">Sub-domains</a></p>
        <form method="post" action="/websites/create" class="stack-form" style="max-width:560px;">
          {domain_html}
          {owner_html}
          {docroot_html}
          <button type="submit" class="btn-primary">Create website</button>
        </form>
      </article>"#,
        heading = section_heading(
            "Create Website",
            "Add a main domain home under /home and optional document root.",
        ),
        ok = notice_block("ok", notice),
        err = notice_block("error", error),
        domain_html = domain_html,
        owner_html = owner_fields_html(username, admin),
        docroot_html = docroot_fields_html(admin),
    )
}

/// Create Sub-domain page: parent main site + label.
pub fn subdomains_create_main(
    username: &str,
    preselect_parent: Option<&str>,
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    use crate::backups::is_subdomain_site;
    use crate::sites::list_sites;

    let admin = is_panel_admin(username);
    let parents: Vec<_> = list_sites()
        .unwrap_or_default()
        .into_iter()
        .filter(|site| !is_subdomain_site(&site.domain))
        .collect();
    let mut options = String::from(r#"<option value="">Select parent website…</option>"#);
    let want = preselect_parent.unwrap_or("").trim().to_ascii_lowercase();
    for site in &parents {
        let selected = if site.domain.eq_ignore_ascii_case(&want) {
            " selected"
        } else {
            ""
        };
        options.push_str(&format!(
            r#"<option value="{v}"{selected}>{v}</option>"#,
            v = html_escape(&site.domain),
            selected = selected
        ));
    }
    let empty = if parents.is_empty() {
        r#"<p class="panel-notice error" role="status">No main websites yet. <a href="/websites/create">Create a Website</a> first, then add a sub-domain.</p>"#
    } else {
        ""
    };
    let cf = cloudflare_configured();
    let dns_mode = if cf {
        r#"<p class="muted"><strong>DNS mode:</strong> Cloudflare connected. Website A/AAAA can sync; mail DNS only when Enable mail support is checked.</p>"#
    } else {
        r#"<p class="muted"><strong>DNS mode:</strong> Local DNS (Cloudflare not connected). Mail support still prepares local mail readiness when enabled.</p>"#
    };
    let mail_block = format!(
        r#"<label style="display:flex;align-items:flex-start;gap:8px;margin-top:8px;">
            <input type="checkbox" name="mail_support" value="1" style="margin-top:4px;" {disabled}>
            <span><strong>Enable mail support</strong><br>
            <span class="muted">Off by default. When off, CPN skips <code>mail.&lt;sub-domain&gt;</code> and related SPF/DKIM/DMARC Cloudflare records. Turn on later under Manage, or when creating a mailbox.</span></span>
          </label>
          <label for="mail_dns_mode" style="margin-top:10px;">Mail DNS mode</label>
          <select id="mail_dns_mode" name="mail_dns_mode" {disabled}>
            <option value="host" selected>Host mail (mail.&lt;domain&gt;)</option>
            <option value="cloudflare_email_routing"{cf_disabled}>Cloudflare Email Routing</option>
          </select>
          <p class="muted">Host mail uses local Postfix/Dovecot. Email Routing publishes Cloudflare MX/SPF/DKIM instead (requires Cloudflare).</p>"#,
        disabled = if parents.is_empty() { "disabled" } else { "" },
        cf_disabled = if cf { "" } else { " disabled" },
    );
    format!(
        r#"{heading}
      {ok}
      {err}
      <article class="section-card">
        <h2>Create Sub-domain</h2>
        <p>Creates a nested site under an existing parent (for example <code>blog.example.com</code> under <code>example.com</code>).</p>
        <p class="muted"><a href="/subdomains">Back to sub-domain list</a> · <a href="/websites/list">Websites</a></p>
        {dns_mode}
        {empty}
        <form method="post" action="/subdomains/create" class="stack-form" style="max-width:560px;">
          <label for="parent">Parent website</label>
          <select id="parent" name="parent" required {disabled}>
            {options}
          </select>
          <label for="label">Sub-domain label</label>
          <input id="label" name="label" type="text" required placeholder="blog" autocomplete="off" pattern="[A-Za-z0-9]([A-Za-z0-9-]{{0,61}}[A-Za-z0-9])?" {disabled}>
          <p class="muted">Enter <code>blog</code> to create <code>blog.parent.com</code>. Parent must already exist.</p>
          {owner_html}
          {docroot_html}
          {mail_block}
          <button type="submit" class="btn-primary" {disabled}>Create sub-domain</button>
        </form>
      </article>"#,
        heading = section_heading(
            "Create Sub-domain",
            "Add a nested site under an existing main website.",
        ),
        ok = notice_block("ok", notice),
        err = notice_block("error", error),
        dns_mode = dns_mode,
        empty = empty,
        options = options,
        disabled = if parents.is_empty() { "disabled" } else { "" },
        owner_html = owner_fields_html(username, admin),
        docroot_html = docroot_fields_html(admin),
        mail_block = mail_block,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloudflare_zone_match_apex_and_sub() {
        assert!(domain_under_cloudflare_zone("example.com", "example.com"));
        assert!(domain_under_cloudflare_zone(
            "blog.example.com",
            "example.com"
        ));
        assert!(domain_under_cloudflare_zone(
            "a.b.example.com",
            "example.com"
        ));
        assert!(!domain_under_cloudflare_zone("example.org", "example.com"));
        assert!(!domain_under_cloudflare_zone(
            "notexample.com",
            "example.com"
        ));
    }

    #[test]
    fn resolve_create_domain_local_and_cf() {
        assert_eq!(
            resolve_create_domain("Example.COM", "", "", false).unwrap(),
            "example.com"
        );
        assert_eq!(
            resolve_create_domain("", "example.com", "", true).unwrap(),
            "example.com"
        );
        assert_eq!(
            resolve_create_domain("", "example.com", "blog", true).unwrap(),
            "blog.example.com"
        );
        assert_eq!(
            resolve_create_domain("", "example.com", "blog.example.com", true).unwrap(),
            "blog.example.com"
        );
        assert!(resolve_create_domain("", "", "blog", true).is_err());
    }
}
