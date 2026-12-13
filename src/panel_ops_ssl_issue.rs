//! ACME / Cloudflare CA issue paths for CPN SSL.

use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_ssl_le::{
    cloudflare_dns_plugin_available, effective_coverage, load_zerossl_eab, names_for_issue,
    persist_ssl_error, persist_ssl_ok, run_certbot, write_cloudflare_ini,
};
use crate::panel_ops_ssl_provider::{SslCoverageMode, SslProvider};
use crate::sites::{SiteRecord, load_site, normalize_domain};
use std::path::Path;

/// Issue or renew according to the domain's own provider setting.
pub fn issue_or_renew(domain: &str) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let site = load_site(&domain)?;
    let owner = site.owner.clone();
    let result = match site.ssl.provider {
        SslProvider::None => Err(format!(
            "`{domain}` SSL provider is None: CPN will not issue, install, or auto-renew"
        )),
        SslProvider::Custom => Err(format!(
            "`{domain}` uses Custom SSL. Upload cert/key (no auto-renew) or switch provider first"
        )),
        SslProvider::LetsEncrypt => issue_acme(&site, "letsencrypt"),
        SslProvider::ZeroSsl => issue_acme(&site, "zerossl"),
        SslProvider::CloudflareCa => issue_cloudflare_ca(&site),
    };
    match &result {
        Ok(msg) => {
            let body: String = msg.chars().take(220).collect();
            crate::panel_notifications::notify_owner_and_admins(
                &owner,
                "SSL certificate renewed",
                &body,
                crate::panel_notifications::CATEGORY_SSL,
            );
        }
        Err(err) => {
            let body: String = format!("{domain}: {err}").chars().take(220).collect();
            crate::panel_notifications::notify_owner_and_admins(
                &owner,
                "SSL certificate failed",
                &body,
                crate::panel_notifications::CATEGORY_SSL,
            );
        }
    }
    result
}

/// Let's Encrypt on the origin as backup when Cloudflare is public TLS.
/// Does not treat Cloudflare edge TLS as a local origin certificate.
pub fn issue_origin_backup(domain: &str) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    crate::panel_perf_cache::caches()
        .ssl_insight
        .invalidate(&domain);
    match crate::panel_ops_certbot_install::ensure_certbot_on_path() {
        Ok(_) => {}
        Err(e) => {
            let _ = persist_ssl_error(&domain, &e);
            return Err(e);
        }
    }
    let mut site = load_site(&domain)?;
    if site.ssl.provider == SslProvider::Custom {
        let has_custom = site
            .ssl
            .custom_cert_path
            .as_ref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(false);
        if has_custom {
            return Err(format!(
                "`{domain}` already has Custom SSL on the origin. Keep that cert, or switch provider before issuing Let's Encrypt."
            ));
        }
        site.ssl.provider = SslProvider::LetsEncrypt;
    }
    if site.ssl.provider == SslProvider::None {
        site.ssl.provider = SslProvider::LetsEncrypt;
    }
    site.ssl.install_origin_cert = true;
    site.ssl.last_error.clear();
    persist_ssl_ok(&domain, site.ssl.clone())?;
    let site = load_site(&domain)?;
    let dns_ready = cloudflare_configured() && cloudflare_dns_plugin_available();
    let coverage = effective_coverage(&site.ssl);
    let needs_wildcard = matches!(coverage, SslCoverageMode::Wildcard);
    // Apex/SAN prefer HTTP-01. Wildcard uses DNS-01 only when Cloudflare DNS-01 is ready.
    let force_http01 = !(needs_wildcard && dns_ready);
    let msg = issue_acme_inner(&site, "letsencrypt", force_http01)?;
    Ok(format!(
        "Origin Let's Encrypt backup for `{domain}`. {msg} If Cloudflare proxy stops, origin HTTPS still uses this certificate."
    ))
}

pub(crate) fn issue_acme(site: &SiteRecord, server_kind: &str) -> Result<String, String> {
    let coverage = effective_coverage(&site.ssl);
    let needs_wildcard = matches!(coverage, SslCoverageMode::Wildcard);
    let dns_ready = cloudflare_configured() && cloudflare_dns_plugin_available();
    let force_http01 = !(needs_wildcard && dns_ready);
    issue_acme_inner(site, server_kind, force_http01)
}

