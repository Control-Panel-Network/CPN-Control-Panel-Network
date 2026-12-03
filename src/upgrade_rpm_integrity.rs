//! Verify the on-disk `cpn-installer` ELF matches RPM metadata after package apply.
//!
//! Tip/commit paths may stamp only the manifest while `dnf` skips file replace when
//! NEVRA already matches (stale `/usr/bin/cpn-installer`). `rpm -Uvh --replacepkgs`
//! plus post-install checks prevent claiming success on metadata-only updates.

use crate::build_meta;
use crate::paths;
use crate::releases::normalize_version;
use std::path::Path;
use std::process::Command;
use tokio::process::Command as AsyncCommand;

#[derive(Debug, Clone)]
pub struct IntegrityReport {
    pub ok: bool,
    pub rpm_verify_ok: bool,
    pub rpm_verify_detail: String,
    pub disk_version: Option<String>,
    pub rpm_version: Option<String>,
    pub versions_aligned: bool,
    pub summary: String,
}

impl IntegrityReport {
    /// RPM package apply: on-disk files must match the RPM database (`rpm -V`) and version.
    pub fn ok_for_expected(&self, expected: &str) -> bool {
        if !self.rpm_verify_ok {
            return false;
        }
        let want = normalize_version(expected);
        if let Some(disk) = self.disk_version.as_deref() {
            if normalize_version(disk) != want {
                return false;
            }
        } else {
            return false;
        }
        true
    }

    /// Source/prebuilt tip: binary version and embedded commit SHA; `rpm -V` drift is expected.
    pub fn ok_for_tip_source(&self, expected_version: &str, expected_sha: &str) -> bool {
        let want = normalize_version(expected_version);
        let Some(disk) = self.disk_version.as_deref() else {
            return false;
        };
        if normalize_version(disk) != want {
            return false;
        }
        disk_sha_matches_expected(expected_sha)
    }
}

fn disk_sha_matches_expected(expected_sha: &str) -> bool {
    let found = build_meta::sha_embedded_in_binary(installer_path()).unwrap_or_default();
    build_meta::sha_equal(&found, expected_sha)
}

fn installer_path() -> &'static Path {
    Path::new(paths::UNIX_INSTALLER_BIN)
}

