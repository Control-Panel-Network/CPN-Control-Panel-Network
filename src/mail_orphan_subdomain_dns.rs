//! Bulk cleanup of orphan `mail.<sub>` DNS for sub-domains with no mailboxes.
//!
//! Safe to run on light email heal and tip-upgrade: skips apex sites, skips any FQDN
//! that still has panel mailboxes, and reuses `disable_mail_support` for idempotent
//! DNS removal (Host mail and Cloudflare Email Routing modes).

use crate::mail_accounts::list_accounts;
use crate::site_mail_support::disable_mail_support;
use crate::sites::{SiteRecord, list_sites, resolve_parent_domain};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrphanMailDnsSkipReason {
    ApexSite,
    HasMailboxes,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrphanSubdomainMailDnsReport {
    pub scanned: usize,
    pub cleaned: usize,
    pub skipped_apex: usize,
    pub skipped_mailboxes: usize,
    pub errors: usize,
    pub dry_run: bool,
    pub notes: Vec<String>,
}

impl OrphanSubdomainMailDnsReport {
    pub fn summary_line(&self) -> String {
        format!(
            "orphan sub-domain mail DNS: scanned={} cleaned={} skipped_apex={} skipped_mailboxes={} errors={} dry_run={}",
            self.scanned,
            self.cleaned,
            self.skipped_apex,
            self.skipped_mailboxes,
            self.errors,
            self.dry_run
        )
    }
}

/// Domains that still have at least one non-deleted mailbox in the panel registry.
pub fn domains_with_panel_mailboxes() -> HashSet<String> {
    let mut out = HashSet::new();
    for account in list_accounts() {
        if account.is_deleted() {
            continue;
        }
        let domain = account.domain.trim().to_ascii_lowercase();
        if !domain.is_empty() {
            out.insert(domain.clone());
        }
        if let Some((_local, dom)) = account.address.rsplit_once('@') {
            let dom = dom.trim().to_ascii_lowercase();
            if !dom.is_empty() {
                out.insert(dom);
            }
        }
    }
    out
}

pub fn site_has_panel_mailboxes(domain: &str, mailbox_domains: &HashSet<String>) -> bool {
    let domain = domain.trim().to_ascii_lowercase();
    mailbox_domains.contains(&domain)
}

/// Whether this registered site is eligible for orphan mail DNS cleanup.
pub fn orphan_subdomain_mail_dns_candidate(
    site: &SiteRecord,
    mailbox_domains: &HashSet<String>,
) -> Result<(), OrphanMailDnsSkipReason> {
    match resolve_parent_domain(&site.domain) {
        Ok(None) => return Err(OrphanMailDnsSkipReason::ApexSite),
        Err(_) => return Err(OrphanMailDnsSkipReason::ApexSite),
        Ok(Some(_parent)) => {}
    }
    if site_has_panel_mailboxes(&site.domain, mailbox_domains) {
        return Err(OrphanMailDnsSkipReason::HasMailboxes);
    }
    Ok(())
}

/// Scan site inventory and disable mail support (plus CPN-managed DNS cleanup) for
/// orphan sub-domains. Idempotent when mail support is already off.
pub fn cleanup_orphan_subdomain_mail_dns(dry_run: bool) -> OrphanSubdomainMailDnsReport {
    let mut report = OrphanSubdomainMailDnsReport {
        dry_run,
        ..OrphanSubdomainMailDnsReport::default()
    };
    let sites = match list_sites() {
        Ok(s) => s,
        Err(e) => {
            report.errors += 1;
            report.notes.push(format!("list sites failed: {e}"));
            return report;
        }
    };
    let mailbox_domains = domains_with_panel_mailboxes();
    for site in sites {
        if !site.enabled {
            continue;
        }
        report.scanned += 1;
        match orphan_subdomain_mail_dns_candidate(&site, &mailbox_domains) {
            Err(OrphanMailDnsSkipReason::ApexSite) => {
                report.skipped_apex += 1;
            }
            Err(OrphanMailDnsSkipReason::HasMailboxes) => {
                report.skipped_mailboxes += 1;
            }
            Ok(()) => {
                if dry_run {
                    report.cleaned += 1;
                    report.notes.push(format!(
                        "dry-run: would disable mail support and remove mail DNS for `{}`",
                        site.domain
                    ));
                    continue;
                }
                match disable_mail_support(&site.domain) {
                    Ok(msg) => {
                        report.cleaned += 1;
                        report
                            .notes
                            .push(format!("cleaned `{}`: {}", site.domain, msg));
                    }
                    Err(e) => {
                        report.errors += 1;
                        report
                            .notes
                            .push(format!("cleanup failed for `{}`: {e}", site.domain));
                    }
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;
    use crate::mail_accounts::{MailAccount, MailAccountsFile, MailSmtpMode};
    use crate::sites::{create_site, load_site};
    use crate::smtp_settings::SmtpTlsMode;
    use std::fs;

    fn write_mail_account(domain: &str, address: &str) {
        let path = crate::account::data_dir().join("mail-accounts.json");
        let file = MailAccountsFile {
            schema_version: 2,
            accounts: vec![MailAccount {
                id: "t1".into(),
                address: address.into(),
                domain: domain.into(),
                enabled: true,
                smtp_mode: MailSmtpMode::External,
                smtp_host: "smtp.example.com".into(),
                smtp_port: 587,
                smtp_tls: SmtpTlsMode::Starttls,
                smtp_username: String::new(),
                smtp_password: String::new(),
                mailbox_password: String::new(),
                created_at_unix: 1,
                updated_at_unix: 1,
                deleted_at_unix: None,
            }],
        };
        let raw = serde_json::to_string_pretty(&file).unwrap();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(path, raw).unwrap();
    }

    #[test]
    fn apex_site_skipped_for_orphan_cleanup() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            let site = load_site("example.com").unwrap();
            let mailbox_domains = domains_with_panel_mailboxes();
            assert!(matches!(
                orphan_subdomain_mail_dns_candidate(&site, &mailbox_domains),
                Err(OrphanMailDnsSkipReason::ApexSite)
            ));
            let report = cleanup_orphan_subdomain_mail_dns(true);
            assert_eq!(report.skipped_apex, 1);
            assert_eq!(report.cleaned, 0);
        });
    }

    #[test]
    fn subdomain_with_mailbox_skipped() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            let sub = create_site("blog.example.com", "admin", None, None, None).unwrap();
            write_mail_account("blog.example.com", "user@blog.example.com");
            let mailbox_domains = domains_with_panel_mailboxes();
            assert!(matches!(
                orphan_subdomain_mail_dns_candidate(&sub, &mailbox_domains),
                Err(OrphanMailDnsSkipReason::HasMailboxes)
            ));
            let report = cleanup_orphan_subdomain_mail_dns(true);
            assert_eq!(report.skipped_mailboxes, 1);
            assert_eq!(report.cleaned, 0);
        });
    }

    #[test]
    fn empty_subdomain_candidate_cleaned_dry_run() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            let sub = create_site("blog.example.com", "admin", None, None, None).unwrap();
            assert!(!sub.mail_support);
            let mailbox_domains = domains_with_panel_mailboxes();
            assert!(orphan_subdomain_mail_dns_candidate(&sub, &mailbox_domains).is_ok());
            // Flip mail on (legacy orphan) without mailboxes.
            let _ = crate::site_mail_support::enable_mail_support(
                "blog.example.com",
                Some(crate::sites::MailDnsMode::Host),
            );
            assert!(load_site("blog.example.com").unwrap().mail_support);
            let report = cleanup_orphan_subdomain_mail_dns(true);
            assert_eq!(report.cleaned, 1);
            assert!(load_site("blog.example.com").unwrap().mail_support);
        });
    }

    #[test]
    fn empty_subdomain_apply_clears_mail_support() {
        with_test_data_dir(|| {
            create_site("example.com", "admin", None, None, None).unwrap();
            create_site("blog.example.com", "admin", None, None, None).unwrap();
            let _ = crate::site_mail_support::enable_mail_support(
                "blog.example.com",
                Some(crate::sites::MailDnsMode::Host),
            );
            let report = cleanup_orphan_subdomain_mail_dns(false);
            assert_eq!(report.cleaned, 1);
            assert!(!load_site("blog.example.com").unwrap().mail_support);
        });
    }
}