pub(crate) fn http01_names(site: &SiteRecord) -> Vec<String> {
    let mut names = names_for_issue(site);
    names.retain(|n| !n.starts_with("*."));
    if names.is_empty() {
        names.push(site.domain.clone());
    }
    names
}

fn acme_error_suggests_dns_retry(err: &str) -> bool {
    let e = err.to_ascii_lowercase();
    e.contains("unauthorized")
        || e.contains("connection")
        || e.contains("timeout")
        || e.contains("403")
        || e.contains("404")
        || e.contains("challenge")
        || e.contains("proxy")
        || e.contains("during a secondary validation")
}

pub(crate) fn issue_acme_inner(
    site: &SiteRecord,
    server_kind: &str,
    force_http01: bool,
) -> Result<String, String> {
    let domain = site.domain.clone();
    let coverage = effective_coverage(&site.ssl);
    let dns_ready = cloudflare_configured() && cloudflare_dns_plugin_available();
    let (_, proxied) = crate::panel_ops_ssl_public::cloudflare_hostname_tls(&domain);
    let _ = crate::panel_ops_certbot_install::ensure_certbot_on_path();
    let _ = crate::panel_ops_ssl_acme_vhost::heal_site_acme_vhost(site);
    let _repair = crate::panel_ops_ssl_le_lineage::heal_broken_renewal_configs(&domain);
    let names = if force_http01 {
        http01_names(site)
    } else {
        names_for_issue(site)
    };
    let needs_wildcard_dns = !force_http01
        && (matches!(coverage, SslCoverageMode::Wildcard)
            || names.iter().any(|n| n.starts_with("*.")));
    let prefer_dns = needs_wildcard_dns || (proxied && dns_ready);
    let mut args: Vec<String> = vec![
        "certonly".into(),
        "--non-interactive".into(),
        "--agree-tos".into(),
        "--register-unsafely-without-email".into(),
    ];
    for flag in crate::panel_ops_ssl_le_lineage::certbot_recover_flags(&domain) {
        if !args.iter().any(|a| a == &flag) {
            args.push(flag);
        }
    }
    if server_kind == "zerossl" {
        let Some(eab) = load_zerossl_eab() else {
            return Err(
                "ZeroSSL requires EAB credentials in /var/lib/cpn/ssl/zerossl-eab.json (kid + hmac_key). Not stored in the repo."
                    .into(),
            );
        };
        if eab.kid.trim().is_empty() || eab.hmac_key.trim().is_empty() {
            return Err("ZeroSSL EAB kid/hmac_key are empty".into());
        }
        args.push("--server".into());
        args.push("https://acme.zerossl.com/v2/DV90".into());
        args.push("--eab-kid".into());
        args.push(eab.kid.trim().to_string());
        args.push("--eab-hmac-key".into());
        args.push(eab.hmac_key.trim().to_string());
    }
    let use_dns = if prefer_dns {
        if !cloudflare_configured() {
            return Err(
                "DNS-01 requires a Cloudflare API token under Cloudflare DNS > API Settings (wildcard or orange-cloud hostname)."
                    .into(),
            );
        }
        if !cloudflare_dns_plugin_available() {
            return Err(
                "DNS-01 requires certbot-dns-cloudflare. Install the plugin, or use grey-cloud DNS for HTTP-01 webroot."
                    .into(),
            );
        }
        true
    } else {
        false
    };
    let base_args = args.clone();
    let build_args = |auth_dns: bool| -> Result<Vec<String>, String> {
        let mut out = base_args.clone();
        if auth_dns {
            let ini = write_cloudflare_ini()?;
            out.push("--dns-cloudflare".into());
            out.push("--dns-cloudflare-credentials".into());
            out.push(ini.display().to_string());
        } else if !Path::new(&site.docroot).is_dir() {
            return Err(format!(
                "Docroot `{}` missing; cannot use webroot. Configure Cloudflare DNS-01 or create the docroot.",
                site.docroot
            ));
        } else {
            out.push("--webroot".into());
            out.push("-w".into());
            out.push(site.docroot.clone());
        }
        for n in &names {
            out.push("-d".into());
            out.push(n.clone());
        }
        Ok(out)
    };
    let run_with_auth = |auth_dns: bool| -> Result<String, String> {
        let argv = build_args(auth_dns)?;
        let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
        run_certbot(&refs)
    };
    let mut auth_was_dns = use_dns;
    let mut certbot_result = run_with_auth(use_dns);
    if certbot_result.is_err() {
        let err = certbot_result.as_ref().err().cloned().unwrap_or_default();
        if err.to_ascii_lowercase().contains("live directory exists") {
            let _ = crate::panel_ops_ssl_le_lineage::heal_broken_renewal_configs(&domain);
            certbot_result = run_with_auth(auth_was_dns);
        }
    }
    if certbot_result.is_err() && !use_dns && dns_ready {
        let err = certbot_result.as_ref().err().cloned().unwrap_or_default();
        if proxied || acme_error_suggests_dns_retry(&err) {
            let retry = run_with_auth(true);
            if retry.is_ok() {
                auth_was_dns = true;
                certbot_result = retry;
            }
        }
    }
    let used_dns = auth_was_dns;
    match certbot_result {
        Ok(_) => {
            let _ = crate::panel_ops_ssl_acme_vhost::heal_site_acme_vhost(site);
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|v| v.as_secs())
                .unwrap_or(0);
            for n in &names {
                if n.starts_with("*.") {
                    continue;
                }
                if let Ok(mut s) = load_site(n) {
                    s.ssl.last_issue_unix = now;
                    s.ssl.last_origin_retry_unix = now;
                    s.ssl.last_error.clear();
                    if n != &domain {
                        s.ssl.shared_cert_owner = Some(domain.clone());
                    } else {
                        s.ssl.shared_cert_owner = None;
                    }
                    let _ = persist_ssl_ok(n, s.ssl);
                }
            }
            if let Ok(mut owner) = load_site(&domain) {
                owner.ssl.last_issue_unix = now;
                owner.ssl.last_origin_retry_unix = now;
                owner.ssl.last_error.clear();
                let _ = persist_ssl_ok(&domain, owner.ssl);
            }
            let method = if used_dns { "DNS-01" } else { "HTTP-01" };
            let coverage_label = if force_http01 {
                "SAN"
            } else {
                coverage.label()
            };
            let origin = if cloudflare_configured() && site.ssl.install_origin_cert {
                " Origin cert kept for Cloudflare proxy when enabled."
            } else {
                ""
            };
            Ok(format!(
                "{} {} certificate issued for {} via {method}.{origin}",
                if server_kind == "zerossl" {
                    "ZeroSSL"
                } else {
                    "Let's Encrypt"
                },
                coverage_label,
                names.join(", ")
            ))
        }
        Err(e) => {
            let _ = persist_ssl_error(&domain, &e);
            Err(e)
        }
    }
}

