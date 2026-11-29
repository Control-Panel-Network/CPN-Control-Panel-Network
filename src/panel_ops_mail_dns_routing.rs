//! Cloudflare Email Routing DNS sync (MX/SPF/DKIM) when mail mode is Routing.

use crate::panel_ops_cloudflare::cloudflare_configured;
use crate::panel_ops_cloudflare_api::{
    create_dns_record, curl_json, delete_dns_record, list_dns_records, resolve_zone_id,
    update_dns_record,
};
use crate::panel_ops_email_auth::DnsRecordPlan;
use crate::sites::normalize_domain;
use serde_json::Value;

const CF_API: &str = "https://api.cloudflare.com/client/v4";

/// Standard Cloudflare Email Routing MX targets (DNS-only sync fallback).
pub fn cloudflare_email_routing_mx_targets() -> &'static [(u16, &'static str)] {
    &[
        (49, "route1.mx.cloudflare.net"),
        (84, "route2.mx.cloudflare.net"),
        (90, "route3.mx.cloudflare.net"),
    ]
}

pub fn cloudflare_email_routing_spf() -> &'static str {
    "v=spf1 include:_spf.mx.cloudflare.net ~all"
}

/// Soft-detect Email Routing settings API for a zone.
pub fn email_routing_api_available(domain: &str) -> bool {
    if !cloudflare_configured() {
        return false;
    }
    let Ok(zone_id) = resolve_zone_id(domain) else {
        return false;
    };
    let url = format!("{CF_API}/zones/{zone_id}/email/routing");
    curl_json("GET", &url, None).is_ok()
}

fn routing_dns_from_api(domain: &str) -> Result<Vec<DnsRecordPlan>, String> {
    let zone_id = resolve_zone_id(domain)?;
    let url = format!("{CF_API}/zones/{zone_id}/email/routing/dns");
    let result = curl_json("GET", &url, None)?;
    let mut plans = Vec::new();
    let records = result
        .as_array()
        .cloned()
        .or_else(|| {
            result
                .get("records")
                .and_then(|v| v.as_array())
                .cloned()
        })
        .or_else(|| {
            result
                .get("result")
                .and_then(|v| v.as_array())
                .cloned()
        })
        .unwrap_or_default();
    for item in records {
        if let Some(plan) = plan_from_cf_routing_item(domain, &item) {
            plans.push(plan);
        }
    }
    if plans.is_empty() {
        return Err("Email Routing DNS API returned no records".into());
    }
    Ok(plans)
}

fn plan_from_cf_routing_item(domain: &str, item: &Value) -> Option<DnsRecordPlan> {
    let rtype = item
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_uppercase();
    if rtype.is_empty() {
        return None;
    }
    let name = item
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(domain)
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    let content = item
        .get("content")
        .or_else(|| item.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if content.is_empty() {
        return None;
    }
    let ttl = item
        .get("ttl")
        .and_then(|v| v.as_u64())
        .unwrap_or(3600)
        .clamp(1, 86400) as u32;
    Some(DnsRecordPlan {
        record_type: rtype,
        name,
        content,
        ttl,
        note: "Cloudflare Email Routing (API)".into(),
    })
}

/// Static MX + SPF plans when Routing DNS API is unavailable.
pub fn cloudflare_email_routing_fallback_plans(domain: &str) -> Vec<DnsRecordPlan> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let mut plans = Vec::new();
    for (priority, target) in cloudflare_email_routing_mx_targets() {
        plans.push(DnsRecordPlan {
            record_type: "MX".into(),
            name: domain.clone(),
            content: format!("{priority} {target}"),
            ttl: 3600,
            note: format!("Email Routing MX priority {priority}"),
        });
    }
    plans.push(DnsRecordPlan {
        record_type: "TXT".into(),
        name: domain.clone(),
        content: cloudflare_email_routing_spf().into(),
        ttl: 3600,
        note: "Email Routing SPF".into(),
    });
    plans
}

