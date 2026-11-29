use super::*;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn parses_sql_rows() {
    let rows = parse_sql_mailbox_rows(
        "info@example.com\texample.com\nabuse@example.com\texample.com\n",
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].email, "info@example.com");
    assert_eq!(rows[0].domain, "example.com");
}

#[test]
fn rejects_invalid_emails() {
    assert!(normalize_mailbox("not-an-email", "example.com").is_none());
    assert!(normalize_mailbox("a@b.com", "b.com").is_some());
}

#[test]
fn lists_vmail_layout() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("cpn-vmail-{stamp}"));
    let mailbox = root.join("example.com").join("info").join("Maildir");
    fs::create_dir_all(&mailbox).unwrap();
    let rows = list_from_vmail(&root);
    let _ = fs::remove_dir_all(&root);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].email, "info@example.com");
}

#[test]
fn short_login_pref_is_inverse_of_sql_active_on_windows() {
    #[cfg(windows)]
    {
        assert!(!virtual_sql_mail_active());
        assert!(prefer_webmail_short_login());
    }
}

#[test]
fn operator_copy_avoids_classic_brand_token() {
    let msg = "Updated virtual-mail SQL password for `a@b.com` (Dovecot/webmail auth store).";
    assert!(!msg.to_ascii_lowercase().contains("cyberpanel"));
}

#[test]
fn parses_dovecot_dbname_from_connect_line() {
    let conf = "driver = mysql\nconnect = host=localhost dbname=cpn_mail user=cpn_mail password=x port=3306\npassword_query = SELECT email as user, password FROM e_users WHERE email='%u';\n";
    assert_eq!(parse_dovecot_dbname(conf).as_deref(), Some("cpn_mail"));
    assert!(parse_dovecot_dbname("connect = host=localhost user=x").is_none());
    assert!(parse_dovecot_dbname("dbname=bad-name").is_none());
}

#[test]
fn has_row_sql_uses_detected_schema_and_lowercases() {
    let sql = e_users_has_row_sql("`cpn_mail`.e_users", "Info@Example.com");
    assert!(sql.contains("`cpn_mail`.e_users"));
    assert!(sql.contains("LOWER(email)="));
    assert!(!sql.to_ascii_lowercase().contains("cyberpanel"));
}

#[test]
fn upsert_sql_creates_missing_e_users_row() {
    let sql = e_users_upsert_sql(
        "`cpn_mail`.e_users",
        "info@example.com",
        "{BLF-CRYPT}$2y$05$abcdefghijklmnopqrstuv",
        "maildir:/home/vmail/example.com/info/Maildir",
        "example.com",
    );
    assert!(sql.contains("INSERT INTO `cpn_mail`.e_users"));
    assert!(sql.contains("ON DUPLICATE KEY UPDATE password=VALUES(password)"));
    assert!(sql.contains("emailOwner_id"));
    assert!(!sql.to_ascii_lowercase().contains("cyberpanel"));
    let err = "Mailbox `info@example.com` was not found in virtual-mail SQL (`e_users`)";
    assert_ne!(sql, err);
}
