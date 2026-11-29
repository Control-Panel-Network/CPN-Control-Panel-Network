//! Legacy virtual-mail SQL auth (classic panel `e_users` + Dovecot SQL).
//!
//! After classic → CPN cutovers, Dovecot often still authenticates against a
//! MySQL/MariaDB mailbox table while CPN's panel registry and PAM provision
//! paths diverge. These helpers detect that backend and keep passwords in sync
//! without putting brand names in operator-facing copy.

use crate::panel_ops_mariadb_local::run_local_mariadb;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const DOVECOT_SQL_CONF: &str = "/etc/dovecot/dovecot-sql.conf.ext";
const VMAIL_ROOT: &str = "/home/vmail";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyMailbox {
    pub email: String,
    pub domain: String,
}

/// True when Dovecot SQL still points at a virtual mailbox table (`e_users`).
pub fn virtual_sql_mail_active() -> bool {
    #[cfg(windows)]
    {
        return false;
    }
    #[cfg(not(windows))]
    {
        crate::panel_db::mail_ops::cpn_mail_active()
            || dovecot_sql_uses_e_users()
            || e_users_table_reachable()
    }
}

/// Prefer SnappyMail/Tachyon shortLogin only for PAM/system mailboxes.
pub fn prefer_webmail_short_login() -> bool {
    !virtual_sql_mail_active()
}

fn dovecot_sql_uses_e_users() -> bool {
    let Ok(raw) = fs::read_to_string(DOVECOT_SQL_CONF) else {
        return false;
    };
    let lower = raw.to_ascii_lowercase();
    if !lower.contains("e_users") {
        return false;
    }
    // Classic stacks use the MySQL/MariaDB Dovecot SQL driver against `e_users`.
    lower.contains("mysql") || lower.contains("mariadb")
}

