//! Webmail download and activation helpers.
use crate::install_webmail_runtime::configure_webmail_runtime;
use crate::installer::{AppState, install_php_runtime};
use crate::model::{MailSystem, ServerEngine};
use rand::{Rng, distr::Alphanumeric};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::Path, process::Stdio};
use tokio::{io::AsyncReadExt, process::Command};

const SNAPPYMAIL_SHA256: &str = "71f1d8a9065cc9cf7ddd064f5c47cc7b255cb70e6a56713647fc73d4b79e33ec";
const ROUNDCUBE_SHA256: &str = "443cde2ea03b840ce4701fe23c273f01e68702f176d282e60248236bbb5f5f85";
fn ephemeral_download_path(filename: &str) -> Result<EphemeralDownload, String> {
    EphemeralDownload::create(filename)
}

/// Private download area under `/var/tmp` with RAII cleanup (issue #10).
pub struct EphemeralDownload {
    dir: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl EphemeralDownload {
    pub fn create(filename: &str) -> Result<Self, String> {
        let suffix: String = rand::rng()
            .sample_iter(&Alphanumeric)
            .take(16)
            .map(char::from)
            .collect();
        let root = if cfg!(unix) && Path::new("/var/tmp").is_dir() {
            Path::new("/var/tmp").to_path_buf()
        } else {
            std::env::temp_dir()
        };
        let dir = root.join(format!("cpn-dl-{suffix}"));
        if dir.exists() {
            return Err(format!("Temp dir collision at {}", dir.display()));
        }
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("Failed to create temporary directory: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
        let path = dir.join(filename);
        reject_if_symlink_clobber(&path)?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options
            .open(&path)
            .map_err(|error| {
                let _ = std::fs::remove_dir_all(&dir);
                format!("Failed to create a secure temporary file: {error}")
            })?
            .write_all(b"")
            .map_err(|error| {
                let _ = std::fs::remove_dir_all(&dir);
                error.to_string()
            })?;
        Ok(Self { dir, path })
    }

    pub fn as_str(&self) -> &str {
        self.path.to_str().unwrap_or_default()
    }

    #[cfg(test)]
    fn path_buf(&self) -> &Path {
        &self.path
    }

    #[cfg(test)]
    fn dir_buf(&self) -> &Path {
        &self.dir
    }
}

impl Drop for EphemeralDownload {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn reject_if_symlink_clobber(path: &Path) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Refusing to write through symlink at {}",
                path.display()
            ));
        }
        return Err(format!(
            "Refusing to clobber existing path {}",
            path.display()
        ));
    }
    Ok(())
}

pub(crate) fn verify_sha256(path: &str, expected_hex: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("Failed to read {path}: {error}"))?;
    let digest = Sha256::digest(&bytes);
    let actual = digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if !actual.eq_ignore_ascii_case(expected_hex) {
        return Err(format!(
            "Integridad fallida para {path}: sha256 esperado {expected_hex}, obtenido {actual}"
        ));
    }
    Ok(())
}

async fn download(
    state: &AppState,
    url: &str,
    destination: &str,
    label: &str,
    start: u8,
    end: u8,
) -> Result<(), String> {
    state
        .progress("downloading", start, format!("Downloading {label}"))
        .await;
    let work = async {
        let mut child = Command::new("curl")
            .args([
                "--fail",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "600",
                "--connect-timeout",
                "30",
                "--progress-bar",
                "--output",
                destination,
                url,
            ])
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Failed to download {label}: {error}"))?;
        let mut stderr = child
            .stderr
            .take()
            .ok_or("Failed to read download progress")?;
        let mut buffer = [0_u8; 1024];
        let mut pending = String::new();
        loop {
            let read = stderr
                .read(&mut buffer)
                .await
                .map_err(|error| error.to_string())?;
            if read == 0 {
                break;
            }
            pending.push_str(&String::from_utf8_lossy(&buffer[..read]));
            let parts = pending
                .split(['\r', '\n'])
                .map(str::to_owned)
                .collect::<Vec<_>>();
            pending = parts.last().cloned().unwrap_or_default();
            for part in parts.iter().take(parts.len().saturating_sub(1)) {
                if let Some(percent) = part
                    .split_whitespace()
                    .find_map(|token| token.strip_suffix('%')?.parse::<f32>().ok())
                {
                    let progress = start + ((end - start) as f32 * (percent / 100.0)).round() as u8;
                    state
                        .progress(
                            "downloading",
                            progress.min(end),
                            format!("Downloading {label}"),
                        )
                        .await;
                }
            }
        }
        let exit = child.wait().await.map_err(|error| error.to_string())?;
        if !exit.success() {
            return Err(format!("La descarga de {label} no pudo completarse"));
        }
        Ok::<(), String>(())
    };
    match tokio::time::timeout(std::time::Duration::from_secs(620), work).await {
        Ok(result) => result?,
        Err(_) => return Err(format!("Timed out downloading {label}")),
    }
    state
        .progress("downloading", end, format!("{label} downloaded"))
        .await;
    Ok(())
}

