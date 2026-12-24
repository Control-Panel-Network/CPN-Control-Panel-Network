//! Mail hostname TLS: default Let's Encrypt for `mail.<apex>`, apply to Postfix/Dovecot.

use crate::panel_https_front_config::{
    ACME_WEBROOT, HTTPD_CONF, OLS_VH_NAME, insert_map_before_catchall,
};
use crate::panel_ops_certbot_install::ensure_certbot_on_path;
use crate::panel_ops_mail_onboarding::{
    load_mail_onboarding, preferred_mail_service_hostname, seed_mail_onboarding_hostname_if_empty,
};
use crate::panel_ops_ssl_le::{certbot_available, run_certbot};
use crate::panel_ops_ssl_provider::SslProvider;
use crate::paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MailSslConfig {
    pub schema_version: u32,
    /// Default is Let's Encrypt unless the operator picks Custom or None.
    pub provider: SslProvider,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub custom_cert_path: String,
    #[serde(default)]
    pub custom_key_path: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub updated_at_unix: u64,
}

impl Default for MailSslConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            provider: SslProvider::LetsEncrypt,
            hostname: String::new(),
            custom_cert_path: String::new(),
            custom_key_path: String::new(),
            last_error: String::new(),
            updated_at_unix: 0,
        }
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|v| v.as_secs())
        .unwrap_or(0)
}

pub fn mail_ssl_config_path() -> PathBuf {
    paths::join_data("mail-ssl.json")
}

