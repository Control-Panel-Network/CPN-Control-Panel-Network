//! SPF / DKIM / DMARC DNS helpers for local zones and Cloudflare.

use crate::panel_host_info::host_sidebar_info;
use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_dkim_keys::{
    dkim_dns_name, ensure_dkim_for_domain, read_dkim_txt_value, selector,
};
use crate::panel_ops_dns::{read_zone, write_zone};
use crate::panel_ops_email_auth::{DnsRecordPlan, push_dns_plans_to_cloudflare};
use crate::sites::normalize_domain;

pub fn mail_auth_dns_plans(
    domain: &str,
    dkim_txt: &str,
    server_ip: Option<&str>,
) -> Vec<DnsRecordPlan> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    // Prefer a + mx, and add this host's public IPv4 when known (no invented includes).
    let spf = match server_ip
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "Unavailable")
    {
        Some(ip) => format!("v=spf1 a mx ip4:{ip} ~all"),
        None => "v=spf1 a mx ~all".to_string(),
    };
    let dmarc = format!("v=DMARC1; p=none; rua=mailto:dmarc@{domain}");
    let mut plans = vec![
        DnsRecordPlan {
            record_type: "TXT".into(),
            name: domain.clone(),
            content: spf,
            ttl: 3600,
            note: "SPF: allow this host A/MX (and ip4 when known) to send mail.".into(),
        },
        DnsRecordPlan {
            record_type: "TXT".into(),
            name: format!("{sel}._domainkey.{domain}", sel = selector()),
            content: dkim_txt.to_string(),
            ttl: 3600,
            note: "DKIM public key (selector default).".into(),
        },
        DnsRecordPlan {
            record_type: "TXT".into(),
            name: format!("_dmarc.{domain}"),
            content: dmarc,
            ttl: 3600,
            note: "DMARC policy (p=none starter; tighten later).".into(),
        },
        DnsRecordPlan {
            record_type: "MX".into(),
            name: domain.clone(),
            content: format!("mail.{domain}"),
            ttl: 3600,
            note: "MX to mail.<domain> (priority 10 when pushed to Cloudflare).".into(),
        },
    ];
    if let Some(ip) = server_ip
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "Unavailable")
    {
        plans.push(DnsRecordPlan {
            record_type: "A".into(),
            name: format!("mail.{domain}"),
            content: ip.to_string(),
            ttl: 3600,
            note: "A for mail host (local mail).".into(),
        });
        plans.push(DnsRecordPlan {
            record_type: "A".into(),
            name: domain.clone(),
            content: ip.to_string(),
            ttl: 3600,
            note: "A for apex (web + SPF a mechanism).".into(),
        });
    }
    plans
}

fn zone_line_for_plan(plan: &DnsRecordPlan) -> String {
    match plan.record_type.to_ascii_uppercase().as_str() {
        "MX" => format!(
            "{}. IN MX 10 {}\n",
            plan.name.trim_end_matches('.'),
            plan.content.trim_end_matches('.')
        ),
        "TXT" => {
            let escaped = plan.content.replace('\\', "\\\\").replace('"', "\\\"");
            format!(
                "{}. IN TXT \"{escaped}\"\n",
                plan.name.trim_end_matches('.')
            )
        }
        other => format!(
            "{}. IN {other} {}\n",
            plan.name.trim_end_matches('.'),
            plan.content
        ),
    }
}

fn upsert_lines(existing: &str, new_lines: &[String]) -> String {
    let mut kept: Vec<String> = existing
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    for line in new_lines {
        let name = line
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let rtype = line
            .split_whitespace()
            .find(|p| {
                matches!(
                    p.to_ascii_uppercase().as_str(),
                    "A" | "AAAA" | "CNAME" | "MX" | "TXT" | "NS"
                )
            })
            .unwrap_or("")
            .to_ascii_uppercase();
        kept.retain(|old| {
            let oname = old
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let otype = old
                .split_whitespace()
                .find(|p| {
                    matches!(
                        p.to_ascii_uppercase().as_str(),
                        "A" | "AAAA" | "CNAME" | "MX" | "TXT" | "NS"
                    )
                })
                .unwrap_or("")
                .to_ascii_uppercase();
            !(oname == name && otype == rtype)
        });
        kept.push(line.trim_end().to_string());
    }
    let mut out = kept.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn upsert_mail_dns_local(domain: &str) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    let _ = ensure_dkim_for_domain(&domain)?;
    let dkim_txt = read_dkim_txt_value(&domain)?;
    let ip = host_sidebar_info().ip;
    let ip_opt = if ip == "Unavailable" {
        None
    } else {
        Some(ip.as_str())
    };
    let plans = mail_auth_dns_plans(&domain, &dkim_txt, ip_opt);
    let lines: Vec<String> = plans.iter().map(zone_line_for_plan).collect();
    let existing = read_zone(&domain).unwrap_or_default();
    let merged = upsert_lines(&existing, &lines);
    write_zone(&domain, &merged)?;
    let _ = dkim_dns_name(&domain);
    Ok(format!(
        "Local DNS zone `{domain}` updated with SPF, DKIM, DMARC (and MX/A when IP known)."
    ))
}

