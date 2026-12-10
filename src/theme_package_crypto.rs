//! Instance-bound decryption for paid theme package envelopes.
//!
//! The API stores paid packages encrypted and issues a short-lived signed
//! unlock token. Package bytes are re-encrypted for this panel's root-only
//! instance key before transport. Decryption happens in memory.

use crate::account::{data_dir, now_unix};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use hmac::{Hmac, Mac};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

type HmacSha256 = Hmac<Sha256>;

const INSTANCE_KEY_BYTES: usize = 32;

#[derive(Clone)]
pub struct ThemeInstanceIdentity {
    pub instance_id: String,
    secret: [u8; INSTANCE_KEY_BYTES],
}

impl std::fmt::Debug for ThemeInstanceIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ThemeInstanceIdentity")
            .field("instance_id", &self.instance_id)
            .field("secret", &"[redacted]")
            .finish()
    }
}

impl ThemeInstanceIdentity {
    pub fn instance_key_base64(&self) -> String {
        B64.encode(self.secret)
    }

    fn secret(&self) -> &[u8; INSTANCE_KEY_BYTES] {
        &self.secret
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProtectedThemeEnvelope {
    pub success: bool,
    pub schema_version: u32,
    pub algorithm: String,
    pub theme_id: String,
    pub component: String,
    pub instance_id: String,
    pub expires_at: u64,
    pub token_id: String,
    pub sha256: String,
    pub nonce: String,
    pub tag: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UnlockResponse {
    pub success: bool,
    #[serde(default)]
    pub has_access: bool,
    #[serde(default)]
    pub unlock_token: String,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub via: String,
    #[serde(default)]
    pub message: String,
}

fn protection_dir() -> PathBuf {
    data_dir().join("theme-protection")
}

fn instance_key_path() -> PathBuf {
    protection_dir().join("instance.key")
}

fn machine_binding() -> Vec<u8> {
    for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Ok(value) = fs::read(path)
            && !value.is_empty()
        {
            return value;
        }
    }
    b"cpn-panel-instance".to_vec()
}

fn compute_instance_id(secret: &[u8; 32]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"cpn-theme-instance-v1\0");
    digest.update(machine_binding());
    digest.update(b"\0");
    digest.update(secret);
    data_encoding::HEXLOWER.encode(&digest.finalize())
}

fn create_secret_file(path: &Path) -> Result<[u8; 32], String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create theme protection directory: {error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    let secret: [u8; 32] = rand::rng().random();
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not create theme instance key: {error}"))?;
    file.write_all(&secret)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("Could not write theme instance key: {error}"))?;
    Ok(secret)
}

pub fn load_or_create_theme_instance() -> Result<ThemeInstanceIdentity, String> {
    load_or_create_theme_instance_at(&instance_key_path())
}

fn load_or_create_theme_instance_at(path: &Path) -> Result<ThemeInstanceIdentity, String> {
    let secret = match fs::read(path) {
        Ok(raw) => raw
            .as_slice()
            .try_into()
            .map_err(|_| "Theme instance key has the wrong length".to_string())?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match create_secret_file(path) {
                Ok(secret) => secret,
                Err(_) if path.is_file() => fs::read(path)
                    .map_err(|read_error| {
                        format!(
                            "Could not read concurrently created theme instance key: {read_error}"
                        )
                    })?
                    .as_slice()
                    .try_into()
                    .map_err(|_| "Theme instance key has the wrong length".to_string())?,
                Err(create_error) => return Err(create_error),
            }
        }
        Err(error) => return Err(format!("Could not read theme instance key: {error}")),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(ThemeInstanceIdentity {
        instance_id: compute_instance_id(&secret),
        secret,
    })
}

fn decode_fixed<const SIZE: usize>(value: &str, label: &str) -> Result<[u8; SIZE], String> {
    let decoded = B64
        .decode(value.trim().as_bytes())
        .map_err(|_| format!("{label} is not valid base64"))?;
    decoded
        .as_slice()
        .try_into()
        .map_err(|_| format!("{label} has the wrong length"))
}

