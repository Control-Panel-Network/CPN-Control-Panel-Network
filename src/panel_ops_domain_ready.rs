//! After website create: Cloudflare site DNS, DKIM store, mail DNS (SPF/DKIM/DMARC), optional auto SSL.

#![cfg_attr(test, allow(unused_imports))]

use crate::panel_ops_certbot_install::ensure_certbot_on_path;
use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_dkim_keys::ensure_dkim_for_domain;
use crate::panel_ops_mail_onboarding::{MailMode, load_mail_onboarding};
use crate::panel_ops_site_dns::ensure_site_cloudflare_dns;
use crate::panel_ops_ssl_issue::issue_or_renew;
use crate::panel_ops_ssl_provider::{SslCoverageMode, SslProvider};
use crate::sites::{SiteModify, load_site, modify_site, normalize_domain};

#[derive(Debug, Clone, Default)]
pub struct DomainReadyReport {
    pub domain: String,
    pub steps: Vec<String>,
    pub warnings: Vec<String>,
}

impl DomainReadyReport {
    pub fn summary(&self) -> String {
        let mut parts = self.steps.clone();
        parts.extend(self.warnings.iter().map(|w| format!("warn: {w}")));
        if parts.is_empty() {
            format!("Domain `{}` ready (no extra steps).", self.domain)
        } else {
            format!("Domain `{}`: {}", self.domain, parts.join(" | "))
        }
    }
}

/// Best-effort provisioning after a site is created. Never rolls back the site registry.
pub fn after_site_created(domain_raw: &str) -> DomainReadyReport {
    let mut report = DomainReadyReport::default();
    let domain = match normalize_domain(domain_raw) {
        Ok(d) => d,
        Err(e) => {
            report.warnings.push(e);
            return report;
        }
    };
    report.domain = domain.clone();

    // Unit tests skip live Cloudflare, DKIM, and auto-SSL (timeouts and temp-dir races).
    #[cfg(not(test))]
    {
        // Website hostname A (+ www CNAME) when Cloudflare is connected. Independent of mail mode.
        match ensure_site_cloudflare_dns(&domain) {
            Ok(msg) => report.steps.push(msg),
            Err(e) => report.warnings.push(format!("Cloudflare site DNS: {e}")),
        }

        let onboarding = load_mail_onboarding();
        let without_mail = onboarding.without_mail_domain || onboarding.skip_rdns;
        let site_mail_on = load_site(&domain).map(|s| s.mail_support).unwrap_or(true);
        let mail_dns_mode = load_site(&domain)
            .map(|s| s.mail_dns_mode)
            .unwrap_or_default();
        if !site_mail_on {
            report.steps.push(
                "Mail support off for this site: skipped mail DNS, OpenDKIM, and default info@."
                    .into(),
            );
        } else if onboarding.mail_mode == MailMode::Local && !without_mail {
            match crate::site_mail_support::sync_mail_dns_for_site(&domain, mail_dns_mode) {
                Ok(msg) => report.steps.push(msg),
                Err(e) => report.warnings.push(format!("Mail DNS: {e}")),
            }
            if matches!(mail_dns_mode, crate::sites::MailDnsMode::Host) {
                match ensure_dkim_for_domain(&domain) {
                    Ok(msg) => report.steps.push(msg),
                    Err(e) => report.warnings.push(format!("DKIM: {e}")),
                }
                match crate::panel_ops_opendkim::ensure_opendkim_for_domain(&domain) {
                    Ok(msg) => report.steps.push(msg),
                    Err(e) => report.warnings.push(format!("OpenDKIM: {e}")),
                }
                match crate::panel_ops_mail_default_mailbox::ensure_default_info_mailbox(&domain) {
                    Ok(r) => report.steps.push(r.summary()),
                    Err(e) => report.warnings.push(format!("Default info@ mailbox: {e}")),
                }
            } else {
                report.steps.push(
                    "Cloudflare Email Routing mode: skipped local OpenDKIM and default info@ mailbox."
                        .into(),
                );
            }
        } else if onboarding.mail_mode == MailMode::External {
            report.steps.push(
            "External mail mode: skipped local SPF/DKIM/DMARC auto-DNS (configure at your provider)."
                .into(),
        );
        } else if without_mail {
            report.steps.push(
                "Install without a mail domain: skipped mail DNS and default info@ mailbox.".into(),
            );
        }

        let site = match load_site(&domain) {
            Ok(s) => s,
            Err(e) => {
                report.warnings.push(format!("SSL skipped: {e}"));
                return report;
            }
        };
        if site.ssl.provider.supports_auto_issue() {
            if matches!(site.ssl.coverage_mode, SslCoverageMode::Wildcard)
                && !cloudflare_configured()
            {
                let mut ssl = site.ssl.clone();
                ssl.coverage_mode = SslCoverageMode::San;
                ssl.include_subdomains_on_cert = false;
                if modify_site(
                    &domain,
                    SiteModify {
                        ssl: Some(ssl),
                        ..SiteModify::default()
                    },
                )
                .is_ok()
                {
                    report.steps.push(
                        "Cloudflare DNS not configured: using SAN coverage for HTTP-01 auto SSL."
                            .into(),
                    );
                }
            }
            match ensure_certbot_on_path() {
                Ok(msg) => report.steps.push(msg),
                Err(e) => report.warnings.push(format!("certbot: {e}")),
            }
            if let Ok(site_row) = load_site(&domain) {
                match crate::panel_ops_ssl_acme_vhost::heal_site_acme_vhost(&site_row) {
                    Ok(msg) if msg.contains("healed") => report.steps.push(msg),
                    Ok(_) => {}
                    Err(e) => report.warnings.push(format!("ACME vhost heal: {e}")),
                }
            }
            match issue_or_renew(&domain) {
                Ok(msg) => report.steps.push(msg),
                Err(e) => report.warnings.push(format!(
                    "Auto SSL ({}) deferred: {e}",
                    site.ssl.provider.label()
                )),
            }
        } else if matches!(site.ssl.provider, SslProvider::None | SslProvider::Custom) {
            report.steps.push(format!(
                "SSL provider is {}; skipped auto-issue.",
                site.ssl.provider.label()
            ));
        }
    }

    report
}