fn try_enable_routing_api(domain: &str) -> String {
    let Ok(zone_id) = resolve_zone_id(domain) else {
        return "Email Routing API: zone resolve failed.".into();
    };
    let enable_url = format!("{CF_API}/zones/{zone_id}/email/routing/enable");
    match curl_json("POST", &enable_url, Some("{}")) {
        Ok(_) => "Email Routing API enable accepted.".into(),
        Err(e) => format!(
            "Email Routing API enable soft-skipped ({e}). Activate once in the Cloudflare dashboard if needed."
        ),
    }
}

fn upsert_mx(domain: &str, name: &str, target: &str, priority: u16, ttl: u32) -> String {
    let existing = list_dns_records(domain).unwrap_or_default();
    let target_l = target.trim().trim_end_matches('.').to_ascii_lowercase();
    let name_l = name.trim().trim_end_matches('.').to_ascii_lowercase();
    if let Some(rec) = existing.iter().find(|r| {
        r.record_type.eq_ignore_ascii_case("MX")
            && r.name.trim_end_matches('.').eq_ignore_ascii_case(&name_l)
            && r.content
                .trim()
                .trim_end_matches('.')
                .eq_ignore_ascii_case(&target_l)
    }) {
        match update_dns_record(domain, &rec.id, name, target, ttl, Some(priority), false) {
            Ok(m) => m,
            Err(e) => format!("MX update note: {e}"),
        }
    } else {
        match create_dns_record(domain, "MX", name, target, ttl, Some(priority), false) {
            Ok(m) => m,
            Err(e) if e.to_ascii_lowercase().contains("already exists") => {
                format!("MX already present for {name} → {target}")
            }
            Err(e) => format!("MX create note: {e}"),
        }
    }
}

fn upsert_txt(domain: &str, name: &str, content: &str, ttl: u32) -> String {
    let existing = list_dns_records(domain).unwrap_or_default();
    let name_l = name.trim().trim_end_matches('.').to_ascii_lowercase();
    if let Some(rec) = existing.iter().find(|r| {
        r.record_type.eq_ignore_ascii_case("TXT")
            && r.name.trim_end_matches('.').eq_ignore_ascii_case(&name_l)
            && (r.content.contains("include:_spf.mx.cloudflare.net")
                || r.content.contains("v=DKIM1")
                || name_l.contains("_domainkey")
                || r.content == content)
    }) {
        // Only replace SPF/DKIM we manage for Routing; skip unrelated TXT.
        let is_spf = content.starts_with("v=spf1")
            && (rec.content.contains("v=spf1") || rec.content.is_empty());
        let is_dkim = name_l.contains("_domainkey");
        if is_spf || is_dkim {
            match update_dns_record(domain, &rec.id, name, content, ttl, None, false) {
                Ok(m) => m,
                Err(e) => format!("TXT update note: {e}"),
            }
        } else {
            format!("TXT left unchanged for {name}")
        }
    } else {
        match create_dns_record(domain, "TXT", name, content, ttl, None, false) {
            Ok(m) => m,
            Err(e) if e.to_ascii_lowercase().contains("already exists") => {
                format!("TXT already present for {name}")
            }
            Err(e) => format!("TXT create note: {e}"),
        }
    }
}

fn parse_mx_content(content: &str) -> (u16, String) {
    let content = content.trim();
    // Plans may encode "49 route1..." or just the hostname.
    let mut parts = content.split_whitespace();
    if let Some(first) = parts.next() {
        if let Ok(p) = first.parse::<u16>() {
            let host = parts.collect::<Vec<_>>().join(" ");
            if !host.is_empty() {
                return (p, host);
            }
        }
        return (10, content.to_string());
    }
    (10, content.to_string())
}