async fn extract_archive(
    state: &AppState,
    program: &str,
    args: &[&str],
    description: &str,
    progress: u8,
) -> Result<(), String> {
    state
        .progress("installing", progress, description.to_string())
        .await;
    let status = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map_err(|error| format!("{description}: {error}"))?;
    if !status.success() {
        return Err(format!("{description} failed"));
    }
    Ok(())
}

pub(crate) async fn install_webmail(
    state: &AppState,
    mail: MailSystem,
    engine: ServerEngine,
) -> Result<(), String> {
    std::fs::create_dir_all("/opt/cpn-webmail").map_err(|error| error.to_string())?;
    match mail {
        MailSystem::Snappymail => {
            std::fs::create_dir_all("/opt/cpn-webmail/snappymail")
                .map_err(|error| error.to_string())?;
            let download_area = ephemeral_download_path("snappymail.tar.gz")?;
            let archive = download_area.as_str().to_string();
            download(
                state,
                "https://github.com/the-djmaze/snappymail/releases/download/v2.38.2/snappymail-2.38.2.tar.gz",
                &archive,
                "SnappyMail",
                2,
                36,
            )
            .await?;
            verify_sha256(&archive, SNAPPYMAIL_SHA256)?;
            install_php_runtime(state, "PHP for SnappyMail").await?;
            extract_archive(
                state,
                "tar",
                &["xzf", &archive, "-C", "/opt/cpn-webmail/snappymail"],
                "Extracting SnappyMail",
                80,
            )
            .await?;
            drop(download_area);
            configure_webmail_runtime(state, "/opt/cpn-webmail/snappymail", engine).await?;
        }
        MailSystem::Roundcube => {
            std::fs::create_dir_all("/opt/cpn-webmail/roundcube")
                .map_err(|error| error.to_string())?;
            let download_area = ephemeral_download_path("roundcube.tar.gz")?;
            let archive = download_area.as_str().to_string();
            download(
                state,
                "https://github.com/roundcube/roundcubemail/releases/download/1.7.3/roundcubemail-1.7.3-complete.tar.gz",
                &archive,
                "Roundcube",
                2,
                36,
            )
            .await?;
            verify_sha256(&archive, ROUNDCUBE_SHA256)?;
            install_php_runtime(state, "PHP for Roundcube").await?;
            let pdo = Command::new("bash")
                .args(["-c", "php -m | grep -qi pdo_sqlite"])
                .kill_on_drop(true)
                .status()
                .await
                .map_err(|error| error.to_string())?;
            if !pdo.success() {
                return Err("Missing required PHP extension pdo_sqlite for Roundcube".into());
            }
            extract_archive(
                state,
                "tar",
                &[
                    "xzf",
                    &archive,
                    "-C",
                    "/opt/cpn-webmail/roundcube",
                    "--strip-components=1",
                ],
                "Extracting Roundcube",
                80,
            )
            .await?;
            drop(download_area);
            let key: String = rand::rng()
                .sample_iter(&Alphanumeric)
                .take(24)
                .map(char::from)
                .collect();
            // Hosts match provisioned Postfix submission (:587) and Dovecot IMAP (:143).
            let config = format!(
                "<?php\n$config = [];\n$config['db_dsnw'] = 'sqlite:////opt/cpn-webmail/roundcube/db.sqlite?mode=0600';\n$config['imap_host'] = 'localhost:143';\n$config['smtp_host'] = 'localhost:587';\n$config['smtp_user'] = '%u';\n$config['smtp_pass'] = '%p';\n$config['product_name'] = 'Roundcube Webmail';\n$config['des_key'] = '{key}';\n$config['plugins'] = ['archive', 'zipdownload', 'enigma'];\n$config['skin'] = 'elastic';\n"
            );
            std::fs::write("/opt/cpn-webmail/roundcube/config/config.inc.php", config)
                .map_err(|error| error.to_string())?;
            let _ = crate::install_webmail_openpgp::ensure_webmail_openpgp_defaults();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let db = Path::new("/opt/cpn-webmail/roundcube/db.sqlite");
                if !db.exists() {
                    let _ = std::fs::File::create(db);
                }
                let _ = std::fs::set_permissions(db, std::fs::Permissions::from_mode(0o600));
                let _ = std::fs::set_permissions(
                    "/opt/cpn-webmail/roundcube/config/config.inc.php",
                    std::fs::Permissions::from_mode(0o640),
                );
            }
            let sql = "/opt/cpn-webmail/roundcube/SQL/sqlite.initial.sql";
            if !Path::new(sql).exists() {
                return Err("Roundcube SQL/sqlite.initial.sql not found".into());
            }
            let init = Command::new("php")
                .args([
                    "-r",
                    "$db=new PDO('sqlite:/opt/cpn-webmail/roundcube/db.sqlite'); $n=$db->query(\"SELECT name FROM sqlite_master WHERE type='table' AND name='users'\")->fetchColumn(); if(!$n){ $sql=file_get_contents('/opt/cpn-webmail/roundcube/SQL/sqlite.initial.sql'); $db->exec($sql); $n=$db->query(\"SELECT name FROM sqlite_master WHERE type='table' AND name='users'\")->fetchColumn(); } if(!$n){fwrite(STDERR,\"missing users table\\n\"); exit(1);}",
                ])
                .kill_on_drop(true)
                .status()
                .await
                .map_err(|error| error.to_string())?;
            if !init.success() {
                return Err("Failed to initialize Roundcube SQLite schema".into());
            }
            configure_webmail_runtime(state, "/opt/cpn-webmail/roundcube/public_html", engine)
                .await?;
        }
        MailSystem::Tachyon => {
            std::fs::create_dir_all("/opt/cpn-webmail/tachyon")
                .map_err(|error| error.to_string())?;
            let download_area = ephemeral_download_path("tachyon.tar.gz")?;
            let archive = download_area.as_str().to_string();
            // Newest stable upstream release (digest published by GitHub); the pinned
            // fallback is used only when the release API is unreachable.
            let release = tokio::task::spawn_blocking(
                crate::install_tachyon_release::resolve_release_for_install,
            )
            .await
            .map_err(|error| format!("Tachyon release lookup failed: {error}"))?;
            state.log(format!("Installing Tachyon {}", release.version), "info");
            download(state, &release.url, &archive, "Tachyon", 2, 36).await?;
            verify_sha256(&archive, &release.sha256)?;
            install_php_runtime(state, "PHP for Tachyon").await?;
            extract_archive(
                state,
                "tar",
                &["xzf", &archive, "-C", "/opt/cpn-webmail/tachyon"],
                "Extracting Tachyon",
                80,
            )
            .await?;
            drop(download_area);
            configure_webmail_runtime(state, "/opt/cpn-webmail/tachyon", engine).await?;
            // Best-effort: import SnappyMail contacts/settings from prior-panel or backups.
            // Mailboxes stay on IMAP; never wipe Tachyon on migrate failure.
            let _ = tokio::task::spawn_blocking(
                crate::install_snappymail_migrate::migrate_snappymail_into_tachyon,
            )
            .await;
            // VirusTotal extension enabled by default (optional API key; survives heal).
            let _ = tokio::task::spawn_blocking(
                crate::install_tachyon_virustotal::ensure_tachyon_virustotal_default,
            )
            .await;
            // Ensure messageView.attachment slot exists for attachment plugins.
            let _ = tokio::task::spawn_blocking(
                crate::install_tachyon_attachment_slot::ensure_tachyon_messageview_attachment_slot,
            )
            .await;
        }
        MailSystem::Nextsnapmail => {
            return Err(
                "NextSnapMail is a Nextcloud app (oe79/NextSnapMail). CPN does not install a standalone host package without Nextcloud. Install Nextcloud, then add NextSnapMail from the Nextcloud App Store."
                    .into(),
            );
        }
        MailSystem::Sogo => {
            // Native sogod service (no PHP docroot): packages, /etc/sogo/sogo.conf, MariaDB,
            // mailbox user sync, memcached, and the /SOGo panel proxy.
            let message = tokio::task::spawn_blocking(crate::apps_sogo::install_sogo)
                .await
                .map_err(|e| format!("SOGo install task failed: {e}"))??;
            crate::active_webmail::save_active_pref(MailSystem::Sogo)?;
            crate::panel_feature_gate::invalidate_feature_cache();
            state.log(format!("SOGo: {message}"), "success");
            return Ok(());
        }
        MailSystem::Thunderbird => unreachable!(),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn ephemeral_download_cleans_up_on_drop() {
        let area = EphemeralDownload::create("probe.bin").expect("create");
        let path = area.path_buf().to_path_buf();
        let dir = area.dir_buf().to_path_buf();
        assert!(path.is_file());
        drop(area);
        assert!(!path.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn create_new_rejects_preexisting_file() {
        let area = EphemeralDownload::create("collision.bin").expect("create");
        let path = area.path_buf().to_path_buf();
        let err = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect_err("must refuse clobber");
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        drop(area);
    }

    #[test]
    fn reject_symlink_clobber_helper() {
        let dir = std::env::temp_dir().join(format!(
            "cpn-symlink-test-{}",
            rand::rng()
                .sample_iter(&Alphanumeric)
                .take(8)
                .map(char::from)
                .collect::<String>()
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("target.txt");
        fs::write(&target, b"secret").unwrap();
        let link = dir.join("link.txt");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&target, &link).unwrap();
            let err = reject_if_symlink_clobber(&link).expect_err("symlink");
            assert!(err.contains("symlink"));
        }
        #[cfg(not(unix))]
        {
            fs::write(&link, b"x").unwrap();
            assert!(reject_if_symlink_clobber(&link).is_err());
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