fn issue_cloudflare_ca(site: &SiteRecord) -> Result<String, String> {
    let domain = site.domain.clone();
    if !cloudflare_configured() {
        return Err("Cloudflare CA requires an API token under Cloudflare DNS API Settings".into());
    }
    let settings = crate::panel_ops_cloudflare::load_cloudflare();
    if settings.api_token.trim().is_empty() {
        return Err("Cloudflare API token is empty".into());
    }
    if cloudflare_dns_plugin_available() {
        let msg = issue_acme_inner(site, "letsencrypt", false)?;
        return Ok(format!(
            "Cloudflare CA path: installed origin-compatible cert via ACME. {msg} Note: dedicated Origin CA API issuance can be added when CSR upload is wired."
        ));
    }
    match issue_acme_inner(site, "letsencrypt", true) {
        Ok(msg) => Ok(format!(
            "Cloudflare CA path: installed origin-compatible cert via HTTP-01. {msg}"
        )),
        Err(e) => {
            let err = format!(
                "Cloudflare CA: HTTP-01 origin issue failed ({e}). Install certbot-dns-cloudflare for DNS-01, or upload an Origin CA cert as Custom SSL."
            );
            let _ = persist_ssl_error(&domain, &err);
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::http01_names;
    use crate::sites::SiteRecord;

    fn site(domain: &str) -> SiteRecord {
        SiteRecord {
            schema_version: 5,
            domain: domain.into(),
            owner: "Admin".into(),
            docroot: "/tmp/public_html".into(),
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
    fn http01_strips_wildcard_names() {
        crate::account::with_test_data_dir(|| {
            let names = http01_names(&site("example.com"));
            assert!(names.iter().all(|n| !n.starts_with("*.")), "{names:?}");
            assert!(names.iter().any(|n| n == "example.com"), "{names:?}");
        });
    }
}