/// Publish Cloudflare Email Routing DNS; soft-enable via API when available.
pub fn provision_cloudflare_email_routing(domain_raw: &str) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    if !cloudflare_configured() {
        return Ok(
            "Cloudflare not configured; skipped Email Routing DNS sync.".into(),
        );
    }
    let api_note = try_enable_routing_api(&domain);
    let plans = match routing_dns_from_api(&domain) {
        Ok(p) => p,
        Err(_) => cloudflare_email_routing_fallback_plans(&domain),
    };
    let mut messages = vec![api_note];
    for plan in &plans {
        match plan.record_type.to_ascii_uppercase().as_str() {
            "MX" => {
                let (priority, target) = parse_mx_content(&plan.content);
                // Fallback plans embed priority in content; API plans may use separate field.
                let priority = if plan.content.chars().next().is_some_and(|c| c.is_ascii_digit())
                    && plan.content.contains(' ')
                {
                    priority
                } else {
                    cloudflare_email_routing_mx_targets()
                        .iter()
                        .find(|(_, h)| {
                            target
                                .trim_end_matches('.')
                                .eq_ignore_ascii_case(h.trim_end_matches('.'))
                        })
                        .map(|(p, _)| *p)
                        .unwrap_or(priority)
                };
                messages.push(upsert_mx(
                    &domain,
                    &plan.name,
                    target.trim_end_matches('.'),
                    priority,
                    plan.ttl,
                ));
            }
            "TXT" => messages.push(upsert_txt(&domain, &plan.name, &plan.content, plan.ttl)),
            other => messages.push(format!("skipped unsupported Routing record type {other}")),
        }
    }
    // Ensure SPF fallback exists even when API only returned MX/DKIM.
    if !plans.iter().any(|p| p.content.contains("_spf.mx.cloudflare.net")) {
        messages.push(upsert_txt(
            &domain,
            &domain,
            cloudflare_email_routing_spf(),
            3600,
        ));
    }
    if !email_routing_api_available(&domain) {
        messages.push(
            "Email Routing DNS synced from known MX/SPF templates; confirm Activate in Cloudflare if the dashboard still asks."
                .into(),
        );
    }
    Ok(format!(
        "Cloudflare Email Routing for `{domain}`: {}",
        messages.join("; ")
    ))
}

/// Remove CPN-managed Email Routing MX/SPF (and CF DKIM selector) when disabling.
pub fn remove_cloudflare_email_routing_dns(domain_raw: &str) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    if !cloudflare_configured() {
        return Ok("Cloudflare not configured; nothing to remove for Email Routing.".into());
    }
    let existing = list_dns_records(&domain)?;
    let mut removed = 0usize;
    for rec in existing {
        let name = rec.name.trim_end_matches('.').to_ascii_lowercase();
        let content = rec.content.trim().to_ascii_lowercase();
        let is_routing_mx = rec.record_type.eq_ignore_ascii_case("MX")
            && content.contains("mx.cloudflare.net")
            && (name == domain || name.ends_with(&format!(".{domain}")));
        let is_routing_spf = rec.record_type.eq_ignore_ascii_case("TXT")
            && name == domain
            && content.contains("include:_spf.mx.cloudflare.net");
        let is_cf_dkim = rec.record_type.eq_ignore_ascii_case("TXT")
            && name.starts_with("cf2024-1._domainkey.");
        if is_routing_mx || is_routing_spf || is_cf_dkim {
            match delete_dns_record(&domain, &rec.id) {
                Ok(_) => removed += 1,
                Err(_) => {}
            }
        }
    }
    Ok(format!(
        "Removed {removed} Cloudflare Email Routing DNS record(s) for `{domain}`."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_plans_match_onboarding_shape() {
        let plans = cloudflare_email_routing_fallback_plans("example.com");
        assert!(plans.iter().any(|p| {
            p.record_type == "MX" && p.content.contains("route1.mx.cloudflare.net")
        }));
        assert!(plans.iter().any(|p| {
            p.record_type == "MX" && p.content.contains("route3.mx.cloudflare.net")
        }));
        assert!(plans.iter().any(|p| {
            p.record_type == "TXT" && p.content.contains("include:_spf.mx.cloudflare.net")
        }));
    }

    #[test]
    fn parse_mx_with_embedded_priority() {
        let (p, host) = parse_mx_content("49 route1.mx.cloudflare.net");
        assert_eq!(p, 49);
        assert_eq!(host, "route1.mx.cloudflare.net");
    }
}
