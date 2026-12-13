//! Per-domain SSL issue / renew / upload for CPN.
//!
//! Respects each site's `ssl.provider`. Does **not** force Let's Encrypt onto
//! domains set to None or Custom. Shared SAN certs only include children that
//! share the same auto provider and when the owner opts in.

use crate::panel_ops_ssl_inspect::{SslCertInsight, SslValidityKind, inspect_domain_ssl};
use crate::panel_ops_ssl_provider::{
    SiteSslSettings, SslCoverageMode, SslProvider, custom_cert_paths, names_for_coverage,
    ssl_material_dir,
};
use crate::paths;
use crate::sites::{SiteModify, SiteRecord, list_sites, load_site, modify_site, normalize_domain};
use crate::website_preview::ssl_material_present;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone)]
pub struct SslStatusRow {
    pub domain: String,
    pub provider: String,
    pub provider_label: String,
    pub has_cert: bool,
    pub certbot: bool,
    pub auto_issue: bool,
    pub include_subdomains_on_cert: bool,
    pub coverage_mode: String,
    pub shared_cert_owner: Option<String>,
    pub last_error: String,
    pub needs_issue: bool,
    /// Parsed validity (Valid / Expiring / Expired / Mismatch / …), not file presence alone.
    pub validity: SslValidityKind,
    pub expires_display: Option<String>,
    pub days_remaining: Option<i64>,
    pub issuer: String,
    pub sans_summary: String,
    pub insight_detail: String,
}

pub fn certbot_available() -> bool {
    crate::panel_ops_certbot_install::certbot_available()
}

pub fn cloudflare_dns_plugin_available() -> bool {
    Path::new("/usr/bin/certbot-dns-cloudflare").exists()
        || Command::new("certbot")
            .args(["plugins"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_ascii_lowercase()
                    .contains("dns-cloudflare")
            })
            .unwrap_or(false)
}

pub(crate) fn child_provider_pairs(parent: &str) -> Vec<(String, SslProvider)> {
    list_sites()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| {
            crate::sites::resolve_parent_domain(&s.domain)
                .ok()
                .flatten()
                .as_deref()
                == Some(parent)
        })
        .map(|s| (s.domain, s.ssl.provider))
        .collect()
}

pub fn ssl_status_for_domain(domain: &str) -> SslStatusRow {
    let site = load_site(domain).ok();
    let ssl = site.as_ref().map(|s| s.ssl.clone()).unwrap_or_default();
    let insight: SslCertInsight = inspect_domain_ssl(domain);
    let has = insight.kind != SslValidityKind::None
        || ssl_material_present(domain)
        || ssl
            .custom_cert_path
            .as_ref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(false);
    let certbot = certbot_available();
    let needs_issue = ssl.provider.supports_auto_issue() && !has;
    let sans_summary = if insight.sans.is_empty() {
        String::new()
    } else {
        insight
            .sans
            .iter()
            .take(6)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    };
    SslStatusRow {
        domain: domain.to_string(),
        provider: ssl.provider.as_str().to_string(),
        provider_label: ssl.provider.label().to_string(),
        has_cert: has,
        certbot,
        auto_issue: ssl.provider.supports_auto_issue(),
        include_subdomains_on_cert: ssl.include_subdomains_on_cert,
        coverage_mode: effective_coverage(&ssl).as_str().to_string(),
        shared_cert_owner: ssl.shared_cert_owner,
        last_error: ssl.last_error,
        needs_issue,
        validity: insight.kind,
        expires_display: insight.expires_display,
        days_remaining: insight.days_remaining,
        issuer: insight.issuer,
        sans_summary,
        insight_detail: insight.detail,
    }
}

pub fn ssl_status_all_sites() -> Vec<SslStatusRow> {
    list_sites()
        .unwrap_or_default()
        .into_iter()
        .map(|s| ssl_status_for_domain(&s.domain))
        .collect()
}

pub(crate) fn persist_ssl_error(domain: &str, err: &str) -> Result<(), String> {
    let site = load_site(domain)?;
    let mut ssl = site.ssl;
    ssl.last_error = err.to_string();
    ssl.last_origin_retry_unix = crate::panel_website_resources::unix_now();
    modify_site(
        domain,
        SiteModify {
            ssl: Some(ssl),
            ..SiteModify::default()
        },
    )?;
    Ok(())
}