pub fn load_mail_ssl_config() -> MailSslConfig {
    let Ok(raw) = fs::read_to_string(mail_ssl_config_path()) else {
        return MailSslConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_mail_ssl_config(mut cfg: MailSslConfig) -> Result<(), String> {
    cfg.schema_version = 1;
    cfg.updated_at_unix = now_unix();
    let dir = paths::default_data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create data dir: {e}"))?;
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    let path = mail_ssl_config_path();
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options
        .open(&path)
        .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    f.write_all(json.as_bytes())
        .map_err(|e| format!("Cannot save mail SSL config: {e}"))?;
    Ok(())
}

/// Resolve the mail service hostname used for client TLS and ACME.
pub fn resolve_mail_ssl_hostname() -> Option<String> {
    let mut cfg = load_mail_ssl_config();
    if !cfg.hostname.trim().is_empty() {
        return Some(cfg.hostname.trim().to_ascii_lowercase());
    }
    let onboarding = load_mail_onboarding();
    if !onboarding.hostname.trim().is_empty() {
        let host = onboarding.hostname.trim().to_ascii_lowercase();
        if host.starts_with("mail.") {
            return Some(host);
        }
        return Some(preferred_mail_service_hostname(&host));
    }
    let _ = seed_mail_onboarding_hostname_if_empty();
    let onboarding = load_mail_onboarding();
    if !onboarding.hostname.trim().is_empty() {
        let host = preferred_mail_service_hostname(onboarding.hostname.trim());
        cfg.hostname = host.clone();
        let _ = save_mail_ssl_config(cfg);
        return Some(host);
    }
    let fallback = crate::panel_ops_mail_onboarding::mail_client_fallback_domains()
        .into_iter()
        .next()
        .map(|d| preferred_mail_service_hostname(&d));
    if let Some(host) = fallback {
        cfg.hostname = host.clone();
        let _ = save_mail_ssl_config(cfg);
        return Some(host);
    }
    None
}

fn le_live_paths(hostname: &str) -> (PathBuf, PathBuf) {
    if let Some((full, key, _)) =
        crate::panel_ops_ssl_le_lineage::resolve_letsencrypt_material(hostname)
    {
        return (full, key);
    }
    let base = PathBuf::from(format!("/etc/letsencrypt/live/{hostname}"));
    (base.join("fullchain.pem"), base.join("privkey.pem"))
}

pub fn mail_le_material_present(hostname: &str) -> bool {
    let (cert, key) = le_live_paths(hostname);
    cert.is_file() && key.is_file()
}

fn ensure_acme_webroot() -> Result<(), String> {
    let challenge = Path::new(ACME_WEBROOT).join(".well-known/acme-challenge");
    fs::create_dir_all(&challenge)
        .map_err(|e| format!("Could not create ACME webroot {}: {e}", challenge.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // `/var/lib/cpn` is often 0700; OLS (nobody) must traverse to the ACME webroot.
        if let Some(parent) = Path::new(ACME_WEBROOT).parent() {
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o711));
        }
        let _ = fs::set_permissions(ACME_WEBROOT, fs::Permissions::from_mode(0o755));
        let _ = fs::set_permissions(&challenge, fs::Permissions::from_mode(0o755));
        let _ = Command::new("chcon")
            .args(["-R", "-t", "httpd_sys_content_t", ACME_WEBROOT])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok(())
}

/// Map `mail.<apex>` onto the CPNPanel ACME webroot for HTTP-01 on OpenLiteSpeed.
pub fn ensure_ols_mail_hostname_acme_map(hostname: &str) -> Result<bool, String> {
    let hostname = hostname.trim().to_ascii_lowercase();
    if hostname.is_empty() {
        return Ok(false);
    }
    let path = Path::new(HTTPD_CONF);
    if !path.is_file() {
        return Ok(false);
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let map_line = format!("    map                      {OLS_VH_NAME} {hostname}");
    if raw.contains(&format!("{OLS_VH_NAME} {hostname}")) {
        return Ok(false);
    }
    // Prefer the public HTTP listener (CPNHttp *:80). Default is often *:8088 only.
    let mut updated = raw.clone();
    let mut mapped = false;
    for listener in ["CPNHttp", "HTTP", "Default"] {
        if let Some(next) = insert_map_before_catchall(&updated, listener, &map_line) {
            updated = next;
            mapped = true;
            // Stop after mapping onto CPNHttp when present.
            if listener == "CPNHttp" {
                break;
            }
        }
    }
    if !mapped && !updated.contains(&format!("{OLS_VH_NAME} {hostname}")) {
        updated.push_str(&format!("\n{map_line}\n"));
    }
    if updated == raw {
        return Ok(false);
    }
    fs::write(path, &updated).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let _ = Command::new("/usr/local/lsws/bin/lswsctrl")
        .arg("reload")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(true)
}

fn dovecot_conf_includes_conf_d() -> bool {
    fs::read_to_string("/etc/dovecot/dovecot.conf")
        .map(|raw| {
            raw.lines().any(|line| {
                let t = line.trim_start();
                t.starts_with("!include") && t.contains("conf.d")
            })
        })
        .unwrap_or(false)
}

fn upsert_dovecot_ssl_lines(path: &Path, cert_s: &str, key_s: &str) -> Result<(), String> {
    if !path.is_file() {
        return Ok(());
    }
    let raw = fs::read_to_string(path).unwrap_or_default();
    let is_main = path.ends_with("dovecot.conf");
    let has_top_level = crate::panel_ops_mail_ssl_sni::dovecot_has_top_level_ssl(&raw);
    if is_main && !has_top_level {
        return Ok(());
    }
    let body = crate::panel_ops_mail_ssl_sni::rewrite_dovecot_default_ssl(
        &raw,
        cert_s,
        key_s,
        !is_main,
    );
    fs::write(path, body).map_err(|e| format!("Cannot update {}: {e}", path.display()))
}

fn retarget_symlink_if_link(path: &str, target: &str) {
    let p = Path::new(path);
    let Ok(meta) = fs::symlink_metadata(p) else {
        return;
    };
    if !meta.file_type().is_symlink() {
        return;
    }
    let _ = fs::remove_file(p);
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(target, p);
    }
}

fn upsert_dovecot_sni(hostname: &str, cert_s: &str, key_s: &str) -> Result<(), String> {
    if dovecot_conf_includes_conf_d() {
        let path = Path::new("/etc/dovecot/conf.d/99-cpn-mail-sni.conf");
        let mut body =
            String::from("# Managed by CPN: SNI certificates for mail client hostnames.\n");
        if path.is_file() {
            body = fs::read_to_string(path).unwrap_or(body);
        }
        let next = crate::panel_ops_mail_ssl_sni::upsert_local_name_block(
            &body, hostname, cert_s, key_s,
        );
        return fs::write(path, next).map_err(|e| format!("Cannot write Dovecot SNI conf: {e}"));
    }
    let path = Path::new("/etc/dovecot/dovecot.conf");
    if !path.is_file() {
        return Ok(());
    }
    let raw = fs::read_to_string(path).unwrap_or_default();
    let next =
        crate::panel_ops_mail_ssl_sni::upsert_local_name_block(&raw, hostname, cert_s, key_s);
    fs::write(path, next).map_err(|e| format!("Cannot update dovecot.conf SNI: {e}"))
}

fn apply_postfix_sni_map(entries: &[(String, String, String)]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let map_path = "/etc/postfix/cpn-sni";
    let mut body = String::new();
    for (host, key, cert) in entries {
        body.push_str(&format!("{host} {key} {cert}\n"));
    }
    fs::write(map_path, body).map_err(|e| format!("Cannot write Postfix SNI map: {e}"))?;
    let _ = Command::new("postmap")
        .args(["-F", &format!("hash:{map_path}")])
        .status();
    let _ = Command::new("postconf")
        .args(["-e", &format!("tls_server_sni_maps=hash:{map_path}")])
        .status();
    Ok(())
}

/// Point Postfix + Dovecot at the given certificate material.
/// Also writes SNI so `mail.<apex>` and the apex hostname can present matching certs.
pub fn apply_mail_tls_material(cert: &Path, key: &Path) -> Result<(), String> {
    if !cert.is_file() || !key.is_file() {
        return Err(format!(
            "Mail TLS material missing (cert={}, key={})",
            cert.display(),
            key.display()
        ));
    }
    let cert_s = cert.display().to_string();
    let key_s = key.display().to_string();
    let mail_host = resolve_mail_ssl_hostname().unwrap_or_default();
    // Keep the apex certificate as the default when it exists, and present the
    // mail hostname certificate through SNI. Clients that omit SNI still match apex.
    let mut default_cert = cert_s.clone();
    let mut default_key = key_s.clone();
    let mut sni_entries: Vec<(String, String, String)> = Vec::new();
    if !mail_host.is_empty() {
        sni_entries.push((mail_host.clone(), key_s.clone(), cert_s.clone()));
        if let Some(apex) = mail_host.strip_prefix("mail.") {
            let (apex_cert, apex_key) = le_live_paths(apex);
            if apex_cert.is_file() && apex_key.is_file() {
                default_cert = apex_cert.display().to_string();
                default_key = apex_key.display().to_string();
                sni_entries.push((apex.to_string(), default_key.clone(), default_cert.clone()));
            }
        }
    }

    let _ = Command::new("postconf")
        .args(["-e", &format!("smtpd_tls_cert_file={default_cert}")])
        .status();
    let _ = Command::new("postconf")
        .args(["-e", &format!("smtpd_tls_key_file={default_key}")])
        .status();

    upsert_dovecot_ssl_lines(
        Path::new("/etc/dovecot/conf.d/10-ssl.conf"),
        &default_cert,
        &default_key,
    )?;
    upsert_dovecot_ssl_lines(
        Path::new("/etc/dovecot/dovecot.conf"),
        &default_cert,
        &default_key,
    )?;
    retarget_symlink_if_link("/etc/dovecot/cert.pem", &default_cert);
    retarget_symlink_if_link("/etc/dovecot/key.pem", &default_key);
    retarget_symlink_if_link("/etc/pki/dovecot/certs/dovecot.pem", &default_cert);
    retarget_symlink_if_link("/etc/pki/dovecot/private/dovecot.pem", &default_key);
    // Apply SNI after the default ssl rewrite so mail hostname keeps its own cert.
    if !mail_host.is_empty() {
        upsert_dovecot_sni(&mail_host, &cert_s, &key_s)?;
        if let Some(apex) = mail_host.strip_prefix("mail.") {
            if default_cert.contains(apex) || Path::new(&default_cert).is_file() {
                upsert_dovecot_sni(apex, &default_cert, &default_key)?;
            }
        }
    }
    apply_postfix_sni_map(&sni_entries)?;
    let _ = Command::new("postfix").arg("reload").status();
    let _ = Command::new("systemctl")
        .args(["reload", "dovecot"])
        .status();
    Ok(())
}

fn issue_lets_encrypt_for_mail_host(hostname: &str) -> Result<String, String> {
    ensure_certbot_on_path()?;
    if !certbot_available() {
        return Err("certbot is not available on PATH".into());
    }
    ensure_acme_webroot()?;
    let _ = ensure_ols_mail_hostname_acme_map(hostname);
    let args = [
        "certonly",
        "--non-interactive",
        "--agree-tos",
        "--register-unsafely-without-email",
        "--webroot",
        "-w",
        ACME_WEBROOT,
        "-d",
        hostname,
        "--keep-until-expiring",
        "--cert-name",
        hostname,
    ];
    run_certbot(&args)?;
    let (cert, key) = le_live_paths(hostname);
    apply_mail_tls_material(&cert, &key)?;
    Ok(format!(
        "Let's Encrypt issued for `{hostname}` and applied to Postfix/Dovecot."
    ))
}

/// Ensure mail TLS according to persisted preference (default: Let's Encrypt).
pub fn ensure_mail_ssl_default() -> Result<String, String> {
    let mut cfg = load_mail_ssl_config();
    let Some(hostname) = resolve_mail_ssl_hostname() else {
        return Ok(
            "Mail SSL skipped: no mail hostname yet (set Server onboarding or create a site)."
                .into(),
        );
    };
    if cfg.hostname.trim().is_empty() {
        cfg.hostname = hostname.clone();
    }
    match cfg.provider {
        SslProvider::None => {
            cfg.last_error.clear();
            save_mail_ssl_config(cfg)?;
            Ok("Mail SSL provider is None; skipped issuance.".into())
        }
        SslProvider::Custom => {
            let cert = Path::new(cfg.custom_cert_path.trim());
            let key = Path::new(cfg.custom_key_path.trim());
            if cert.is_file() && key.is_file() {
                apply_mail_tls_material(cert, key)?;
                cfg.last_error.clear();
                save_mail_ssl_config(cfg)?;
                Ok("Custom mail SSL applied to Postfix/Dovecot.".into())
            } else {
                let err = "Custom mail SSL selected but cert/key paths are missing".to_string();
                cfg.last_error = err.clone();
                save_mail_ssl_config(cfg)?;
                Err(err)
            }
        }
        SslProvider::LetsEncrypt | SslProvider::ZeroSsl | SslProvider::CloudflareCa => {
            // Product default for Host email: always prefer Let's Encrypt for the mail hostname.
            cfg.provider = SslProvider::LetsEncrypt;
            if mail_le_material_present(&hostname) {
                let (cert, key) = le_live_paths(&hostname);
                apply_mail_tls_material(&cert, &key)?;
                cfg.last_error.clear();
                save_mail_ssl_config(cfg)?;
                return Ok(format!(
                    "Existing Let's Encrypt for `{hostname}` applied to Postfix/Dovecot."
                ));
            }
            match issue_lets_encrypt_for_mail_host(&hostname) {
                Ok(msg) => {
                    cfg.last_error.clear();
                    save_mail_ssl_config(cfg)?;
                    Ok(msg)
                }
                Err(err) => {
                    cfg.last_error = err.clone();
                    let _ = save_mail_ssl_config(cfg);
                    Err(err)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;
    use crate::panel_ops_mail_onboarding::{MailOnboarding, save_mail_onboarding};

    #[test]
    fn default_provider_is_lets_encrypt() {
        assert_eq!(MailSslConfig::default().provider, SslProvider::LetsEncrypt);
    }

    #[test]
    fn resolve_prefers_mail_prefix() {
        with_test_data_dir(|| {
            let mut onboarding = MailOnboarding::default();
            onboarding.hostname = "threebrickstudio.com".into();
            save_mail_onboarding(onboarding).unwrap();
            assert_eq!(
                resolve_mail_ssl_hostname().as_deref(),
                Some("mail.threebrickstudio.com")
            );
        });
    }
}