/// `dbname=` from Dovecot SQL `connect =` (live passdb is often not the historic schema name).
pub(crate) fn parse_dovecot_dbname(conf: &str) -> Option<String> {
    for raw_line in conf.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        for token in line.split_whitespace() {
            let Some((key, value)) = token.split_once('=') else {
                continue;
            };
            if !key.eq_ignore_ascii_case("dbname") {
                continue;
            }
            let name = value.trim_matches(|c| c == '"' || c == '\'');
            if valid_schema_name(name) {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn valid_schema_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn quote_schema(name: &str) -> Option<String> {
    if valid_schema_name(name) {
        Some(format!("`{name}`"))
    } else {
        None
    }
}

fn e_users_table_sql(schema: &str) -> Option<String> {
    Some(format!("{}.e_users", quote_schema(schema)?))
}

fn detect_e_users_schema() -> Option<String> {
    if let Ok(raw) = fs::read_to_string(DOVECOT_SQL_CONF) {
        if raw.to_ascii_lowercase().contains("e_users") {
            if let Some(db) = parse_dovecot_dbname(&raw) {
                return Some(db);
            }
        }
    }
    schema_from_information_schema()
}

fn schema_from_information_schema() -> Option<String> {
    let output = run_local_mariadb(&[
        "-N",
        "-e",
        "SELECT table_schema FROM information_schema.tables \
         WHERE table_name = 'e_users' \
         AND table_schema NOT IN ('mysql','information_schema','performance_schema','sys') \
         ORDER BY table_schema LIMIT 1",
    ])
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    valid_schema_name(&name).then_some(name)
}

fn e_users_table_reachable() -> bool {
    let Some(table) = detect_e_users_schema().and_then(|s| e_users_table_sql(&s)) else {
        return false;
    };
    run_local_mariadb(&["-N", "-e", &format!("SELECT 1 FROM {table} LIMIT 1")])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Discover mailboxes from SQL inventory and/or `/home/vmail`.
pub fn list_legacy_mailboxes() -> Vec<LegacyMailbox> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for row in list_from_sql() {
        if seen.insert(row.email.to_ascii_lowercase()) {
            out.push(row);
        }
    }
    for row in list_from_vmail(Path::new(VMAIL_ROOT)) {
        if seen.insert(row.email.to_ascii_lowercase()) {
            out.push(row);
        }
    }
    out
}

fn list_from_sql() -> Vec<LegacyMailbox> {
    let Some(table) = detect_e_users_schema().and_then(|s| e_users_table_sql(&s)) else {
        return Vec::new();
    };
    let output = run_local_mariadb(&[
        "-N",
        "-e",
        &format!("SELECT email, emailOwner_id FROM {table} ORDER BY email"),
    ]);
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    parse_sql_mailbox_rows(&raw)
}

fn parse_sql_mailbox_rows(raw: &str) -> Vec<LegacyMailbox> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split('\t');
        let Some(email) = parts.next() else {
            continue;
        };
        let domain = parts
            .next()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(|d| d.to_ascii_lowercase())
            .unwrap_or_else(|| domain_of(email).unwrap_or_default());
        if let Some(row) = normalize_mailbox(email, &domain) {
            out.push(row);
        }
    }
    out
}

pub(crate) fn list_from_vmail(root: &Path) -> Vec<LegacyMailbox> {
    let Ok(domains) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for domain_ent in domains.flatten() {
        let domain_path = domain_ent.path();
        if !domain_path.is_dir() {
            continue;
        }
        let domain = domain_ent
            .file_name()
            .to_string_lossy()
            .to_ascii_lowercase();
        if domain.starts_with('.') {
            continue;
        }
        let Ok(users) = fs::read_dir(&domain_path) else {
            continue;
        };
        for user_ent in users.flatten() {
            let user_path = user_ent.path();
            if !user_path.is_dir() {
                continue;
            }
            let local = user_ent.file_name().to_string_lossy().to_ascii_lowercase();
            if local.starts_with('.') {
                continue;
            }
            // Prefer Maildir layouts; skip stray files.
            if !(user_path.join("Maildir").is_dir() || user_path.join("new").is_dir()) {
                continue;
            }
            let email = format!("{local}@{domain}");
            if let Some(row) = normalize_mailbox(&email, &domain) {
                out.push(row);
            }
        }
    }
    out
}

fn normalize_mailbox(email: &str, domain: &str) -> Option<LegacyMailbox> {
    let email = email.trim().to_ascii_lowercase();
    if !valid_email(&email) {
        return None;
    }
    let domain = if domain.trim().is_empty() {
        domain_of(&email)?
    } else {
        domain.trim().to_ascii_lowercase()
    };
    Some(LegacyMailbox { email, domain })
}

fn domain_of(email: &str) -> Option<String> {
    let (_, domain) = email.split_once('@')?;
    let domain = domain.trim().to_ascii_lowercase();
    if domain.is_empty() {
        None
    } else {
        Some(domain)
    }
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || email.contains(' ') {
        return false;
    }
    local
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' || c == '+')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// True when `email` exists in the legacy virtual-mail inventory (SQL and/or vmail tree).
pub fn legacy_mailbox_known(email: &str) -> bool {
    let email = email.trim().to_ascii_lowercase();
    if virtual_sql_mail_active() && virtual_sql_has_mailbox(&email).unwrap_or(false) {
        return true;
    }
    list_legacy_mailboxes()
        .into_iter()
        .any(|m| m.email.eq_ignore_ascii_case(&email))
}

pub(crate) fn e_users_has_row_sql(table: &str, email: &str) -> String {
    format!(
        "SELECT 1 FROM {table} WHERE LOWER(email)='{}' LIMIT 1",
        escape_sql(email)
    )
}

pub(crate) fn e_users_upsert_sql(
    table: &str,
    email: &str,
    hash: &str,
    mail: &str,
    owner: &str,
) -> String {
    format!(
        "INSERT INTO {table} (email, password, mail, DiskUsage, emailOwner_id) \
         VALUES ('{email}', '{hash}', '{mail}', '0', '{owner}') \
         ON DUPLICATE KEY UPDATE password=VALUES(password)",
        email = escape_sql(email),
        hash = escape_sql(hash),
        mail = escape_sql(mail),
        owner = escape_sql(owner),
    )
}

fn default_vmail_location(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            format!("maildir:/home/vmail/{domain}/{local}/Maildir")
        }
        None => format!("maildir:/home/vmail/{email}/Maildir"),
    }
}