pub fn rpm_query_installed_version() -> Option<String> {
    let output = Command::new("rpm")
        .args(["-q", "--qf", "%{VERSION}", "cpn-installer"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if version.is_empty() || version.contains("not installed") {
        None
    } else {
        Some(normalize_version(&version))
    }
}

/// `rpm -V cpn-installer`: empty output means packaged files match the RPM DB.
pub fn rpm_verify_cpn_installer() -> (bool, String) {
    let output = Command::new("rpm").args(["-V", "cpn-installer"]).output();
    let Ok(out) = output else {
        return (
            false,
            "could not run rpm -V cpn-installer (rpm missing?)".into(),
        );
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut lines = Vec::new();
    for line in stdout.lines().chain(stderr.lines()) {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            lines.push(trimmed.to_string());
        }
    }
    if lines.is_empty() && out.status.success() {
        (true, String::new())
    } else if lines.is_empty() {
        (
            false,
            format!(
                "rpm -V cpn-installer exited {} with no detail",
                out.status.code().unwrap_or(-1)
            ),
        )
    } else {
        let detail: String = lines.join("; ");
        let short: String = detail.chars().take(400).collect();
        (false, short)
    }
}

pub fn disk_installer_version() -> Option<String> {
    let path = installer_path();
    build_meta::installed_binary_version_cli(path)
        .or_else(|| build_meta::binary_embedded_package_version(path))
        .map(|value| normalize_version(&value))
}

pub fn assess_integrity(expected_version: Option<&str>) -> IntegrityReport {
    let (rpm_verify_ok, rpm_verify_detail) = rpm_verify_cpn_installer();
    let disk_version = disk_installer_version();
    let rpm_version = rpm_query_installed_version();
    let versions_aligned = match (disk_version.as_deref(), rpm_version.as_deref()) {
        (Some(disk), Some(rpm)) => normalize_version(disk) == normalize_version(rpm),
        _ => false,
    };
    let expected_ok = expected_version.map(|expected| {
        disk_version
            .as_deref()
            .is_some_and(|disk| normalize_version(disk) == normalize_version(expected))
    });
    let ok =
        rpm_verify_ok && versions_aligned && disk_version.is_some() && expected_ok.unwrap_or(true);
    let summary = if ok {
        format!(
            "installer integrity ok (disk {}, rpm {})",
            disk_version.as_deref().unwrap_or("?"),
            rpm_version.as_deref().unwrap_or("?")
        )
    } else {
        let mut parts = Vec::new();
        if !rpm_verify_ok {
            parts.push(format!(
                "rpm -V failed: {}",
                if rpm_verify_detail.is_empty() {
                    "package files differ from RPM database"
                } else {
                    rpm_verify_detail.as_str()
                }
            ));
        }
        if !versions_aligned {
            parts.push(format!(
                "disk binary {:?} vs rpm metadata {:?}",
                disk_version, rpm_version
            ));
        }
        if let Some(expected) = expected_version.filter(|_| expected_ok == Some(false)) {
            parts.push(format!(
                "expected package version {expected} but disk reports {:?}",
                disk_version
            ));
        }
        parts.join("; ")
    };
    IntegrityReport {
        ok,
        rpm_verify_ok,
        rpm_verify_detail,
        disk_version,
        rpm_version,
        versions_aligned,
        summary,
    }
}

pub async fn install_rpm_replacepkgs(rpm_path: &str) -> Result<(), String> {
    let output = AsyncCommand::new("rpm")
        .args(["-Uvh", "--replacepkgs", rpm_path])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .await
        .map_err(|error| format!("rpm --replacepkgs failed: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let detail = if !stderr.trim().is_empty() {
        stderr.trim()
    } else {
        stdout.trim()
    };
    let flat: String = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    Err(if flat.is_empty() {
        "rpm -Uvh --replacepkgs failed".into()
    } else {
        format!(
            "rpm -Uvh --replacepkgs failed: {}",
            flat.chars().take(420).collect::<String>()
        )
    })
}

pub async fn verify_expected_version(expected: &str) -> Result<(), String> {
    let report = assess_integrity(Some(expected));
    if report.ok_for_expected(expected) {
        return Ok(());
    }
    Err(format!(
        "Installer binary on disk does not match release {} after package apply ({})",
        normalize_version(expected),
        report.summary
    ))
}

pub async fn verify_tip_source_after_install(
    expected_version: &str,
    expected_sha: &str,
) -> Result<(), String> {
    let report = assess_integrity(Some(expected_version));
    if report.ok_for_tip_source(expected_version, expected_sha) {
        return Ok(());
    }
    let want = normalize_version(expected_version);
    let mut parts = Vec::new();
    if report
        .disk_version
        .as_deref()
        .map(normalize_version)
        .as_deref()
        != Some(want.as_str())
    {
        parts.push(format!(
            "disk binary version {:?} does not match expected {}",
            report.disk_version, want
        ));
    } else if !disk_sha_matches_expected(expected_sha) {
        parts.push(format!(
            "embedded commit SHA does not match tip {}",
            build_meta::short_sha(expected_sha)
        ));
    }
    if parts.is_empty() {
        parts.push("tip source verify failed (unknown)".into());
    }
    Err(format!(
        "Installer binary does not match tip {} ({}) after source install ({})",
        build_meta::short_sha(expected_sha),
        want,
        parts.join("; ")
    ))
}

pub async fn heal_with_replacepkgs_if_needed(
    rpm_path: &str,
    expected_version: &str,
) -> Result<(), String> {
    let report = assess_integrity(Some(expected_version));
    if report.ok_for_expected(expected_version) {
        return Ok(());
    }
    install_rpm_replacepkgs(rpm_path).await?;
    let after = assess_integrity(Some(expected_version));
    if after.ok_for_expected(expected_version) {
        return Ok(());
    }
    Err(format!(
        "Installer still mismatched after rpm --replacepkgs for {} ({})",
        normalize_version(expected_version),
        after.summary
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_expected_match() {
        let report = IntegrityReport {
            ok: false,
            rpm_verify_ok: true,
            rpm_verify_detail: String::new(),
            disk_version: Some("1.4.15".into()),
            rpm_version: Some("1.4.15".into()),
            versions_aligned: true,
            summary: String::new(),
        };
        assert!(report.ok_for_expected("v1.4.15"));
        assert!(!report.ok_for_expected("1.4.14"));
    }

    #[test]
    fn tip_source_ignores_rpm_verify_when_version_matches() {
        let report = IntegrityReport {
            ok: false,
            rpm_verify_ok: false,
            rpm_verify_detail: "S.5....T. /usr/bin/cpn-installer".into(),
            disk_version: Some("1.4.16".into()),
            rpm_version: Some("1.4.16".into()),
            versions_aligned: false,
            summary: String::new(),
        };
        assert!(!report.ok_for_expected("1.4.16"));
        assert!(!report.ok_for_tip_source("1.4.16", "52996c94c1326d17e7c7c7a79e788cc1bd84070f"));
    }

    #[test]
    fn rpm_path_requires_rpm_verify_ok() {
        let report = IntegrityReport {
            ok: false,
            rpm_verify_ok: false,
            rpm_verify_detail: "drift".into(),
            disk_version: Some("1.4.16".into()),
            rpm_version: Some("1.4.16".into()),
            versions_aligned: true,
            summary: String::new(),
        };
        assert!(!report.ok_for_expected("1.4.16"));
    }

    #[cfg(unix)]
    #[test]
    fn assess_does_not_panic_without_rpm() {
        let _ = assess_integrity(None);
    }
}
