use crate::releases::CpnRelease;
use serde::{Deserialize, Deserializer, Serialize};

const MAX_BOOTSTRAP_TOKEN_CHARS: usize = 128;

pub fn deserialize_capped_token<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = String::deserialize(deserializer)?;
    if value.len() > MAX_BOOTSTRAP_TOKEN_CHARS {
        return Err(serde::de::Error::custom("token too long"));
    }
    if !value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err(serde::de::Error::custom("token has invalid characters"));
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerEngine {
    Openlitespeed,
    Nginx,
    Caddy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MailSystem {
    Snappymail,
    Roundcube,
    Thunderbird,
    Tachyon,
    Nextsnapmail,
    Sogo,
}

/// Database engine installed with the web server stage (default: MariaDB).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseEngine {
    /// MariaDB (MySQL-compatible). Legacy JSON/CLI value `mysql` deserializes here.
    #[default]
    #[serde(alias = "mysql")]
    Mariadb,
    /// Skip installing a local database engine.
    None,
}

impl DatabaseEngine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mariadb => "MariaDB",
            Self::None => "None",
        }
    }

    pub fn parse_cli(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mariadb" | "maria" | "mysql" => Ok(Self::Mariadb),
            "none" | "skip" | "off" => Ok(Self::None),
            other => Err(format!(
                "Unknown database `{other}`. Use: mariadb (default), or none. (Legacy `mysql` maps to MariaDB.)"
            )),
        }
    }
}

fn default_install_phpmyadmin() -> bool {
    true
}

impl MailSystem {
    pub fn label(self) -> &'static str {
        match self {
            Self::Snappymail => "SnappyMail",
            Self::Roundcube => "Roundcube",
            Self::Thunderbird => "Thunderbird",
            Self::Tachyon => "Tachyon",
            Self::Nextsnapmail => "NextSnapMail",
            Self::Sogo => "SOGo",
        }
    }
}

