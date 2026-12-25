//! Dovecot default TLS lines vs SNI `local_name` blocks.
//! Heal must not flatten mail-hostname certificates into the apex default.

pub(crate) fn dovecot_has_top_level_ssl(raw: &str) -> bool {
    let mut local_depth = 0i32;
    for line in raw.lines() {
        let t = line.trim_start();
        if local_depth == 0 && t.starts_with("local_name ") && t.contains('{') {
            local_depth += brace_delta(t);
            if local_depth < 0 {
                local_depth = 0;
            }
            continue;
        }
        if local_depth > 0 {
            local_depth += brace_delta(t);
            if local_depth < 0 {
                local_depth = 0;
            }
            continue;
        }
        if is_ssl_cert_line(t) || is_ssl_key_line(t) {
            return true;
        }
    }
    false
}

fn is_ssl_cert_line(trimmed: &str) -> bool {
    trimmed.starts_with("ssl_cert ") || trimmed.starts_with("ssl_cert=")
}

fn is_ssl_key_line(trimmed: &str) -> bool {
    trimmed.starts_with("ssl_key ") || trimmed.starts_with("ssl_key=")
}

fn local_name_opens(trimmed: &str) -> bool {
    trimmed.starts_with("local_name ") && trimmed.contains('{')
}

/// Rewrite only top-level default `ssl_cert` / `ssl_key` lines.
/// Lines inside `local_name { ... }` stay on their SNI certificate.
pub(crate) fn rewrite_dovecot_default_ssl(
    raw: &str,
    cert_s: &str,
    key_s: &str,
    append_if_missing: bool,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut local_depth = 0i32;
    let mut saw_cert = false;
    let mut saw_key = false;
    for line in raw.lines() {
        let trimmed = line.trim_start();
        if local_depth == 0 && local_name_opens(trimmed) {
            local_depth += brace_delta(trimmed);
            if local_depth < 0 {
                local_depth = 0;
            }
            lines.push(line.to_string());
            continue;
        }
        if local_depth > 0 {
            local_depth += brace_delta(trimmed);
            if local_depth < 0 {
                local_depth = 0;
            }
            lines.push(line.to_string());
            continue;
        }
        if is_ssl_cert_line(trimmed) {
            lines.push(format!("ssl_cert = <{cert_s}"));
            saw_cert = true;
        } else if is_ssl_key_line(trimmed) {
            lines.push(format!("ssl_key = <{key_s}"));
            saw_key = true;
        } else {
            lines.push(line.to_string());
        }
    }
    if append_if_missing || saw_cert || saw_key {
        if !saw_cert {
            lines.push(format!("ssl_cert = <{cert_s}"));
        }
        if !saw_key {
            lines.push(format!("ssl_key = <{key_s}"));
        }
    }
    let mut body = lines.join("\n");
    if raw.ends_with('\n') || !body.is_empty() {
        body.push('\n');
    }
    body
}

fn brace_delta(trimmed: &str) -> i32 {
    let open = trimmed.chars().filter(|c| *c == '{').count() as i32;
    let close = trimmed.chars().filter(|c| *c == '}').count() as i32;
    open - close
}

pub(crate) fn local_name_block(hostname: &str, cert_s: &str, key_s: &str) -> String {
    format!("local_name {hostname} {{\n  ssl_cert = <{cert_s}\n  ssl_key = <{key_s}\n}}\n")
}

fn local_name_header_matches(trimmed: &str, hostname: &str) -> bool {
    let prefix = format!("local_name {hostname}");
    trimmed == prefix
        || trimmed.starts_with(&format!("{prefix} "))
        || trimmed.starts_with(&format!("{prefix}{{"))
}

/// Insert or replace the `local_name` block for `hostname` with the given cert.
pub(crate) fn upsert_local_name_block(
    raw: &str,
    hostname: &str,
    cert_s: &str,
    key_s: &str,
) -> String {
    let block = local_name_block(hostname, cert_s, key_s);
    let lines: Vec<&str> = raw.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut replaced = false;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if local_name_header_matches(trimmed, hostname) {
            replaced = true;
            let mut depth = brace_delta(trimmed);
            i += 1;
            while i < lines.len() && depth > 0 {
                depth += brace_delta(lines[i].trim_start());
                i += 1;
            }
            for block_line in block.trim_end_matches('\n').lines() {
                out.push(block_line.to_string());
            }
            continue;
        }
        out.push(lines[i].to_string());
        i += 1;
    }
    if !replaced {
        if !out.is_empty() && !out.last().map(|s| s.is_empty()).unwrap_or(true) {
            out.push(String::new());
        }
        out.push("# Managed by CPN: SNI certificate for the advertised mail hostname.".into());
        for block_line in block.trim_end_matches('\n').lines() {
            out.push(block_line.to_string());
        }
    }
    let mut body = out.join("\n");
    if !body.ends_with('\n') {
        body.push('\n');
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ssl_rewrite_keeps_mail_hostname_sni_cert() {
        let raw = "\
ssl_cert = </etc/letsencrypt/live/example.com/fullchain.pem
ssl_key = </etc/letsencrypt/live/example.com/privkey.pem
local_name mail.example.com {
ssl_cert = </etc/letsencrypt/live/mail.example.com/fullchain.pem
ssl_key = </etc/letsencrypt/live/mail.example.com/privkey.pem
}
";
        let next = rewrite_dovecot_default_ssl(
            raw,
            "/etc/letsencrypt/live/example.com/fullchain.pem",
            "/etc/letsencrypt/live/example.com/privkey.pem",
            false,
        );
        assert!(next.contains("local_name mail.example.com"));
        assert!(
            next.contains("ssl_cert = </etc/letsencrypt/live/mail.example.com/fullchain.pem"),
            "SNI mail cert must survive default ssl rewrite: {next}"
        );
        assert!(next.contains("ssl_key = </etc/letsencrypt/live/mail.example.com/privkey.pem"));
    }

    #[test]
    fn upsert_replaces_stale_mail_hostname_sni_paths() {
        let raw = "\
ssl_cert = </etc/letsencrypt/live/example.com/fullchain.pem
ssl_key = </etc/letsencrypt/live/example.com/privkey.pem
# Managed by CPN: SNI certificate for mail.example.com
local_name mail.example.com {
ssl_cert = </etc/letsencrypt/live/example.com/fullchain.pem
ssl_key = </etc/letsencrypt/live/example.com/privkey.pem
}
";
        let next = upsert_local_name_block(
            raw,
            "mail.example.com",
            "/etc/letsencrypt/live/mail.example.com/fullchain.pem",
            "/etc/letsencrypt/live/mail.example.com/privkey.pem",
        );
        assert!(next.contains("ssl_cert = </etc/letsencrypt/live/mail.example.com/fullchain.pem"));
        assert!(
            !next.contains(
                "local_name mail.example.com {\nssl_cert = </etc/letsencrypt/live/example.com/fullchain.pem"
            ),
            "stale apex cert inside mail SNI must be replaced: {next}"
        );
        assert!(next.contains("ssl_cert = </etc/letsencrypt/live/example.com/fullchain.pem"));
    }
}