/// Soft-skip message when Cloudflare credentials are missing (mail install must not hard-fail).
pub fn cloudflare_mail_dns_skip_message() -> &'static str {
    "Cloudflare not configured; skipped remote SPF/DKIM/DMARC push. Connect a token under Cloudflare DNS > API Settings (or paste records manually)."
}

pub fn upsert_mail_dns_cloudflare(domain: &str) -> Result<String, String> {
    let domain = normalize_domain(domain)?;
    if !cloudflare_configured() {
        return Ok(cloudflare_mail_dns_skip_message().into());
    }
    let _ = ensure_dkim_for_domain(&domain)?;
    let dkim_txt = read_dkim_txt_value(&domain)?;
    let ip = host_sidebar_info().ip;
    let ip_opt = if ip == "Unavailable" {
        None
    } else {
        Some(ip.as_str())
    };
    let mut plans = mail_auth_dns_plans(&domain, &dkim_txt, ip_opt);
    let mx_plans: Vec<DnsRecordPlan> = plans
        .iter()
        .filter(|p| p.record_type.eq_ignore_ascii_case("MX"))
        .cloned()
        .collect();
    plans.retain(|p| !p.record_type.eq_ignore_ascii_case("MX"));
    let mut messages = Vec::new();
    if !plans.is_empty() {
        messages.push(push_dns_plans_to_cloudflare(&domain, &plans)?);
    }
    for mx in mx_plans {
        match crate::panel_ops_cloudflare_api::create_dns_record(
            &domain,
            "MX",
            &mx.name,
            &mx.content,
            mx.ttl,
            Some(10),
            false,
        ) {
            Ok(m) => messages.push(m),
            Err(e) if e.to_ascii_lowercase().contains("already exists") => {
                messages.push(format!("MX already present for {}", mx.name));
            }
            Err(e) => messages.push(format!("MX push note: {e}")),
        }
    }
    Ok(format!(
        "Cloudflare mail DNS for `{domain}`: {}",
        messages.join("; ")
    ))
}

/// Local zone + Cloudflare TXT/MX upsert. Cloudflare failures are soft (returned as text).
pub fn provision_mail_dns(domain: &str) -> Result<String, String> {
    let local = upsert_mail_dns_local(domain)?;
    let cf = upsert_mail_dns_cloudflare(domain).unwrap_or_else(|e| format!("Cloudflare: {e}"));
    Ok(format!("{local} {cf}"))
}