/// Best-effort probe for a row in the virtual-mail SQL table (no error when SQL is absent).
pub fn virtual_sql_has_mailbox(email: &str) -> Result<bool, String> {
    if !virtual_sql_mail_active() {
        return Ok(false);
    }
    let email = email.trim().to_ascii_lowercase();
    if !valid_email(&email) {
        return Err("Mailbox address is invalid".into());
    }
    let Some(table) = detect_e_users_schema().and_then(|s| e_users_table_sql(&s)) else {
        return Ok(false);
    };
    let sql = e_users_has_row_sql(&table, &email);
    let output = run_local_mariadb(&["-N", "-e", &sql])
        .map_err(|e| format!("Could not query virtual-mail SQL: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Could not query virtual-mail SQL: {}", err.trim()));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

/// Hash `password` and store it in the live `e_users` table when that table exists.
pub fn sync_password_to_virtual_sql(email: &str, password: &str) -> Result<String, String> {
    if !virtual_sql_mail_active() {
        return Ok("legacy virtual-mail SQL not active; skipped".into());
    }
    let email = email.trim().to_ascii_lowercase();
    if !valid_email(&email) {
        return Err("Mailbox address is invalid".into());
    }
    if password.len() < 8 {
        return Err("Mailbox password must be at least 8 characters".into());
    }
    let cpn_mail = crate::panel_db::mail_ops::provisioned();
    let table = detect_e_users_schema().and_then(|s| e_users_table_sql(&s));
    let in_legacy = if table.is_some() {
        virtual_sql_has_mailbox(&email).unwrap_or(false)
    } else {
        false
    };
    if table.is_none() && !cpn_mail {
        return Err(
            "Classic mail passdb (`e_users`) was not found; Dovecot SQL auth was not updated"
                .into(),
        );
    }
    let hash = doveadm_blf_crypt(password)?;
    // Keep `cpn_mail` in step with the classic table (dual-write), or be the only
    // store once Dovecot has been moved to it.
    if cpn_mail {
        crate::panel_db::mail_ops::set_password_hash(&email, &hash)
            .map_err(|e| format!("Could not update cpn_mail password: {e}"))?;
        if table.is_none() {
            return Ok(format!(
                "Updated cpn_mail password for `{email}` (Dovecot/webmail auth store)."
            ));
        }
    }
    let Some(table) = table else {
        return Ok(format!(
            "Updated cpn_mail password for `{email}` (Dovecot/webmail auth store)."
        ));
    };
    let domain = domain_of(&email).unwrap_or_default();
    let mail = default_vmail_location(&email);
    let sql = e_users_upsert_sql(&table, &email, &hash, &mail, &domain);
    let output = run_local_mariadb(&["-e", &sql])
        .map_err(|e| format!("Could not update virtual-mail SQL password: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Could not update virtual-mail SQL password: {}",
            err.trim()
        ));
    }
    let action = if in_legacy { "Updated" } else { "Created" };
    Ok(format!(
        "{action} virtual-mail SQL password for `{email}` (Dovecot/webmail auth store)."
    ))
}

fn doveadm_blf_crypt(password: &str) -> Result<String, String> {
    let output = Command::new("doveadm")
        .args(["pw", "-s", "BLF-CRYPT", "-p", password])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("doveadm pw failed: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("doveadm pw failed: {}", err.trim()));
    }
    let hash = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if hash.is_empty() {
        return Err("doveadm pw returned an empty hash".into());
    }
    Ok(hash)
}

fn escape_sql(value: &str) -> String {
    value.replace('\'', "''")
}

#[cfg(test)]
#[path = "mail_legacy_sql_tests.rs"]
mod tests;