pub(crate) fn persist_ssl_ok(domain: &str, ssl: SiteSslSettings) -> Result<(), String> {
    modify_site(
        domain,
        SiteModify {
            ssl: Some(ssl),
            ..SiteModify::default()
        },
    )?;
    Ok(())
}

pub fn set_domain_provider(domain: &str, provider: SslProvider) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let mut site = load_site(&domain)?;
    let prev = site.ssl.provider;
    site.ssl.provider = provider;
    if provider.is_custom() || provider.is_none() {
        site.ssl.shared_cert_owner = None;
        site.ssl.include_subdomains_on_cert = false;
    }
    site.ssl.last_error.clear();
    persist_ssl_ok(&domain, site.ssl)?;
    Ok(format!(
        "`{domain}` SSL provider: {} -> {} (siblings unchanged)",
        prev.label(),
        provider.label()
    ))
}

pub fn set_include_subdomains(domain: &str, include: bool) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let mut site = load_site(&domain)?;
    site.ssl.include_subdomains_on_cert = include;
    if include {
        site.ssl.coverage_mode = SslCoverageMode::San;
    }
    persist_ssl_ok(&domain, site.ssl)?;
    Ok(format!(
        "`{domain}` include-subdomains-on-cert set to {include}"
    ))
}

/// Set certificate coverage: Wildcard (default) or SAN (listed panel subdomains).
pub fn set_coverage_mode(domain: &str, mode: SslCoverageMode) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let mut site = load_site(&domain)?;
    site.ssl.coverage_mode = mode;
    site.ssl.include_subdomains_on_cert = matches!(mode, SslCoverageMode::San);
    persist_ssl_ok(&domain, site.ssl)?;
    Ok(format!(
        "`{domain}` certificate coverage set to {}",
        mode.label()
    ))
}

/// Legacy sites may only have `include_subdomains_on_cert`; treat that as SAN.
pub fn effective_coverage(ssl: &SiteSslSettings) -> SslCoverageMode {
    if ssl.include_subdomains_on_cert && ssl.coverage_mode == SslCoverageMode::Wildcard {
        return SslCoverageMode::San;
    }
    ssl.coverage_mode
}

pub(crate) fn write_cloudflare_ini() -> Result<std::path::PathBuf, String> {
    let settings = crate::panel_ops_cloudflare::load_cloudflare();
    if settings.api_token.trim().is_empty() {
        return Err(
            "Cloudflare API token required (configure under Cloudflare DNS API Settings)".into(),
        );
    }
    let dir = paths::join_data("ssl");
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create SSL dir: {e}"))?;
    let path = dir.join("cloudflare.ini");
    let body = format!("dns_cloudflare_api_token = {}\n", settings.api_token.trim());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true).mode(0o600);
        use std::io::Write;
        let mut f = options
            .open(&path)
            .map_err(|e| format!("Cannot write cloudflare.ini: {e}"))?;
        f.write_all(body.as_bytes())
            .map_err(|e| format!("Cannot write cloudflare.ini: {e}"))?;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        fs::write(&path, body).map_err(|e| format!("Cannot write cloudflare.ini: {e}"))?;
    }
    Ok(path)
}

fn zerossl_eab_path() -> std::path::PathBuf {
    paths::join_data("ssl/zerossl-eab.json")
}

/// Optional ZeroSSL EAB credentials (kid + hmac) in secure prefs; never commit secrets.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
pub struct ZeroSslEab {
    pub kid: String,
    pub hmac_key: String,
}

