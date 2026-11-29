//! Per-site mail support toggle: DNS provision/cleanup for host mail and CF Routing.

use crate::backups::is_subdomain_site;
use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_mail_dns::{
    provision_mail_dns, remove_cpn_managed_host_mail_dns, upsert_mail_dns_cloudflare,
};
use crate::panel_ops_mail_dns_routing::{
    provision_cloudflare_email_routing, remove_cloudflare_email_routing_dns,
};
use crate::sites::{MailDnsMode, SiteModify, load_site, modify_site, normalize_domain};

/// True when this site should receive mail DNS / default mailbox provisioning.
pub fn site_mail_enabled(domain: &str) -> bool {
    load_site(domain)
        .map(|s| s.mail_support)
        .unwrap_or(true)
}

/// Enable mail support and sync DNS for the chosen mode (idempotent).
pub fn enable_mail_support(
    domain_raw: &str,
    mode: Option<MailDnsMode>,
) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let existing = load_site(&domain)?;
    let mode = mode.unwrap_or(existing.mail_dns_mode);
    let site = modify_site(
        &domain,
        SiteModify {
            mail_support: Some(true),
            mail_dns_mode: Some(mode),
            ..SiteModify::default()
        },
    )?;
    let dns = sync_mail_dns_for_site(&site.domain, site.mail_dns_mode)?;
    let dkim = if matches!(site.mail_dns_mode, MailDnsMode::Host) {
        crate::panel_ops_opendkim::ensure_opendkim_for_domain(&site.domain)
            .unwrap_or_else(|e| format!("OpenDKIM note: {e}"))
    } else {
        "OpenDKIM skipped (Cloudflare Email Routing mode).".into()
    };
    Ok(format!(
        "Mail support enabled for `{}` ({}) · {dns} · {dkim}",
        site.domain,
        site.mail_dns_mode.label()
    ))
}

/// Ensure mail support is on before creating a mailbox (sub-domains included).
pub fn ensure_mail_support_for_mailbox_domain(domain_raw: &str) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let site = match load_site(&domain) {
        Ok(s) => s,
        Err(_) => {
            // Mailbox domain may not be a registered site (alias-only); soft-skip.
            return Ok(format!(
                "No site registry row for `{domain}`; skipped mail-support ensure."
            ));
        }
    };
    if site.mail_support {
        // Refresh DNS so missing mail.<domain> records are healed.
        let dns = sync_mail_dns_for_site(&site.domain, site.mail_dns_mode)
            .unwrap_or_else(|e| format!("DNS note: {e}"));
        return Ok(format!(
            "Mail support already on for `{}` · {dns}",
            site.domain
        ));
    }
    enable_mail_support(&domain, Some(site.mail_dns_mode))
}

/// Disable mail support; remove CPN-managed mail DNS when safe.
pub fn disable_mail_support(domain_raw: &str) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let site = load_site(&domain)?;
    let cleanup = match site.mail_dns_mode {
        MailDnsMode::Host => remove_cpn_managed_host_mail_dns(&domain)
            .unwrap_or_else(|e| format!("Host mail DNS cleanup note: {e}")),
        MailDnsMode::CloudflareEmailRouting => remove_cloudflare_email_routing_dns(&domain)
            .unwrap_or_else(|e| format!("Email Routing DNS cleanup note: {e}")),
    };
    modify_site(
        &domain,
        SiteModify {
            mail_support: Some(false),
            ..SiteModify::default()
        },
    )?;
    Ok(format!(
        "Mail support disabled for `{domain}`. {cleanup}"
    ))
}

/// Apply mail DNS mode change while mail support stays on.
pub fn set_mail_dns_mode(domain_raw: &str, mode: MailDnsMode) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let site = load_site(&domain)?;
    if !site.mail_support {
        return enable_mail_support(&domain, Some(mode));
    }
    if site.mail_dns_mode == mode {
        let dns = sync_mail_dns_for_site(&domain, mode)?;
        return Ok(format!(
            "Mail DNS mode already {} for `{domain}` · {dns}",
            mode.label()
        ));
    }
    // Remove prior mode records before publishing the new plan.
    let cleanup = match site.mail_dns_mode {
        MailDnsMode::Host => remove_cpn_managed_host_mail_dns(&domain)
            .unwrap_or_else(|e| format!("Host cleanup: {e}")),
        MailDnsMode::CloudflareEmailRouting => remove_cloudflare_email_routing_dns(&domain)
            .unwrap_or_else(|e| format!("Routing cleanup: {e}")),
    };
    modify_site(
        &domain,
        SiteModify {
            mail_dns_mode: Some(mode),
            ..SiteModify::default()
        },
    )?;
    let dns = sync_mail_dns_for_site(&domain, mode)?;
    Ok(format!(
        "Mail DNS mode set to {} for `{domain}`. {cleanup} · {dns}",
        mode.label()
    ))
}

pub fn sync_mail_dns_for_site(domain: &str, mode: MailDnsMode) -> Result<String, String> {
    match mode {
        MailDnsMode::Host => provision_mail_dns(domain),
        MailDnsMode::CloudflareEmailRouting => {
            if !cloudflare_configured() {
                return Ok(
                    "Cloudflare not connected; skipped Email Routing DNS sync (Local DNS mode)."
                        .into(),
                );
            }
            provision_cloudflare_email_routing(domain)
        }
    }
}

/// Soft helper used by create/settings forms.
pub fn apply_mail_support_form(
    domain_raw: &str,
    enable: bool,
    mode_raw: &str,
) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let mode = MailDnsMode::parse(mode_raw);
    if enable {
        let site = load_site(&domain)?;
        if site.mail_support {
            set_mail_dns_mode(&domain, mode)
        } else {
            enable_mail_support(&domain, Some(mode))
        }
    } else {
        let _ = is_subdomain_site(&domain);
        disable_mail_support(&domain)
    }
}

/// Cloudflare-only refresh of host mail DNS (used after enable).
#[allow(dead_code)]
pub fn refresh_host_mail_cloudflare(domain: &str) -> Result<String, String> {
    upsert_mail_dns_cloudflare(domain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;
    use crate::sites::create_site;

    #[test]
    fn new_subdomain_defaults_mail_off() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            let sub = create_site("blog.example.com", "admin", None, None, None).unwrap();
            assert!(!sub.mail_support);
            assert!(load_site("example.com").unwrap().mail_support);
        });
    }

    #[test]
    fn enable_mail_sets_flag() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            let sub = create_site("blog.example.com", "admin", None, None, None).unwrap();
            assert!(!sub.mail_support);
            let _ = enable_mail_support("blog.example.com", Some(MailDnsMode::Host));
            assert!(load_site("blog.example.com").unwrap().mail_support);
        });
    }
}
