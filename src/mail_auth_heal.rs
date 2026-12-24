//! Keep the live Dovecot SQL passdb aligned with known mailboxes after upgrade.
//!
//! Heal never rotates or overwrites an existing password hash. It only inserts a
//! missing `cpn_mail.mailboxes` row when a classic `e_users` hash still exists.

use crate::panel_ops_mariadb_local::run_local_mariadb;

/// Insert missing live passdb rows from the classic hash store. Existing hashes stay.
pub fn reconcile_missing_passdb_rows() -> Result<String, String> {
    if !crate::mail_legacy_sql::virtual_sql_mail_active() {
        return Ok("passdb reconcile skipped: virtual SQL auth is not active".into());
    }
    if !crate::panel_db::mail_ops::provisioned() {
        return Ok("passdb reconcile skipped: panel mail database is not provisioned".into());
    }
    let Some(legacy) = crate::mail_legacy_sql::detect_e_users_schema() else {
        return Ok("passdb reconcile skipped: classic mailbox table not found".into());
    };
    if !safe_ident(&legacy) {
        return Err("passdb reconcile refused: classic database name is invalid".into());
    }
    let sql = missing_rows_sql(&legacy);
    let output = run_local_mariadb(&["-N", "-e", &sql])
        .map_err(|e| format!("passdb reconcile query failed: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("passdb reconcile failed: {}", err.trim()));
    }
    Ok("passdb reconcile: missing mailbox auth rows inserted when a classic hash existed; existing hashes unchanged".into())
}

pub fn reconcile_passdb_fail_soft() -> String {
    match reconcile_missing_passdb_rows() {
        Ok(msg) => msg,
        Err(e) => format!("passdb reconcile warning: {e}"),
    }
}

fn safe_ident(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn missing_rows_sql(legacy_db: &str) -> String {
    format!(
        "INSERT INTO cpn_mail.mail_domains (domain) \
           SELECT DISTINCT LOWER(SUBSTRING_INDEX(e.email, '@', -1)) \
           FROM `{legacy_db}`.e_users e \
           WHERE e.email LIKE '%@%' \
             AND NOT EXISTS (SELECT 1 FROM cpn_mail.mailbox_auth a WHERE a.email = LOWER(e.email));\n\
         INSERT INTO cpn_mail.mailboxes \
           (email, local_part, domain, password_hash, mail_location, home, uid, gid, enabled, source) \
           SELECT LOWER(e.email), LOWER(SUBSTRING_INDEX(e.email, '@', 1)), \
                  LOWER(SUBSTRING_INDEX(e.email, '@', -1)), e.password, e.mail, \
                  CONCAT('/home/vmail/', SUBSTRING_INDEX(e.email, '@', -1), '/', SUBSTRING_INDEX(e.email, '@', 1)), \
                  5000, 5000, 1, 'heal' \
           FROM `{legacy_db}`.e_users e \
           WHERE e.email LIKE '%@%' AND e.password IS NOT NULL AND e.password <> '' \
             AND NOT EXISTS (SELECT 1 FROM cpn_mail.mailbox_auth a WHERE a.email = LOWER(e.email));\n\
         "
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_rows_sql_never_updates_existing_hashes() {
        let sql = missing_rows_sql("legacy_mail");
        assert!(sql.contains("NOT EXISTS"));
        assert!(!sql.to_ascii_lowercase().contains("on duplicate key update"));
        assert!(!sql.to_ascii_lowercase().contains("password_hash ="));
    }

    #[test]
    fn rejects_unsafe_schema_names() {
        assert!(!safe_ident("legacy;drop"));
        assert!(safe_ident("legacy_mail"));
    }
}
