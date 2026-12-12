//! Ensure ACME certbot is installed and on PATH (Alma/RHEL dnf or Debian apt).

use std::process::{Command, Stdio};

fn certbot_version_ok(bin: &str, prefix_args: &[&str]) -> bool {
    let output = Command::new(bin)
        .args(prefix_args)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(o) if o.status.success() => true,
        Ok(_) => false,
        Err(_) => false,
    }
}

/// True when certbot (or `python3 -m certbot`) runs `--version` successfully.
pub fn certbot_available() -> bool {
    certbot_version_ok("certbot", &[]) || certbot_version_ok("python3", &["-m", "certbot"])
}

/// Executable and prefix args for [`crate::panel_ops_ssl_le::run_certbot`].
pub fn certbot_command() -> (&'static str, Vec<String>) {
    if certbot_version_ok("certbot", &[]) {
        ("certbot", Vec::new())
    } else if certbot_version_ok("python3", &["-m", "certbot"]) {
        (
            "python3",
            vec!["-m".into(), "certbot".into()],
        )
    } else {
        ("certbot", Vec::new())
    }
}

fn run_install(bin: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Failed to run {bin}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&output.stderr);
    let out = String::from_utf8_lossy(&output.stdout);
    Err(format!(
        "{bin} install failed: {} {}",
        out.chars().take(200).collect::<String>(),
        err.chars().take(200).collect::<String>()
    ))
}

#[cfg(not(windows))]
fn heal_certbot_python_deps() -> Result<(), String> {
    if certbot_available() {
        return Ok(());
    }
    if Command::new("dnf")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        let _ = run_install(
            "dnf",
            &["-y", "install", "python3-distro", "python3-certbot"],
        );
    } else if Command::new("apt-get")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        let _ = run_install("apt-get", &["install", "-y", "python3-distro", "certbot"]);
    }
    Ok(())
}

/// Install certbot (and Cloudflare DNS plugin when available) if missing.
pub fn ensure_certbot_on_path() -> Result<String, String> {
    if certbot_available() {
        return Ok("certbot already on PATH".into());
    }
    #[cfg(windows)]
    {
        Err(
            "certbot is not installed. On Windows labs, install certbot manually or issue SSL on the Linux panel host."
                .into(),
        )
    }
    #[cfg(not(windows))]
    {
        if Command::new("dnf")
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            let _ = run_install(
                "dnf",
                &[
                    "-y",
                    "install",
                    "certbot",
                    "python3-distro",
                    "python3-certbot",
                    "python3-certbot-dns-cloudflare",
                ],
            );
            if !certbot_available() {
                run_install("dnf", &["-y", "install", "certbot"])?;
            }
        } else if Command::new("apt-get")
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            let _ = run_install(
                "apt-get",
                &["install", "-y", "certbot", "python3-certbot-dns-cloudflare"],
            );
            if !certbot_available() {
                run_install("apt-get", &["install", "-y", "certbot"])?;
            }
        } else {
            return Err("No dnf/apt-get available to install certbot".into());
        }
        heal_certbot_python_deps()?;
        if certbot_available() {
            Ok("Installed certbot onto PATH".into())
        } else {
            Err(
                "certbot still missing or broken after package install (check python3-distro and certbot packages)"
                    .into(),
            )
        }
    }
}