pub fn load_zerossl_eab() -> Option<ZeroSslEab> {
    let raw = fs::read_to_string(zerossl_eab_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(crate) fn run_certbot(args: &[&str]) -> Result<String, String> {
    if !certbot_available() {
        let _ = crate::panel_ops_certbot_install::ensure_certbot_on_path();
    }
    if !certbot_available() {
        return Err("certbot was not found on PATH. Install ACME certbot, then retry.".into());
    }
    let (bin, prefix) = crate::panel_ops_certbot_install::certbot_command();
    let mut cmd = Command::new(bin);
    for p in &prefix {
        cmd.arg(p);
    }
    let output = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Failed to run certbot: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");
    if !output.status.success() {
        let hint = if combined.to_ascii_lowercase().contains("rate limit")
            || combined.to_ascii_lowercase().contains("too many")
        {
            " ACME rate limit likely hit; wait and retry."
        } else {
            ""
        };
        let short: String = combined.chars().take(400).collect();
        return Err(format!("certbot failed.{hint} {short}"));
    }
    Ok(combined)
}

pub(crate) fn names_for_issue(site: &SiteRecord) -> Vec<String> {
    let kids = child_provider_pairs(&site.domain);
    let coverage = effective_coverage(&site.ssl);
    names_for_coverage(
        &site.domain,
        site.ssl.provider,
        coverage,
        site.ssl.include_subdomains_on_cert,
        &kids,
    )
}

pub fn upload_custom_ssl(domain: &str, cert_pem: &str, key_pem: &str) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let mut site = load_site(&domain)?;
    if cert_pem.trim().is_empty() || key_pem.trim().is_empty() {
        return Err("Certificate and private key PEM are required".into());
    }
    if !cert_pem.contains("BEGIN CERTIFICATE") || !key_pem.contains("BEGIN") {
        return Err("PEM appears invalid (missing BEGIN markers)".into());
    }
    let dir = ssl_material_dir(&domain);
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create SSL dir: {e}"))?;
    let (cert_path, key_path) = custom_cert_paths(&domain);
    fs::write(&cert_path, cert_pem.as_bytes()).map_err(|e| format!("Cannot write cert: {e}"))?;
    fs::write(&key_path, key_pem.as_bytes()).map_err(|e| format!("Cannot write key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
        let _ = fs::set_permissions(&cert_path, fs::Permissions::from_mode(0o644));
    }
    site.ssl.provider = SslProvider::Custom;
    site.ssl.custom_cert_path = Some(cert_path.display().to_string());
    site.ssl.custom_key_path = Some(key_path.display().to_string());
    site.ssl.shared_cert_owner = None;
    site.ssl.include_subdomains_on_cert = false;
    site.ssl.last_error.clear();
    persist_ssl_ok(&domain, site.ssl)?;
    Ok(format!(
        "Custom SSL stored for `{domain}` (no auto-renew). Key mode 600 under {}",
        dir.display()
    ))
}

pub fn renew_auto_providers() -> Result<String, String> {
    if !certbot_available() {
        return Err("certbot was not found on PATH; cannot renew".into());
    }
    // certbot renew only touches certs it manages; domains on None/Custom are untouched.
    let (bin, prefix) = crate::panel_ops_certbot_install::certbot_command();
    let mut cmd = Command::new(bin);
    for p in &prefix {
        cmd.arg(p);
    }
    let output = cmd
        .args(["renew", "--non-interactive"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Failed to run certbot renew: {e}"))?;
    if !output.status.success() {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let short: String = combined.chars().take(400).collect();
        let err = format!("certbot renew failed: {short}");
        crate::panel_notifications::notify_panel_admins(
            "SSL renew failed",
            &err.chars().take(220).collect::<String>(),
            crate::panel_notifications::CATEGORY_SSL,
        );
        return Err(err);
    }
    crate::panel_notifications::notify_panel_admins(
        "SSL renew completed",
        "certbot renew finished. Checking certificates that expire soon.",
        crate::panel_notifications::CATEGORY_SSL,
    );
    notify_expiring_ssl_certs();
    Ok("certbot renew completed (None/Custom domains were not forced)".into())
}

/// Push inbox items for origin certs that are expiring soon or already expired.
pub fn notify_expiring_ssl_certs() {
    use crate::panel_ops_ssl_inspect::SslValidityKind;
    for row in ssl_status_all_sites() {
        let (title, body) = match row.validity {
            SslValidityKind::ExpiringSoon => (
                "SSL certificate expiring soon",
                format!(
                    "{} expires {} ({} days left).",
                    row.domain,
                    row.expires_display.as_deref().unwrap_or("soon"),
                    row.days_remaining
                        .map(|d| d.to_string())
                        .unwrap_or_else(|| "?".into())
                ),
            ),
            SslValidityKind::Expired => (
                "SSL certificate expired",
                format!(
                    "{} expired on {}.",
                    row.domain,
                    row.expires_display.as_deref().unwrap_or("unknown")
                ),
            ),
            _ => continue,
        };
        let owner = crate::sites::load_site(&row.domain)
            .map(|s| s.owner)
            .unwrap_or_default();
        crate::panel_notifications::notify_owner_and_admins(
            &owner,
            title,
            &body.chars().take(220).collect::<String>(),
            crate::panel_notifications::CATEGORY_SSL,
        );
    }
}

pub fn issue_all_needing_auto() -> Result<String, String> {
    let rows = ssl_status_all_sites();
    if rows.is_empty() {
        return Err("No sites registered in CPN".into());
    }
    let mut ok = 0u32;
    let mut skip = 0u32;
    let mut fail = Vec::new();
    for row in rows {
        if !row.auto_issue {
            skip += 1;
            continue;
        }
        if row.has_cert {
            skip += 1;
            continue;
        }
        if row.shared_cert_owner.is_some() {
            skip += 1;
            continue;
        }
        match crate::panel_ops_ssl_issue::issue_or_renew(&row.domain) {
            Ok(_) => ok += 1,
            Err(e) => fail.push(format!("{}: {e}", row.domain)),
        }
    }
    if ok == 0 && !fail.is_empty() {
        return Err(format!(
            "No certificates issued. Failures: {}",
            fail.into_iter().take(5).collect::<Vec<_>>().join(" | ")
        ));
    }
    let fail_n = fail.len();
    Ok(format!(
        "Bulk SSL: {ok} issued, {skip} skipped (None/Custom/has-cert/shared), {fail_n} failed{}",
        if fail.is_empty() {
            String::new()
        } else {
            format!(
                ". Errors: {}",
                fail.into_iter().take(3).collect::<Vec<_>>().join(" | ")
            )
        }
    ))
}

// Compatibility aliases used by earlier Cloudflare DNS + LE routes/UI.
pub fn issue_lets_encrypt(domain: &str) -> Result<String, String> {
    crate::panel_ops_ssl_issue::issue_or_renew(domain)
}
pub fn issue_le_for_all_without_custom() -> Result<String, String> {
    issue_all_needing_auto()
}
pub fn renew_lets_encrypt_all() -> Result<String, String> {
    renew_auto_providers()
}
pub fn set_custom_ssl(domain: &str) -> Result<String, String> {
    set_domain_provider(domain, SslProvider::Custom)
}
pub fn restore_lets_encrypt(domain: &str) -> Result<String, String> {
    set_domain_provider(domain, SslProvider::LetsEncrypt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;
    use crate::sites::create_site_with_ssl;

    #[test]
    fn none_refuses_issue() {
        with_test_data_dir(|| {
            create_site_with_ssl(
                "cpn-lab-test.example",
                "Admin",
                None,
                None,
                None,
                Some(SslProvider::None),
            )
            .map(|(s, _)| s)
            .unwrap();
            let err =
                crate::panel_ops_ssl_issue::issue_or_renew("cpn-lab-test.example").unwrap_err();
            assert!(err.contains("None"));
        });
    }

    #[test]
    fn sibling_providers_isolated() {
        with_test_data_dir(|| {
            create_site_with_ssl(
                "example.com",
                "Admin",
                None,
                None,
                None,
                Some(SslProvider::LetsEncrypt),
            )
            .map(|(s, _)| s)
            .unwrap();
            create_site_with_ssl(
                "a.example.com",
                "Admin",
                None,
                None,
                None,
                Some(SslProvider::None),
            )
            .map(|(s, _)| s)
            .unwrap();
            create_site_with_ssl(
                "b.example.com",
                "Admin",
                None,
                None,
                None,
                None, // inherit LE from parent as initial only
            )
            .map(|(s, _)| s)
            .unwrap();
            assert_eq!(
                load_site("a.example.com").unwrap().ssl.provider,
                SslProvider::None
            );
            assert_eq!(
                load_site("b.example.com").unwrap().ssl.provider,
                SslProvider::LetsEncrypt
            );
            set_domain_provider("b.example.com", SslProvider::Custom).unwrap();
            assert_eq!(
                load_site("example.com").unwrap().ssl.provider,
                SslProvider::LetsEncrypt
            );
            assert_eq!(
                load_site("b.example.com").unwrap().ssl.provider,
                SslProvider::Custom
            );
        });
    }
}