fn normalize_dns_name(name: &str) -> String {
    name.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn mx_record_target_host(content: &str) -> String {
    let c = content.trim();
    let parts: Vec<&str> = c.split_whitespace().collect();
    let host = parts.last().copied().unwrap_or(c);
    host.trim_end_matches('.').to_ascii_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HostMailDnsRemovalMatch {
    MailA,
    MailAaaa,
    MxToMailHost,
    LegacyMxSelf,
    Spf,
    Dkim,
    Dmarc,
}

/// Match host-mail rows we remove on mail-off / orphan cleanup (includes legacy prior-panel shapes).
pub(crate) fn classify_host_mail_dns_removal(
    domain: &str,
    rtype: &str,
    name_raw: &str,
    content: &str,
) -> Option<HostMailDnsRemovalMatch> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let name = normalize_dns_name(name_raw);
    let rtype = rtype.trim().to_ascii_uppercase();
    let mail_host = format!("mail.{domain}");
    let dkim_name = format!("{sel}._domainkey.{domain}", sel = selector());
    let legacy_dkim_name = format!("_domainkey.{domain}");
    let dmarc_name = format!("_dmarc.{domain}");
    let content_l = content.trim().to_ascii_lowercase();

    if rtype == "A" && name == mail_host {
        return Some(HostMailDnsRemovalMatch::MailA);
    }
    if rtype == "AAAA" && name == mail_host {
        return Some(HostMailDnsRemovalMatch::MailAaaa);
    }
    if rtype == "MX" && name == domain {
        let target = mx_record_target_host(content);
        if target == mail_host {
            return Some(HostMailDnsRemovalMatch::MxToMailHost);
        }
        if target == domain {
            return Some(HostMailDnsRemovalMatch::LegacyMxSelf);
        }
    }
    if rtype == "TXT" && name == domain && content_l.starts_with("v=spf1") {
        return Some(HostMailDnsRemovalMatch::Spf);
    }
    if rtype == "TXT" && (name == dkim_name || name == legacy_dkim_name) {
        return Some(HostMailDnsRemovalMatch::Dkim);
    }
    if rtype == "TXT" && name == dmarc_name {
        return Some(HostMailDnsRemovalMatch::Dmarc);
    }
    None
}

/// Remove CPN-managed host-mail DNS (`mail.<domain>` A/AAAA, MX→mail, SPF/DKIM/DMARC we published).
/// Also drops legacy prior-panel shapes (AAAA on `mail.<domain>`, MX→apex self, `_domainkey.<domain>` TXT).
/// Does not delete unrelated Cloudflare records.
pub fn remove_cpn_managed_host_mail_dns(domain_raw: &str) -> Result<String, String> {
    use crate::panel_ops_cloudflare::cloudflare_configured;
    use crate::panel_ops_cloudflare_api::{delete_dns_record, list_dns_records};

    let domain = normalize_domain(domain_raw)?;
    if !cloudflare_configured() {
        return Ok("Cloudflare not configured; skipped remote host-mail DNS cleanup.".into());
    }
    let existing = list_dns_records(&domain)?;
    let mut removed = 0usize;
    for rec in existing {
        let should_remove = classify_host_mail_dns_removal(
            &domain,
            &rec.record_type,
            &rec.name,
            &rec.content,
        )
        .is_some();
        // Do not delete apex A (web). Only mail-specific rows.
        if should_remove && delete_dns_record(&domain, &rec.id).is_ok() {
            removed += 1;
        }
    }
    Ok(format!(
        "Removed {removed} CPN-managed host-mail DNS record(s) for `{domain}`."
    ))
}

/// Best-effort SPF/DKIM/DMARC for every known local-mail apex (Email Start / DKIM ensure).
/// Never hard-fails the caller: each domain error becomes a warning line.
pub fn provision_mail_dns_for_known_domains() -> String {
    use crate::panel_ops_mail_onboarding::{
        MailMode, load_mail_onboarding, mail_client_fallback_domains,
    };

    let onboarding = load_mail_onboarding();
    if onboarding.without_mail_domain || onboarding.skip_rdns {
        return "Install without a mail domain: skipped SPF/DKIM/DMARC DNS publish.".into();
    }
    if onboarding.mail_mode != MailMode::Local {
        return "External mail mode: skipped local SPF/DKIM/DMARC DNS publish.".into();
    }
    let domains = mail_client_fallback_domains();
    if domains.is_empty() {
        return "No mail apex domains yet; skipped SPF/DKIM/DMARC DNS publish.".into();
    }
    let mut parts = Vec::new();
    for domain in domains {
        match provision_mail_dns(&domain) {
            Ok(msg) => parts.push(msg),
            Err(e) => parts.push(format!("warn `{domain}`: {e}")),
        }
    }
    parts.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;

    #[test]
    fn plans_include_spf_dkim_dmarc() {
        let plans =
            mail_auth_dns_plans("example.com", "v=DKIM1; k=rsa; p=ABC", Some("203.0.113.10"));
        let spf = plans
            .iter()
            .find(|p| p.content.starts_with("v=spf1"))
            .expect("SPF");
        assert!(spf.content.contains("ip4:203.0.113.10"));
        assert!(spf.content.contains("a mx"));
        assert!(plans.iter().any(|p| p.name.contains("_domainkey")));
        assert!(plans.iter().any(|p| {
            p.name.starts_with("_dmarc")
                && p.content.contains("p=none")
                && p.content.contains("rua=")
        }));
        assert!(plans.iter().any(|p| p.record_type == "MX"));
    }

    #[test]
    fn plans_spf_without_ip_omits_ip4() {
        let plans = mail_auth_dns_plans("example.com", "v=DKIM1; k=rsa; p=ABC", None);
        let spf = plans
            .iter()
            .find(|p| p.content.starts_with("v=spf1"))
            .expect("SPF");
        assert_eq!(spf.content, "v=spf1 a mx ~all");
        assert!(!spf.content.contains("ip4:"));
    }

    #[test]
    fn upsert_local_zone_merges() {
        with_test_data_dir(|| {
            let merged = upsert_lines(
                "example.com. IN A 1.2.3.4\n",
                &["example.com. IN TXT \"v=spf1 a mx ~all\"\n".into()],
            );
            assert!(merged.contains("IN A"));
            assert!(merged.contains("v=spf1"));
        });
    }

    #[test]
    fn zone_line_escapes_txt() {
        let plan = DnsRecordPlan {
            record_type: "TXT".into(),
            name: "example.com".into(),
            content: r#"v=spf1 "quoted" ~all"#.into(),
            ttl: 3600,
            note: String::new(),
        };
        let line = zone_line_for_plan(&plan);
        assert!(line.contains(r#"\""#));
        assert!(line.contains("IN TXT"));
    }

    #[test]
    fn cloudflare_skip_message_mentions_settings() {
        let msg = cloudflare_mail_dns_skip_message();
        assert!(msg.contains("Cloudflare not configured"));
        assert!(msg.contains("API Settings"));
    }

    #[test]
    fn known_domains_respects_external_mail_mode() {
        with_test_data_dir(|| {
            use crate::panel_ops_mail_onboarding::{
                MailMode, MailOnboarding, save_mail_onboarding,
            };
            let mut cfg = MailOnboarding::default();
            cfg.mail_mode = MailMode::External;
            cfg.hostname = "mail.example.com".into();
            save_mail_onboarding(cfg).unwrap();
            let msg = provision_mail_dns_for_known_domains();
            assert!(msg.contains("External mail mode"));
        });
    }

    #[test]
    fn known_domains_publish_skips_mail_off_subdomain() {
        with_test_data_dir(|| {
            use crate::panel_ops_mail_onboarding::{
                MailMode, MailOnboarding, save_mail_onboarding,
            };
            use crate::sites::create_site;
            create_site("example.com", "admin", None, None, None).unwrap();
            create_site("blog.example.com", "admin", None, None, None).unwrap();
            let mut cfg = MailOnboarding::default();
            cfg.mail_mode = MailMode::Local;
            cfg.hostname = "mail.example.com".into();
            save_mail_onboarding(cfg).unwrap();
            let msg = provision_mail_dns_for_known_domains();
            assert!(
                msg.contains("example.com") || msg.contains("warn `example.com`"),
                "expected apex publish attempt in: {msg}"
            );
            assert!(
                !msg.contains("blog.example.com"),
                "mail-off sub-domain must not be published: {msg}"
            );
        });
    }

    #[test]
    fn host_mail_dns_removal_matches_aaaa_on_mail_host() {
        assert_eq!(
            classify_host_mail_dns_removal(
                "api.example.com",
                "AAAA",
                "mail.api.example.com.",
                "2606:4700::1"
            ),
            Some(HostMailDnsRemovalMatch::MailAaaa)
        );
    }

    #[test]
    fn host_mail_dns_removal_matches_legacy_self_mx() {
        assert_eq!(
            classify_host_mail_dns_removal(
                "api.example.com",
                "MX",
                "api.example.com",
                "10 api.example.com"
            ),
            Some(HostMailDnsRemovalMatch::LegacyMxSelf)
        );
        assert_eq!(
            classify_host_mail_dns_removal(
                "api.example.com",
                "MX",
                "api.example.com",
                "mail.api.example.com"
            ),
            Some(HostMailDnsRemovalMatch::MxToMailHost)
        );
    }

    #[test]
    fn host_mail_dns_removal_matches_legacy_dkim_txt_name() {
        assert_eq!(
            classify_host_mail_dns_removal(
                "api.example.com",
                "TXT",
                "_domainkey.api.example.com",
                "t=y; o=~;"
            ),
            Some(HostMailDnsRemovalMatch::Dkim)
        );
    }

    #[test]
    fn host_mail_dns_removal_skips_unrelated_web_a() {
        assert_eq!(
            classify_host_mail_dns_removal(
                "api.example.com",
                "A",
                "api.example.com",
                "203.0.113.1"
            ),
            None
        );
    }
}
