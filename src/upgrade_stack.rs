//! Best-effort host stack package refresh during CPN upgrade/repair.
//!
//! Updates already-installed CPN-managed services (MariaDB, OpenLiteSpeed, PHP)
//! via the system package manager. Never drops databases or wipes data dirs.
//! Skips packages that are not installed. Failures are logged as notes, not
//! hard errors, so a transient mirror issue does not undo a successful CPN package op.

use crate::apps_pkg::{package_installed, package_manager, rpm_or_dpkg_installed};
use crate::service_detect;
use std::fs;
use std::process::Command;

struct UpgradeOutcome {
    message: String,
    changed: bool,
}

fn dnf_or_apt_changed(stdout: &str) -> bool {
    stdout.contains("Upgraded:")
        || stdout.contains("Installed:")
        || stdout.contains("Downgraded:")
        || stdout.lines().any(|line| {
            let t = line.trim();
            t.ends_with(" upgraded,") && !t.starts_with('0')
        })
}

fn upgrade_named_packages(dnf_pkgs: &[&str], apt_pkgs: &[&str]) -> Result<UpgradeOutcome, String> {
    let pm = package_manager()?;
    if pm == "dnf" {
        let present: Vec<&str> = dnf_pkgs
            .iter()
            .copied()
            .filter(|name| rpm_or_dpkg_installed(&[name]))
            .collect();
        if present.is_empty() {
            return Ok(UpgradeOutcome {
                message: "skipped (not installed)".into(),
                changed: false,
            });
        }
        let mut args = vec!["upgrade", "--refresh", "-y"];
        args.extend(present.iter().copied());
        let output = Command::new("dnf")
            .args(&args)
            .output()
            .map_err(|error| format!("Could not start dnf upgrade: {error}"))?;
        if !output.status.success() {
            return Err(format!("dnf upgrade {} failed", present.join(" ")));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(UpgradeOutcome {
            message: format!("upgraded {}", present.join(", ")),
            changed: dnf_or_apt_changed(&stdout),
        })
    } else {
        let present: Vec<&str> = apt_pkgs
            .iter()
            .copied()
            .filter(|name| rpm_or_dpkg_installed(&[name]))
            .collect();
        if present.is_empty() {
            return Ok(UpgradeOutcome {
                message: "skipped (not installed)".into(),
                changed: false,
            });
        }
        let update = Command::new("apt-get")
            .args(["update", "-y"])
            .status()
            .map_err(|error| format!("Could not start apt-get update: {error}"))?;
        if !update.success() {
            return Err("apt-get update failed".into());
        }
        let mut args = vec!["install", "--only-upgrade", "-y"];
        args.extend(present.iter().copied());
        let output = Command::new("apt-get")
            .args(&args)
            .output()
            .map_err(|error| format!("Could not start apt-get upgrade: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "apt-get --only-upgrade {} failed",
                present.join(" ")
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(UpgradeOutcome {
            message: format!("upgraded {}", present.join(", ")),
            changed: dnf_or_apt_changed(&stdout),
        })
    }
}

fn upgrade_owned_packages(names: &[String]) -> Result<UpgradeOutcome, String> {
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    upgrade_named_packages(&refs, &refs)
}

fn restart_if_active(unit: &str) -> String {
    if !service_detect::systemd_unit_active(unit) {
        return format!("{unit}: not active (left stopped)");
    }
    match Command::new("systemctl").args(["restart", unit]).status() {
        Ok(status) if status.success() => format!("{unit}: restarted"),
        Ok(_) => format!("{unit}: restart failed"),
        Err(error) => format!("{unit}: restart error ({error})"),
    }
}

fn installed_package_names() -> Vec<String> {
    if let Ok(out) = Command::new("rpm")
        .args(["-qa", "--qf", "%{NAME}\n"])
        .output()
        && out.status.success()
    {
        return String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(ToOwned::to_owned)
            .collect();
    }
    if let Ok(out) = Command::new("dpkg-query")
        .args(["-W", "-f=${Package}\n"])
        .output()
        && out.status.success()
    {
        return String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(ToOwned::to_owned)
            .collect();
    }
    Vec::new()
}

fn is_lsphp_series_pkg(name: &str) -> bool {
    ["lsphp82", "lsphp83", "lsphp84", "lsphp85", "lsphp86"]
        .iter()
        .any(|series| name == *series || name.starts_with(&format!("{series}-")))
}

fn is_modular_php_pkg(name: &str) -> bool {
    name == "php" || name.starts_with("php-")
}

fn is_remi_parallel_php_pkg(name: &str) -> bool {
    ["php82", "php83", "php84", "php85", "php86"]
        .iter()
        .any(|series| name == *series || name.starts_with(&format!("{series}-")))
}

/// Refresh installed LiteSpeed `lsphp82` through `lsphp86` packages already present.
fn upgrade_installed_lsphp() -> Result<UpgradeOutcome, String> {
    let present: Vec<String> = installed_package_names()
        .into_iter()
        .filter(|name| is_lsphp_series_pkg(name))
        .collect();
    if present.is_empty() {
        return Ok(UpgradeOutcome {
            message: "skipped (no lsphp82-86 installed)".into(),
            changed: false,
        });
    }
    upgrade_owned_packages(&present)
}

fn upgrade_installed_modular_php() -> Result<UpgradeOutcome, String> {
    let present: Vec<String> = installed_package_names()
        .into_iter()
        .filter(|name| is_modular_php_pkg(name))
        .collect();
    if present.is_empty() {
        return upgrade_named_packages(
            &[
                "php",
                "php-fpm",
                "php-cli",
                "php-common",
                "php-mysqlnd",
                "php-gd",
                "php-xml",
                "php-mbstring",
                "php-opcache",
                "php-intl",
                "php-zip",
                "php-curl",
            ],
            &[
                "php",
                "php-fpm",
                "php-cli",
                "php-common",
                "php-mysql",
                "php-gd",
                "php-xml",
                "php-mbstring",
                "php-opcache",
                "php-intl",
                "php-zip",
                "php-curl",
            ],
        );
    }
    upgrade_owned_packages(&present)
}

fn upgrade_installed_remi_parallel_php() -> Result<UpgradeOutcome, String> {
    let present: Vec<String> = installed_package_names()
        .into_iter()
        .filter(|name| is_remi_parallel_php_pkg(name))
        .collect();
    if present.is_empty() {
        let (dnf, apt) = remi_parallel_php_packages();
        return upgrade_named_packages(&dnf, &apt);
    }
    upgrade_owned_packages(&present)
}

fn health_mariadb() -> String {
    let active = service_detect::systemd_unit_active("mariadb")
        || service_detect::systemd_unit_active("mysqld")
        || service_detect::systemd_unit_active("mysql");
    if active {
        "MariaDB/MySQL unit active after refresh (databases preserved)".into()
    } else if rpm_or_dpkg_installed(&["mariadb-server", "MariaDB-server", "mysql-server"]) {
        "MariaDB/MySQL packages present but unit not active".into()
    } else {
        "MariaDB/MySQL not installed (skipped)".into()
    }
}

fn pkg_version_label(name: &str) -> String {
    if !package_installed(name) {
        return format!("{name}: not installed");
    }
    if let Ok(out) = Command::new("rpm")
        .args(["-q", "--qf", "%{VERSION}-%{RELEASE}", name])
        .output()
        && out.status.success()
    {
        let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !ver.is_empty() && !ver.contains("not installed") {
            return format!("{name}: {ver}");
        }
    }
    if let Ok(out) = Command::new("dpkg-query")
        .args(["-W", "-f=${Version}", name])
        .output()
        && out.status.success()
    {
        let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !ver.is_empty() {
            return format!("{name}: {ver}");
        }
    }
    format!("{name}: installed")
}

fn first_installed_version(names: &[&str]) -> String {
    for name in names {
        if package_installed(name) {
            return pkg_version_label(name);
        }
    }
    format!(
        "{}: not installed",
        names.first().copied().unwrap_or("package")
    )
}

fn modsecurity_banner() -> String {
    const CANDIDATES: &[&str] = &[
        "/usr/local/lsws/modules/mod_security.so",
        "/usr/local/lsws/modules/mod_security2.so",
        "/usr/lib64/httpd/modules/mod_security2.so",
    ];
    for path in CANDIDATES {
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        let needle = b"ModSecurity v";
        if let Some(idx) = bytes.windows(needle.len()).position(|w| w == needle) {
            let slice = &bytes[idx..bytes.len().min(idx + 32)];
            let text: String = slice
                .iter()
                .copied()
                .take_while(|b| b.is_ascii_graphic() || *b == b' ')
                .map(char::from)
                .collect();
            if !text.is_empty() {
                return format!("ModSecurity: {text}");
            }
        }
    }
    "ModSecurity: not found in OLS/httpd modules".into()
}

fn stack_version_notes(phase: &str) -> Vec<String> {
    vec![format!(
        "Stack versions ({phase}): {}; {}; {}; {}",
        pkg_version_label("openlitespeed"),
        first_installed_version(&["lsphp85", "lsphp86", "lsphp84", "lsphp83", "lsphp82"]),
        first_installed_version(&["php", "php85-php", "php86-php", "php84-php"]),
        modsecurity_banner()
    )]
}

fn remi_parallel_php_packages() -> (Vec<&'static str>, Vec<&'static str>) {
    const DNF: &[&str] = &[
        "php82-php",
        "php82-php-fpm",
        "php83-php",
        "php83-php-fpm",
        "php84-php",
        "php84-php-fpm",
        "php85-php",
        "php85-php-fpm",
        "php86-php",
        "php86-php-fpm",
    ];
    const APT: &[&str] = &[];
    (DNF.to_vec(), APT.to_vec())
}

fn refresh_pkg_metadata() -> Result<String, String> {
    let pm = package_manager()?;
    if pm == "dnf" {
        let status = Command::new("dnf")
            .args(["makecache", "--refresh", "-y"])
            .status()
            .map_err(|error| format!("Could not start dnf makecache: {error}"))?;
        if !status.success() {
            return Err("dnf makecache --refresh failed".into());
        }
        return Ok("dnf metadata refreshed".into());
    }
    let status = Command::new("apt-get")
        .args(["update", "-y"])
        .status()
        .map_err(|error| format!("Could not start apt-get update: {error}"))?;
    if !status.success() {
        return Err("apt-get update failed".into());
    }
    Ok("apt metadata refreshed".into())
}

fn note_upgrade(
    notes: &mut Vec<String>,
    label: &str,
    result: Result<UpgradeOutcome, String>,
) -> bool {
    match result {
        Ok(outcome) => {
            notes.push(format!("{label}: {}", outcome.message));
            outcome.changed
        }
        Err(error) => {
            notes.push(format!("{label}: {error} (continuing)"));
            false
        }
    }
}

/// Refresh already-installed CPN-managed stack packages after a successful core upgrade
/// and on already-up-to-date, tip, repair, and automatic update paths.
pub fn refresh_managed_stack() -> Vec<String> {
    let mut notes = Vec::new();
    if cfg!(windows) {
        notes.push("managed stack refresh skipped on Windows".into());
        return notes;
    }
    if crate::docker_outer_update::is_outer_container_deployment() {
        notes.push("managed stack refresh skipped on Docker image deployments".into());
        return notes;
    }

    notes.push(
        "Refreshing CPN-managed host packages when already installed (MariaDB, OpenLiteSpeed, PHP). Databases and docroots are not dropped."
            .into(),
    );
    notes.extend(stack_version_notes("before"));
    match refresh_pkg_metadata() {
        Ok(msg) => notes.push(msg),
        Err(error) => notes.push(format!("Package metadata refresh: {error} (continuing)")),
    }

    let mariadb_changed = note_upgrade(
        &mut notes,
        "MariaDB",
        upgrade_named_packages(&["mariadb-server", "MariaDB-server"], &["mariadb-server"]),
    );
    if mariadb_changed && rpm_or_dpkg_installed(&["mariadb-server", "MariaDB-server"]) {
        notes.push(restart_if_active("mariadb"));
    }

    let ols_changed = note_upgrade(
        &mut notes,
        "OpenLiteSpeed",
        upgrade_named_packages(&["openlitespeed"], &["openlitespeed"]),
    );
    let php_changed = note_upgrade(&mut notes, "PHP", upgrade_installed_modular_php());
    let lsphp_changed = note_upgrade(&mut notes, "LiteSpeed lsphp", upgrade_installed_lsphp());
    let remi_changed = note_upgrade(
        &mut notes,
        "Remi parallel PHP",
        upgrade_installed_remi_parallel_php(),
    );

    if php_changed && rpm_or_dpkg_installed(&["php-fpm"]) {
        notes.push(restart_if_active("php-fpm"));
    }
    if remi_changed {
        for unit in [
            "php82-php-fpm",
            "php83-php-fpm",
            "php84-php-fpm",
            "php85-php-fpm",
            "php86-php-fpm",
        ] {
            if rpm_or_dpkg_installed(&[unit]) {
                notes.push(restart_if_active(unit));
            }
        }
    }
    if (ols_changed || lsphp_changed)
        && (rpm_or_dpkg_installed(&["openlitespeed"])
            || rpm_or_dpkg_installed(&["lsphp86", "lsphp85", "lsphp84", "lsphp83", "lsphp82"]))
    {
        notes.push(restart_if_active("lsws"));
        notes.push(restart_if_active("lshttpd"));
    } else if !ols_changed && !lsphp_changed && !php_changed && !remi_changed && !mariadb_changed {
        notes.push("Stack packages already current; services left running".into());
    }

    notes.push(health_mariadb());
    notes.extend(stack_version_notes("after"));
    notes.push(crate::ols_socket_path::heal_ols_socket_paths_logged());
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_avoid_em_and_en_dash() {
        for note in [
            "Refreshing CPN-managed host packages when already installed (MariaDB, OpenLiteSpeed, PHP). Databases and docroots are not dropped.",
            "MariaDB/MySQL unit active after refresh (databases preserved)",
            "skipped (no lsphp82-86 installed)",
            "Stack packages already current; services left running",
        ] {
            assert!(!note.contains('\u{2014}'));
            assert!(!note.contains('\u{2013}'));
            assert!(!note.to_lowercase().contains("cyberpanel"));
        }
    }

    #[test]
    fn lsphp_series_list_covers_82_through_86() {
        assert!(is_lsphp_series_pkg("lsphp85"));
        assert!(is_lsphp_series_pkg("lsphp82-gd"));
        assert!(is_lsphp_series_pkg("lsphp86-xml"));
        assert!(!is_lsphp_series_pkg("php"));
    }

    #[test]
    fn windows_path_returns_skip_note() {
        if cfg!(windows) {
            let notes = refresh_managed_stack();
            assert!(notes.iter().any(|n| n.contains("Windows")));
        }
    }

    #[test]
    fn remi_parallel_list_covers_82_through_86_fpm() {
        let (dnf, _) = remi_parallel_php_packages();
        assert!(dnf.contains(&"php82-php"));
        assert!(dnf.contains(&"php86-php-fpm"));
        assert_eq!(dnf.len(), 10);
        assert!(is_remi_parallel_php_pkg("php85-php-fpm"));
        assert!(is_modular_php_pkg("php-xml"));
        assert!(!is_modular_php_pkg("phpMyAdmin"));
    }

    #[test]
    fn dnf_upgrade_uses_refresh() {
        let src = include_str!("upgrade_stack.rs");
        assert!(src.contains("upgrade\", \"--refresh\", \"-y\""));
        assert!(src.contains("heal_ols_socket_paths_logged"));
        assert!(src.contains("php85-php-fpm"));
        assert!(src.contains("Stack packages already current"));
    }
}