pub fn decrypt_theme_envelope(
    identity: &ThemeInstanceIdentity,
    envelope: &ProtectedThemeEnvelope,
    expected_theme_id: &str,
    expected_component: &str,
) -> Result<Vec<u8>, String> {
    if !envelope.success || envelope.schema_version != 1 || envelope.algorithm != "AES-256-GCM" {
        return Err("Protected theme package envelope is unsupported".into());
    }
    if !envelope.theme_id.eq_ignore_ascii_case(expected_theme_id)
        || !envelope.component.eq_ignore_ascii_case(expected_component)
        || envelope.instance_id != identity.instance_id
    {
        return Err("Protected theme package is bound to another panel or product".into());
    }
    if envelope.expires_at.saturating_add(60) < now_unix() {
        return Err("Protected theme package unlock has expired".into());
    }
    if envelope.token_id.is_empty() || envelope.token_id.len() > 128 {
        return Err("Protected theme token id is invalid".into());
    }
    if envelope.sha256.len() != 64
        || !envelope
            .sha256
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err("Protected theme package digest is invalid".into());
    }

    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(identity.secret())
        .map_err(|_| "Could not derive protected theme key")?;
    mac.update(b"cpn-theme-envelope-v1\0");
    mac.update(envelope.token_id.as_bytes());
    mac.update(b"\0");
    mac.update(envelope.theme_id.as_bytes());
    mac.update(b"\0");
    mac.update(envelope.component.as_bytes());
    let transport_key = mac.finalize().into_bytes();

    let nonce = decode_fixed::<12>(&envelope.nonce, "Protected theme nonce")?;
    let tag = decode_fixed::<16>(&envelope.tag, "Protected theme authentication tag")?;
    let mut sealed = B64
        .decode(envelope.ciphertext.trim().as_bytes())
        .map_err(|_| "Protected theme ciphertext is invalid".to_string())?;
    sealed.extend_from_slice(&tag);
    let aad = format!(
        "cpn-theme-envelope-v1|{}|{}|{}|{}|{}",
        envelope.theme_id,
        envelope.component,
        envelope.instance_id,
        envelope.expires_at,
        envelope.sha256
    );
    let cipher = Aes256Gcm::new_from_slice(&transport_key)
        .map_err(|_| "Could not initialize theme cipher")?;
    let plain = cipher
        .decrypt(
            &Nonce::from(nonce),
            Payload {
                msg: &sealed,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Protected theme package authentication failed".to_string())?;
    let digest = data_encoding::HEXLOWER.encode(&Sha256::digest(&plain));
    if !digest.eq_ignore_ascii_case(&envelope.sha256) {
        return Err("Protected theme package digest mismatch".into());
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal_for(identity: &ThemeInstanceIdentity, plain: &[u8]) -> ProtectedThemeEnvelope {
        let theme_id = "obsidian-pro";
        let component = "theme";
        let token_id = "test-token-id";
        let expires_at = now_unix().saturating_add(300);
        let sha256 = data_encoding::HEXLOWER.encode(&Sha256::digest(plain));
        let mut mac =
            <HmacSha256 as KeyInit>::new_from_slice(identity.secret()).expect("valid HMAC key");
        mac.update(b"cpn-theme-envelope-v1\0");
        mac.update(token_id.as_bytes());
        mac.update(b"\0");
        mac.update(theme_id.as_bytes());
        mac.update(b"\0");
        mac.update(component.as_bytes());
        let key = mac.finalize().into_bytes();
        let nonce: [u8; 12] = rand::rng().random();
        let aad = format!(
            "cpn-theme-envelope-v1|{theme_id}|{component}|{}|{expires_at}|{sha256}",
            identity.instance_id
        );
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let sealed = cipher
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: plain,
                    aad: aad.as_bytes(),
                },
            )
            .unwrap();
        let split = sealed.len() - 16;
        ProtectedThemeEnvelope {
            success: true,
            schema_version: 1,
            algorithm: "AES-256-GCM".into(),
            theme_id: theme_id.into(),
            component: component.into(),
            instance_id: identity.instance_id.clone(),
            expires_at,
            token_id: token_id.into(),
            sha256,
            nonce: B64.encode(nonce),
            tag: B64.encode(&sealed[split..]),
            ciphertext: B64.encode(&sealed[..split]),
        }
    }

    #[test]
    fn instance_key_is_stable_and_private() {
        let root =
            std::env::temp_dir().join(format!("cpn-theme-instance-test-{}", uuid::Uuid::new_v4()));
        let path = root.join("instance.key");
        let first = load_or_create_theme_instance_at(&path).unwrap();
        let second = load_or_create_theme_instance_at(&path).unwrap();
        assert_eq!(first.instance_id, second.instance_id);
        assert_eq!(first.secret(), second.secret());
        assert_eq!(fs::read(path).unwrap().len(), 32);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn instance_secret_is_not_debugged() {
        let secret: [u8; INSTANCE_KEY_BYTES] = rand::rng().random();
        let identity = ThemeInstanceIdentity {
            instance_id: "a".repeat(64),
            secret,
        };
        let debug = format!("{identity:?}");
        assert!(debug.contains("[redacted]"));
        assert!(!debug.contains(&B64.encode(secret)));
    }

    #[test]
    fn redistributed_envelope_fails_on_another_instance() {
        let licensed = ThemeInstanceIdentity {
            instance_id: "a".repeat(64),
            secret: rand::rng().random(),
        };
        let other = ThemeInstanceIdentity {
            instance_id: "b".repeat(64),
            secret: rand::rng().random(),
        };
        let envelope = seal_for(&licensed, b"paid theme archive");
        assert_eq!(
            decrypt_theme_envelope(&licensed, &envelope, "obsidian-pro", "theme").unwrap(),
            b"paid theme archive"
        );
        assert!(decrypt_theme_envelope(&other, &envelope, "obsidian-pro", "theme").is_err());
    }
}