impl ServerEngine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Openlitespeed => "OpenLiteSpeed",
            Self::Nginx => "Nginx",
            Self::Caddy => "Caddy",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvironmentInfo {
    pub is_vps: bool,
    /// True when running inside Docker, Podman, or another container runtime.
    pub is_container: bool,
    pub virtualization: Option<String>,
    pub firewall: Option<String>,
    pub port: u16,
    pub addresses: Vec<String>,
    /// Guest OS pretty name (e.g. AlmaLinux 9.6). Safe for support reports.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_pretty_name: Option<String>,
    /// CPU architecture (e.g. x86_64).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    /// Kernel release when available (`uname -r`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordPolicy {
    pub min_length: u8,
    pub require_special: bool,
    pub require_uppercase: bool,
    pub require_number: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountPublic {
    pub username: String,
    pub recovery_email: String,
    pub configured: bool,
    /// True when the account is deactivated and cannot sign in.
    #[serde(default)]
    pub disabled: bool,
    /// empty/`user`, `reseller`, or `subuser` (owner/admin is not stored here).
    #[serde(default)]
    pub role: String,
    /// Parent reseller username when jailed under a reseller hierarchy.
    #[serde(default)]
    pub parent_reseller: String,
    /// Parent panel owner when this account is a sub-user.
    #[serde(default)]
    pub parent_owner: String,
}

/// Safe SMTP summary for `/api/status` (no passwords or SMTP usernames).
#[derive(Debug, Clone, Serialize)]
pub struct SmtpStatusPublic {
    pub configured: bool,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub tls_mode: Option<String>,
    pub from_address: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MailReleaseInfo {
    pub id: String,
    pub label: String,
    pub version: String,
    /// ISO date `YYYY-MM-DD` for UI formatting.
    pub released_on: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MaintenanceAction {
    Upgrade,
    Downgrade,
    Repair,
    ConfigOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceRequest {
    pub action: MaintenanceAction,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub confirm_downgrade: bool,
    #[serde(default)]
    pub reset_data: bool,
    /// Required by HTTP `/api/maintenance` so accidental single-click POSTs are rejected.
    /// CLI and in-process callers should set this to true when intentional.
    #[serde(default)]
    pub confirm_execute: bool,
    /// Opt-in: refresh CPN-managed Docker compose/stacks during upgrade (`--bypass`).
    /// Default false: never rebuild/recreate user or CPN docker stacks automatically.
    #[serde(default)]
    pub bypass_docker: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MaintenancePlan {
    pub action: MaintenanceAction,
    pub target_version: String,
    pub overwrite_paths: Vec<String>,
    pub preserve_paths: Vec<String>,
    pub reset_data: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MaintenanceInfo {
    pub existing_install: bool,
    pub installed_version: String,
    pub running_version: String,
    pub latest_version: Option<String>,
    pub latest_tag: Option<String>,
    pub update_available: bool,
    pub downgrade_possible: bool,
    pub repo: String,
    pub source: String,
    pub releases: Vec<CpnRelease>,
    pub has_manifest: bool,
    pub has_bootstrap: bool,
    pub plan: Option<MaintenancePlan>,
    pub check_error: Option<String>,
    /// When the installed package was last installed/upgraded (unix seconds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at_unix: Option<u64>,
    /// Provenance for `installed_at_unix`: `manifest`, `lab-deploy-meta`, or `rpm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_at_source: Option<String>,
    /// Installed package UI color: `current` (green), `update_available` (orange), `stale_behind` (red).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_package_color: Option<String>,
    #[serde(default)]
    pub from_cache: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_age_secs: Option<u64>,
    #[serde(default)]
    pub rate_limited: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_note: Option<String>,
    #[serde(default)]
    pub using_fork: bool,
    #[serde(default)]
    pub token_configured: bool,
    pub upstream_repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream_latest_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream_latest_tag: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_sha_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_tip_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_tip_short: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable_tip_label: Option<String>,
    #[serde(default)]
    pub stable_update_available: bool,
    #[serde(default)]
    pub release_update_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_check_error: Option<String>,
    /// False when `rpm -V` or on-disk `--version` diverges from packaged metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installer_integrity_ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installer_integrity_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallerStatus {
    pub phase: &'static str,
    pub progress: u8,
    pub message: String,
    pub selected_server: Option<ServerEngine>,
    pub selected_mail: Option<MailSystem>,
    pub environment: Option<EnvironmentInfo>,
    pub error: Option<String>,
    pub language: String,
    /// Active installer HTTP listen port (bind port for this process).
    pub listen_port: u16,
    /// Optional panel hostname / subdomain for HTTPS login without a port in the URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_hostname: Option<String>,
    /// Optional external base URL for emails/browsers (scheme+host[:port]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_public_url: Option<String>,
    /// Public summary of an in-progress old-port migration (redirect or deny).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port_migration: Option<crate::panel_network::PortMigrationPublic>,
    /// Suggested public base URL (external URL, hostname, or loopback:port).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_base_url: Option<String>,
    pub account: Option<AccountPublic>,
    pub password_policy: PasswordPolicy,
    pub panel_login_path: String,
    pub panel_login_url: Option<String>,
    pub version: String,
    /// True after the web server install finished successfully at least once.
    pub server_ready: bool,
    pub mail_client_ready: bool,
    pub mail_backend_ready: bool,
    pub external_ports_configured: bool,
    pub access_note: Option<String>,
    pub mail_releases: Vec<MailReleaseInfo>,
    /// Outbound SMTP presence only; never includes passwords.
    pub smtp: Option<SmtpStatusPublic>,
    pub maintenance: Option<MaintenanceInfo>,
    /// True when a detached panel reload was scheduled after upgrade/repair.
    #[serde(default)]
    pub restart_scheduled: bool,
    /// Other hosting panels detected on this host (CyberPanel id=classic, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foreign_panels: Vec<crate::foreign_panel::install_intent::ForeignPanelPublic>,
    /// Operator install path when a foreign panel is present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_path: Option<crate::foreign_panel::install_intent::InstallPathMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_path_target_id: Option<String>,
}

impl Default for InstallerStatus {
    fn default() -> Self {
        Self {
            phase: "preparing",
            progress: 0,
            message: "Preparing the installer...".into(),
            selected_server: None,
            selected_mail: None,
            environment: None,
            error: None,
            language: "en".into(),
            listen_port: crate::listen_port::DEFAULT_PORT,
            panel_hostname: None,
            panel_public_url: None,
            port_migration: None,
            public_base_url: None,
            account: None,
            password_policy: PasswordPolicy {
                min_length: 8,
                require_special: false,
                require_uppercase: true,
                require_number: true,
            },
            panel_login_path: "/login".into(),
            panel_login_url: None,
            version: env!("CARGO_PKG_VERSION").into(),
            server_ready: false,
            mail_client_ready: false,
            mail_backend_ready: false,
            external_ports_configured: false,
            access_note: None,
            mail_releases: Vec::new(),
            smtp: None,
            maintenance: None,
            restart_scheduled: false,
            foreign_panels: Vec::new(),
            install_path: None,
            install_path_target_id: None,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct InstallPathRequest {
    pub mode: crate::foreign_panel::install_intent::InstallPathMode,
    #[serde(default)]
    pub target_panel_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum InstallerEvent {
    Snapshot { status: InstallerStatus },
    Progress { status: InstallerStatus },
    Log { line: String, level: &'static str },
    Completed { status: InstallerStatus },
    Error { status: InstallerStatus },
}

#[derive(Debug, Deserialize)]
pub struct InstallRequest {
    pub server: ServerEngine,
    /// Explicit reinstall/migrate when a server is already ready (issue #20).
    #[serde(default)]
    pub force_reinstall: bool,
    /// Local database engine. Defaults to MariaDB when omitted.
    #[serde(default)]
    pub database: DatabaseEngine,
    /// Install phpMyAdmin packages (default true). Ignored only when false.
    #[serde(default = "default_install_phpmyadmin")]
    pub install_phpmyadmin: bool,
    /// Optional Nginx front + unique internal IP per domain (OLS origin may relax public :80/:443).
    #[serde(default)]
    pub enable_proxy_front: bool,
    /// PHP major.minor to enable (`8.6`, `8.5`, `8.4`, `8.3`, `8.2`) or `auto` for preferred 8.6 on EL9+.
    #[serde(default)]
    pub php_version: Option<String>,
    /// `minimal` = high-level progress only; `full` = stream package-manager output (default).
    #[serde(default)]
    pub install_log_detail: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MailInstallRequest {
    pub mail: MailSystem,
    /// Explicit mail swap when mail is already installed (issue #20).
    #[serde(default)]
    pub force_reinstall: bool,
}

#[derive(Debug, Deserialize)]
pub struct AccountSetupRequest {
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub generate_password: bool,
    pub recovery_email: String,
    pub password_policy: Option<PasswordPolicy>,
    pub language: Option<String>,
    /// Optional outbound SMTP settings saved under the CPN data directory (`smtp.json`).
    pub smtp: Option<crate::smtp_settings::SmtpSetupInput>,
    /// When true and SMTP is configured, email the username (and login URL) after setup.
    #[serde(default)]
    pub send_username_email: bool,
    /// Opt-in only: include the plaintext password in the setup email.
    #[serde(default)]
    pub include_password_in_email: bool,
}

#[derive(Debug, Deserialize)]
pub struct LanguageRequest {
    pub language: String,
}

#[derive(Debug, Deserialize)]
pub struct ListenPortRequest {
    pub port: u16,
    /// Required when `port` differs from the current bind port.
    /// Values: `redirect_1m`, `redirect_3m`, `deny`.
    #[serde(default)]
    pub old_port_policy: Option<String>,
    /// Set panel hostname/subdomain. Empty string clears it. Omit to leave unchanged.
    #[serde(default)]
    pub panel_hostname: Option<String>,
    /// Set external panel base URL (scheme+host[:port]). Empty clears. Omit to leave unchanged.
    #[serde(default)]
    pub panel_public_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TokenQuery {
    /// Optional when the installer session cookie or Authorization header is set (issue #1).
    #[serde(default)]
    pub token: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)] // Reserved for endpoints that accept optional ?token=
pub struct OptionalTokenQuery {
    pub token: Option<String>,
    /// Post-login return path (validated server-side; relative panel paths only).
    #[serde(default)]
    pub next: Option<String>,
    /// Short auth error code shown on the login form (for example `mfa_session_expired`).
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SessionBootstrapRequest {
    /// Installer bootstrap token (server-issued; reject oversized bodies early).
    #[serde(deserialize_with = "deserialize_capped_token")]
    pub token: String,
}
