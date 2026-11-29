//! Website registry JSON under `$CPN_DATA_DIR/sites/` plus document roots on disk.
//!
//! # Path convention
//!
//! - Primary domain `example.com`:
//!   - Home: `/home/example.com/`
//!   - Docroot: `/home/example.com/public_html/`
//! - Subdomain `blog.example.com` (parent site `example.com` must already exist):
//!   - Home: `/home/example.com/blog.example.com/`
//!   - Docroot: `/home/example.com/blog.example.com/public_html/`
//! - Provider / multi-label public-suffix FQDNs (for example `vmi123.contaboserver.net`,
//!   `shop.example.co.uk`) are first-class apex sites under `/home/<fqdn>/`, not nested
//!   under the provider suffix (`contaboserver.net`, `co.uk`).
//!
//! # Ownership (CPN website Unix account)
//!
//! Each primary website gets a **CPN-managed website Unix account** (not `root`,
//! not the panel login name). Site home and `public_html` are owned
//! `siteuser:siteuser` (same uid/gid account as user and group) mode `0755`.
//! Subdomains inherit the parent's Unix account. Create fails if chown/chmod
//! verification fails when running as root. Jailed OpenSSH SFTP uses a separate
//! root-owned jail under `/var/lib/cpn/sftp-jails/` and must not reset website
//! homes to `root:root`. Never world-writable modes.
//!
//! Machine-readable records stay under `/var/lib/cpn/sites/<domain>.json` (or
//! `$CPN_DATA_DIR/sites/`) and point at `docroot`. Override the hosting home root
//! with `CPN_SITES_HOME` (labs and unit tests).
//!
//! Vhost wiring is applied later by panel recipes (`vhost_wired=false` until then).

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::account::{data_dir, now_unix};
use crate::panel_ops_ssl_provider::{
    SiteSslSettings, SslProvider, initial_provider_for_new_site, load_ssl_defaults,
};

const SCHEMA_VERSION: u32 = 7;

/// Who last suspended the site (drives which suspend message is shown).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuspendActor {
    /// CPN panel admin: always use global default message.
    Admin,
    /// Website owner (or non-admin grantee): use per-site message.
    Owner,
}

/// How mail-related DNS is published when mail support is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MailDnsMode {
    /// Local Postfix/Dovecot with `mail.<domain>` MX/A plus CPN SPF/DKIM/DMARC.
    #[default]
    Host,
    /// Cloudflare Email Routing MX/SPF/DKIM (no host `mail.<domain>` MX fight).
    CloudflareEmailRouting,
}

impl MailDnsMode {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cloudflare_email_routing" | "cloudflare" | "routing" | "cf_routing" => {
                Self::CloudflareEmailRouting
            }
            _ => Self::Host,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Host => "host",
            Self::CloudflareEmailRouting => "cloudflare_email_routing",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Host => "Host mail",
            Self::CloudflareEmailRouting => "Cloudflare Email Routing",
        }
    }
}

/// Legacy site JSON without `mail_support` keeps mail on (prior always-on DNS).
fn default_mail_support_on() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteRecord {
    pub schema_version: u32,
    pub domain: String,
    pub owner: String,
    pub docroot: String,
    pub enabled: bool,
    /// Optional engine hint (`openlitespeed`, `nginx`, `caddy`).
    pub engine: Option<String>,
    pub notes: String,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    /// True until a future release writes real vhost files for this domain.
    pub vhost_wired: bool,
    /// Per-domain SSL provider and renewal state (never account-wide).
    #[serde(default)]
    pub ssl: SiteSslSettings,
    /// Unique internal IPv4 when Nginx front / proxy-front mode is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_ip: Option<String>,
    /// Owner-editable suspend copy (Markdown). Used only when `suspended_by` is Owner.
    #[serde(default)]
    pub owner_suspend_message: String,
    /// Set on suspend; cleared on resume. Missing on legacy records → treat as Admin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspended_by: Option<SuspendActor>,
    /// Preferred PHP major.minor for this site (from install default when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub php_version: Option<String>,
    /// Extra hostnames (ServerAlias / OLS map) served by this site.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// When set, this site is a staging clone of the production FQDN.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staging_of: Option<String>,
    /// CPN website Unix account (`user:group` owner for the site home/docroot).
    /// Not the panel login; never `root`. Subdomains usually share the parent account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unix_user: Option<String>,
    /// When false, skip mail DNS (SPF/DKIM/DMARC/`mail.<domain>`) for this site.
    /// New sub-domains default off; apex sites default on. Missing legacy field → on.
    #[serde(default = "default_mail_support_on")]
    pub mail_support: bool,
    /// Host mail vs Cloudflare Email Routing DNS plans when `mail_support` is on.
    #[serde(default)]
    pub mail_dns_mode: MailDnsMode,
}

#[derive(Debug, Clone, Default)]
pub struct SiteModify {
    pub owner: Option<String>,
    pub docroot: Option<String>,
    pub enabled: Option<bool>,
    pub engine: Option<String>,
    pub notes: Option<String>,
    pub ssl_provider: Option<SslProvider>,
    pub ssl_include_subdomains_on_cert: Option<bool>,
    pub ssl: Option<SiteSslSettings>,
    pub owner_suspend_message: Option<String>,
    /// `Some(None)` clears; `Some(Some(actor))` sets; `None` leaves unchanged.
    pub suspended_by: Option<Option<SuspendActor>>,
    pub php_version: Option<String>,
    pub vhost_wired: Option<bool>,
    /// Replace the full alias list when `Some`.
    pub aliases: Option<Vec<String>>,
    /// `Some(None)` clears staging link; `Some(Some(fqdn))` sets production source.
    pub staging_of: Option<Option<String>>,
    /// Replace the website Unix account when `Some`.
    pub unix_user: Option<Option<String>>,
    pub mail_support: Option<bool>,
    pub mail_dns_mode: Option<MailDnsMode>,
}

fn sites_dir() -> PathBuf {
    data_dir().join("sites")
}

/// Root under which domain homes are created (`/home` on Unix by default).
pub fn hosting_home_root() -> PathBuf {
    if let Ok(value) = std::env::var("CPN_SITES_HOME") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(unix)]
    {
        PathBuf::from("/home")
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(r"C:\CPN\SitesHome")
    }
}

fn has_control_chars(value: &str) -> bool {
    value.chars().any(|ch| ch.is_control())
}

/// Normalize and validate a DNS-like domain label for site keys.
pub fn normalize_domain(raw: &str) -> Result<String, String> {
    let domain = raw.trim().to_lowercase();
    if domain.is_empty() {
        return Err("Domain is required".into());
    }
    if domain.chars().count() > 253 {
        return Err("Domain is too long (max 253 characters)".into());
    }
    if has_control_chars(&domain) {
        return Err("Domain cannot include control characters".into());
    }
    if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
        return Err("Domain format is invalid".into());
    }
    if !domain
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
    {
        return Err("Domain may only contain letters, digits, hyphen, and dot".into());
    }
    if !domain.contains('.') {
        return Err("Domain must include a dot (example.com)".into());
    }
    Ok(domain)
}

fn site_path(domain: &str) -> PathBuf {
    sites_dir().join(format!("{domain}.json"))
}

/// Multi-label public suffixes where the registrable domain is `label.<suffix>`.
///
/// Includes common ccTLD compounds and VPS/dynamic-DNS provider hostnames so
/// operator FQDNs are apex sites (not "create parent contaboserver.net" errors).
/// Keep this list generic; never put customer Contabo hostnames here.
fn multi_label_public_suffixes() -> &'static [&'static str] {
    &[
        // VPS / lab / dynamic-DNS provider hostnames (label.suffix is the apex).
        "contaboserver.net",
        "ddns.net",
        "hopto.org",
        "duckdns.org",
        "serveftp.com",
        "servehttp.com",
        "sytes.net",
        "zapto.org",
        // Common multi-part public suffixes.
        "co.uk",
        "org.uk",
        "ac.uk",
        "gov.uk",
        "com.au",
        "net.au",
        "org.au",
        "co.nz",
        "com.br",
        "co.jp",
        "com.cn",
        "com.mx",
        "co.za",
        "com.sg",
        "com.hk",
        "com.tw",
    ]
}

/// Number of trailing DNS labels that form the public suffix for `domain`.
///
/// Default is `1` (`com`, `net`, `io`). Known multi-label suffixes return `2+`.
pub fn public_suffix_label_count(domain: &str) -> usize {
    let domain = domain.trim().trim_matches('.').to_ascii_lowercase();
    if domain.is_empty() {
        return 1;
    }
    let mut best = 1usize;
    for suffix in multi_label_public_suffixes() {
        let suffix_labels = suffix.split('.').count().max(1);
        if domain == *suffix || domain.ends_with(&format!(".{suffix}")) {
            best = best.max(suffix_labels);
        }
    }
    best
}

/// Parent domain candidates for a FQDN, longest first (for example
/// `a.b.example.com` -> `b.example.com`, `example.com`).
///
/// Respects multi-label public suffixes: `vmi123.contaboserver.net` and
/// `example.co.uk` are apex (no parents). `blog.vmi123.contaboserver.net`
/// parents to `vmi123.contaboserver.net` only.
pub fn parent_domain_candidates(domain: &str) -> Vec<String> {
    let parts: Vec<&str> = domain.split('.').filter(|p| !p.is_empty()).collect();
    let mut out = Vec::new();
    let suffix_labels = public_suffix_label_count(domain);
    // Apex shape: one registrable label + public suffix labels.
    let min_apex_labels = suffix_labels.saturating_add(1);
    if parts.len() <= min_apex_labels {
        return out;
    }
    for skip in 1..=(parts.len() - min_apex_labels) {
        out.push(parts[skip..].join("."));
    }
    out
}

/// Resolve an existing parent site for a subdomain, or `None` for a primary domain.
pub fn resolve_parent_domain(domain: &str) -> Result<Option<String>, String> {
    let candidates = parent_domain_candidates(domain);
    if candidates.is_empty() {
        return Ok(None);
    }
    for candidate in &candidates {
        if site_path(candidate).is_file() {
            return Ok(Some(candidate.clone()));
        }
    }
    Err(format!(
        "Parent domain must exist before creating subdomain `{domain}`. Create one of: {}",
        candidates.join(", ")
    ))
}

/// Domain home directory (not the public_html docroot).
pub fn site_home_dir(domain: &str, parent: Option<&str>) -> PathBuf {
    let root = hosting_home_root();
    match parent {
        Some(parent_domain) => root.join(parent_domain).join(domain),
        None => root.join(domain),
    }
}

/// Default document root under the domain home.
pub fn default_docroot(domain: &str, parent: Option<&str>) -> String {
    site_home_dir(domain, parent)
        .join("public_html")
        .to_string_lossy()
        .into_owned()
}

/// Domain home derived from a site record (parent of `public_html` when standard).
///
/// When the registered docroot already exists on disk (common after classic
/// migrate), prefer that real tree over the theoretical nested layout so
/// ownership heal does not invent a parallel `/home/<child>/...` path.
pub fn site_home_from_record(site: &SiteRecord) -> PathBuf {
    let path = Path::new(&site.docroot);
    let leaf = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if leaf == "public_html"
        && let Some(parent) = path.parent()
    {
        return parent.to_path_buf();
    }
    if path.is_dir() {
        // Leaf content folders under an existing site home (legacy migrate shapes).
        if matches!(leaf, "demo-public" | "public" | "html" | "www" | "htdocs")
            && let Some(parent) = path.parent()
        {
            return parent.to_path_buf();
        }
        // Classic: the registered docroot directory is the site home itself.
        return path.to_path_buf();
    }
    let parent = resolve_parent_domain(&site.domain).ok().flatten();
    site_home_dir(&site.domain, parent.as_deref())
}

/// Per-site backup directory: `/home/<domain>/backups` (or nested for subdomains).
pub fn site_backups_dir(site: &SiteRecord) -> PathBuf {
    site_home_from_record(site).join("backups")
}

/// Per-site plugins directory: `/home/<domain>/plugins`.
pub fn site_plugins_dir(site: &SiteRecord) -> PathBuf {
    site_home_from_record(site).join("plugins")
}

/// Staging sites whose `staging_of` matches `production_domain` (case-insensitive).
pub fn staging_sites_for(production_domain: &str) -> Result<Vec<SiteRecord>, String> {
    let needle = production_domain.trim().to_ascii_lowercase();
    Ok(list_sites()?
        .into_iter()
        .filter(|s| {
            s.staging_of
                .as_ref()
                .is_some_and(|p| p.eq_ignore_ascii_case(&needle))
        })
        .collect())
}

/// True when `docroot` does not follow the current `/home/.../public_html` layout
/// (legacy `/var/www/...` or custom paths still shown in list/UI).
pub fn is_legacy_docroot(docroot: &str) -> bool {
    let root = hosting_home_root();
    let path = Path::new(docroot);
    if !path.starts_with(&root) {
        return true;
    }
    path.file_name().and_then(|name| name.to_str()) != Some("public_html")
}

fn validate_docroot(path: &str) -> Result<(), String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("Docroot cannot be empty".into());
    }
    if has_control_chars(path) {
        return Err("Docroot cannot include control characters".into());
    }
    if path.contains("..") {
        return Err("Docroot cannot contain '..'".into());
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err("Docroot must be an absolute path".into());
    }
    Ok(())
}

fn set_dir_mode(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    let _ = path;
    let _ = mode;
}

/// Create home + `public_html`, set safe modes, and write a placeholder index if missing.
///
/// Ownership is applied by [`ensure_site_directories_owned`] (CPN website Unix
/// `user:group`). This helper only creates the tree and placeholder files.
pub fn ensure_site_directories(docroot: &str) -> Result<(), String> {
    ensure_site_directories_owned(docroot, None).map(|_| ())
}

/// Like [`ensure_site_directories`], and returns the website Unix account used
/// when ownership was applied (empty string in non-root labs).
///
/// When running as root, applies `user:user` ownership and **fails create** if
/// the security check (owner/group/mode) does not pass.
pub fn ensure_site_directories_owned(
    docroot: &str,
    preferred_unix_user: Option<&str>,
) -> Result<String, String> {
    validate_docroot(docroot)?;
    let docroot_path = Path::new(docroot);
    fs::create_dir_all(docroot_path)
        .map_err(|error| format!("Could not create {}: {error}", docroot_path.display()))?;
    set_dir_mode(docroot_path, 0o755);
    let home = docroot_path
        .parent()
        .ok_or_else(|| "Document root must have a parent site home directory".to_string())?;
    set_dir_mode(home, 0o755);
    if let Some(parent_home) = home.parent()
        && parent_home != hosting_home_root()
    {
        set_dir_mode(parent_home, 0o755);
    }
    let domain_hint = home.file_name().and_then(|n| n.to_str()).unwrap_or("site");
    let logs = crate::panel_site_log_paths::site_logs_dir_for(domain_hint, docroot_path, home);
    let _ = fs::create_dir_all(&logs);
    set_dir_mode(&logs, 0o750);
    for name in ["access.log", "error.log"] {
        let path = logs.join(name);
        if !path.is_file() {
            let _ = fs::write(&path, b"");
            set_dir_mode(&path, 0o640);
        }
    }
    let index = docroot_path.join("index.html");
    if !index.is_file() {
        let html = crate::site_messages::site_ready_html_for_new_docroot();
        fs::write(&index, html.as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", index.display()))?;
        set_dir_mode(&index, 0o644);
    }
    crate::site_unix_owner::ensure_owned_site_tree(
        domain_hint,
        home,
        docroot_path,
        preferred_unix_user,
    )
}

fn persist_site(path: &Path, site: &SiteRecord) -> Result<(), String> {
    fs::create_dir_all(sites_dir())
        .map_err(|error| format!("Could not create {}: {error}", sites_dir().display()))?;
    let json = serde_json::to_string_pretty(site)
        .map_err(|error| format!("Could not serialize site record: {error}"))?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
    file.write_all(json.as_bytes())
        .map_err(|error| format!("Could not save site record: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn load_site_at(path: &Path) -> Result<SiteRecord, String> {
    let raw = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&raw)
        .map_err(|error| format!("Invalid site JSON in {}: {error}", path.display()))
}

pub fn load_site(domain_raw: &str) -> Result<SiteRecord, String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if !path.is_file() {
        return Err(format!("Site `{domain}` not found"));
    }
    load_site_at(&path)
}

pub fn list_sites() -> Result<Vec<SiteRecord>, String> {
    let dir = sites_dir();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut sites = Vec::new();
    let entries =
        fs::read_dir(&dir).map_err(|error| format!("Could not read {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("Could not read site entry: {error}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        match load_site_at(&path) {
            Ok(site) => sites.push(site),
            Err(error) => {
                // One incomplete plugin/lab stub must not empty Websites and Sub-domains.
                eprintln!(
                    "cpn: skipping invalid site record {}: {error}",
                    path.display()
                );
            }
        }
    }
    sites.sort_by(|a, b| a.domain.cmp(&b.domain));
    Ok(sites)
}

pub fn create_site(
    domain_raw: &str,
    owner: &str,
    docroot: Option<&str>,
    engine: Option<&str>,
    notes: Option<&str>,
) -> Result<SiteRecord, String> {
    create_site_with_ssl(domain_raw, owner, docroot, engine, notes, None).map(|(site, _)| site)
}

/// Create a site with an optional explicit SSL provider (CLI `--ssl-provider`).
/// Subdomains inherit the parent provider as the initial value only when `ssl_provider` is None.
/// Returns the site record and the best-effort domain-ready report (Cloudflare DNS, mail DNS, SSL).
pub fn create_site_with_ssl(
    domain_raw: &str,
    owner: &str,
    docroot: Option<&str>,
    engine: Option<&str>,
    notes: Option<&str>,
    ssl_provider: Option<SslProvider>,
) -> Result<(SiteRecord, crate::panel_ops_domain_ready::DomainReadyReport), String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if path.is_file() {
        return Err(format!("Site `{domain}` already exists"));
    }
    let owner = owner.trim();
    if owner.is_empty() {
        return Err("Owner is required".into());
    }
    if has_control_chars(owner) {
        return Err("Owner cannot include control characters".into());
    }
    let parent = resolve_parent_domain(&domain)?;
    let parent_ssl = parent
        .as_ref()
        .and_then(|p| load_site_at(&site_path(p)).ok())
        .map(|s| s.ssl.provider);
    let resolved_docroot = match docroot.map(str::trim).filter(|value| !value.is_empty()) {
        Some(custom) => {
            validate_docroot(custom)?;
            custom.to_string()
        }
        None => default_docroot(&domain, parent.as_deref()),
    };
    let preferred_unix = parent
        .as_ref()
        .and_then(|p| load_site_at(&site_path(p)).ok())
        .and_then(|s| s.unix_user);
    let unix_user = ensure_site_directories_owned(&resolved_docroot, preferred_unix.as_deref())
        .map_err(|error| {
            format!("Website create failed ownership/security check for `{domain}`: {error}")
        })?;
    let now = now_unix();
    let provider = initial_provider_for_new_site(ssl_provider, parent_ssl);
    let _ = load_ssl_defaults(); // ensure defaults file convention is known
    // Apex: mail on by default. New sub-domains: mail off unless caller enables later.
    let mail_support = parent.is_none();
    let site = SiteRecord {
        schema_version: SCHEMA_VERSION,
        domain: domain.clone(),
        owner: owner.to_string(),
        docroot: resolved_docroot,
        enabled: true,
        engine: engine
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_lowercase()),
        notes: notes.unwrap_or("").trim().to_string(),
        created_at_unix: now,
        updated_at_unix: now,
        vhost_wired: false,
        ssl: SiteSslSettings::with_provider(provider),
        internal_ip: None,
        owner_suspend_message: String::new(),
        suspended_by: None,
        php_version: Some(crate::php_defaults::default_php_branch_for_sites()),
        aliases: Vec::new(),
        staging_of: None,
        unix_user: if unix_user.trim().is_empty() {
            None
        } else {
            Some(unix_user)
        },
        mail_support,
        mail_dns_mode: MailDnsMode::Host,
    };
    persist_site(&path, &site)?;
    // Best-effort: create log files and wire OLS/nginx access/error log paths.
    let _ = crate::panel_site_vhost_wire::ensure_site_vhost_logging(&site);
    let _ = crate::host_resource_limits::apply_site_package_resources(&site);
    // Best-effort: Cloudflare site DNS, SPF/DKIM/DMARC, auto SSL (never fails site create).
    let report = crate::panel_ops_domain_ready::after_site_created(&domain);
    // Optional unique internal IP when Nginx front mode is enabled.
    if crate::proxy_front::proxy_front_enabled() {
        let _ = crate::proxy_front::ensure_site_internal_ip(&domain);
        if let Ok(updated) = load_site(&domain) {
            crate::panel_notifications::notify_owner_and_admins(
                owner,
                "Site created",
                &format!("{domain} is ready."),
                crate::panel_notifications::CATEGORY_GENERIC,
            );
            return Ok((updated, report));
        }
    }
    crate::panel_notifications::notify_owner_and_admins(
        owner,
        "Site created",
        &format!("{domain} is ready."),
        crate::panel_notifications::CATEGORY_GENERIC,
    );
    Ok((site, report))
}

/// Update only the unique internal IP field for a site (proxy-front mode).
pub fn update_site_internal_ip(
    domain_raw: &str,
    internal_ip: Option<String>,
) -> Result<SiteRecord, String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if !path.is_file() {
        return Err(format!("Site `{domain}` not found"));
    }
    let mut site = load_site_at(&path)?;
    site.internal_ip = internal_ip
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    site.schema_version = SCHEMA_VERSION;
    site.updated_at_unix = now_unix();
    persist_site(&path, &site)?;
    Ok(site)
}

pub fn modify_site(domain_raw: &str, patch: SiteModify) -> Result<SiteRecord, String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if !path.is_file() {
        return Err(format!("Site `{domain}` not found"));
    }
    let mut site = load_site_at(&path)?;
    if let Some(owner) = patch.owner {
        let owner = owner.trim();
        if owner.is_empty() {
            return Err("Owner cannot be empty".into());
        }
        if has_control_chars(owner) {
            return Err("Owner cannot include control characters".into());
        }
        site.owner = owner.to_string();
    }
    if let Some(docroot) = patch.docroot {
        validate_docroot(&docroot)?;
        ensure_site_directories(docroot.trim())?;
        site.docroot = docroot.trim().to_string();
    }
    if let Some(enabled) = patch.enabled {
        site.enabled = enabled;
        if enabled {
            site.suspended_by = None;
        }
    }
    if let Some(owner_msg) = patch.owner_suspend_message {
        site.owner_suspend_message =
            crate::site_messages::sanitize_owner_suspend_message(&owner_msg)?;
    }
    if let Some(actor) = patch.suspended_by {
        site.suspended_by = actor;
    }
    if let Some(php) = patch.php_version {
        let php = php.trim();
        site.php_version = if php.is_empty() {
            None
        } else {
            Some(php.to_string())
        };
    }
    if let Some(engine) = patch.engine {
        let engine = engine.trim();
        site.engine = if engine.is_empty() {
            None
        } else {
            Some(engine.to_lowercase())
        };
    }
    if let Some(notes) = patch.notes {
        site.notes = notes;
    }
    if let Some(wired) = patch.vhost_wired {
        site.vhost_wired = wired;
    }
    if let Some(aliases) = patch.aliases {
        site.aliases = aliases;
    }
    if let Some(staging) = patch.staging_of {
        site.staging_of = staging
            .map(|d| d.trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty());
    }
    if let Some(unix_user) = patch.unix_user {
        site.unix_user = unix_user
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        if site
            .unix_user
            .as_deref()
            .is_some_and(|u| u.eq_ignore_ascii_case("root"))
        {
            return Err("Website Unix account cannot be root".into());
        }
    }
    if let Some(mail_support) = patch.mail_support {
        site.mail_support = mail_support;
    }
    if let Some(mail_dns_mode) = patch.mail_dns_mode {
        site.mail_dns_mode = mail_dns_mode;
    }
    if let Some(ssl) = patch.ssl {
        site.ssl = ssl;
    } else {
        if let Some(provider) = patch.ssl_provider {
            // Leaving a shared cert: clear owner link when switching away from auto ACME peers.
            if provider.is_custom() || provider.is_none() {
                site.ssl.shared_cert_owner = None;
                site.ssl.include_subdomains_on_cert = false;
            }
            site.ssl.provider = provider;
        }
        if let Some(inc) = patch.ssl_include_subdomains_on_cert {
            site.ssl.include_subdomains_on_cert = inc;
        }
    }
    site.schema_version = SCHEMA_VERSION;
    site.updated_at_unix = now_unix();
    persist_site(&path, &site)?;
    Ok(site)
}

/// Remove the registry JSON only. Document root files under `/home/...` are kept.
/// Best-effort: remove CPN-managed Cloudflare A/AAAA/www records for the hostname first.
pub fn delete_site(domain_raw: &str) -> Result<(), String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if !path.is_file() {
        return Err(format!("Site `{domain}` not found"));
    }
    let owner = load_site_at(&path).map(|s| s.owner).unwrap_or_default();
    // Best-effort DNS cleanup; never block registry delete when Cloudflare is down.
    let _ = crate::panel_ops_site_dns::remove_site_cloudflare_dns(&domain);
    fs::remove_file(&path)
        .map_err(|error| format!("Could not delete {}: {error}", path.display()))?;
    crate::panel_notifications::notify_owner_and_admins(
        &owner,
        "Site deleted",
        &format!("{domain} was removed from the panel registry."),
        crate::panel_notifications::CATEGORY_GENERIC,
    );
    Ok(())
}

/// Like [`delete_site`], but returns Cloudflare DNS cleanup notes for UI/CLI notices.
pub fn delete_site_with_dns_report(domain_raw: &str) -> Result<String, String> {
    let domain = normalize_domain(domain_raw)?;
    let path = site_path(&domain);
    if !path.is_file() {
        return Err(format!("Site `{domain}` not found"));
    }
    let owner = load_site_at(&path).map(|s| s.owner).unwrap_or_default();
    let dns_note = crate::panel_ops_site_dns::remove_site_cloudflare_dns(&domain)
        .unwrap_or_else(|e| format!("Cloudflare site DNS remove: {e}"));
    fs::remove_file(&path)
        .map_err(|error| format!("Could not delete {}: {error}", path.display()))?;
    crate::panel_notifications::notify_owner_and_admins(
        &owner,
        "Site deleted",
        &format!("{domain} was removed from the panel registry."),
        crate::panel_notifications::CATEGORY_GENERIC,
    );
    Ok(dns_note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::DATA_DIR_TEST_LOCK;

    fn with_temp_data<T>(f: impl FnOnce() -> T) -> T {
        let _guard = DATA_DIR_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let dir = std::env::temp_dir().join(format!(
            "cpn-sites-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let home = dir.join("home");
        fs::create_dir_all(&home).unwrap();
        // SAFETY: tests hold LOCK; only this thread sets CPN_DATA_DIR / CPN_SITES_HOME.
        unsafe {
            std::env::set_var("CPN_DATA_DIR", &dir);
            std::env::set_var("CPN_SITES_HOME", &home);
        }
        let result = f();
        unsafe {
            std::env::remove_var("CPN_DATA_DIR");
            std::env::remove_var("CPN_SITES_HOME");
        }
        let _ = fs::remove_dir_all(&dir);
        result
    }

    #[test]
    fn domain_normalization() {
        assert_eq!(normalize_domain(" Example.COM ").unwrap(), "example.com");
        assert!(normalize_domain("nodot").is_err());
        assert!(normalize_domain("bad_domain.com").is_err());
    }

    #[test]
    fn parent_candidates_order() {
        assert_eq!(
            parent_domain_candidates("a.b.example.com"),
            vec!["b.example.com".to_string(), "example.com".to_string()]
        );
        assert!(parent_domain_candidates("example.com").is_empty());
    }

    #[test]
    fn provider_and_compound_suffixes_are_apex() {
        // Contabo-style VPS hostname: do not require creating contaboserver.net.
        assert_eq!(public_suffix_label_count("vmi123456.contaboserver.net"), 2);
        assert!(parent_domain_candidates("vmi123456.contaboserver.net").is_empty());
        assert_eq!(
            parent_domain_candidates("blog.vmi123456.contaboserver.net"),
            vec!["vmi123456.contaboserver.net".to_string()]
        );

        // Dynamic DNS / compound ccTLD apex shapes.
        assert!(parent_domain_candidates("lab.ddns.net").is_empty());
        assert!(parent_domain_candidates("example.co.uk").is_empty());
        assert_eq!(
            parent_domain_candidates("shop.example.co.uk"),
            vec!["example.co.uk".to_string()]
        );
    }

    #[test]
    fn create_provider_hostname_without_parent_suffix_site() {
        with_temp_data(|| {
            let home = hosting_home_root();
            let created = create_site(
                "vmi999001.contaboserver.net",
                "admin",
                None,
                Some("openlitespeed"),
                Some("provider fqdn apex"),
            )
            .expect("provider hostname must create as apex");
            let expected = home
                .join("vmi999001.contaboserver.net")
                .join("public_html")
                .to_string_lossy()
                .into_owned();
            assert_eq!(created.docroot, expected);
            assert!(Path::new(&created.docroot).is_dir());
        });
    }

    #[test]
    fn site_crud_roundtrip_primary_and_subdomain() {
        with_temp_data(|| {
            let home = hosting_home_root();
            let created =
                create_site("example.com", "admin", None, Some("nginx"), None).expect("create");
            assert_eq!(created.domain, "example.com");
            assert!(!created.vhost_wired);
            let expected = home
                .join("example.com")
                .join("public_html")
                .to_string_lossy()
                .into_owned();
            assert_eq!(created.docroot, expected);
            assert!(Path::new(&created.docroot).join("index.html").is_file());

            let sub = create_site("blog.example.com", "admin", None, None, None).expect("sub");
            let expected_sub = home
                .join("example.com")
                .join("blog.example.com")
                .join("public_html")
                .to_string_lossy()
                .into_owned();
            assert_eq!(sub.docroot, expected_sub);
            assert!(!is_legacy_docroot(&sub.docroot));

            assert!(
                create_site("orphan.other.com", "admin", None, None, None).is_err(),
                "subdomain without parent must fail"
            );

            let listed = list_sites().unwrap();
            assert_eq!(listed.len(), 2);

            let updated = modify_site(
                "example.com",
                SiteModify {
                    owner: Some("ops".into()),
                    enabled: Some(false),
                    ..SiteModify::default()
                },
            )
            .unwrap();
            assert_eq!(updated.owner, "ops");
            assert!(!updated.enabled);

            delete_site("blog.example.com").unwrap();
            delete_site("example.com").unwrap();
            assert!(list_sites().unwrap().is_empty());
            // Files remain after registry delete.
            assert!(Path::new(&expected).join("index.html").is_file());
        });
    }

    #[test]
    fn legacy_docroot_detection() {
        with_temp_data(|| {
            assert!(is_legacy_docroot("/var/www/old.example.com/public_html"));
            assert!(is_legacy_docroot("/var/lib/cpn/sites/old.example.com"));
        });
    }

    #[test]
    fn list_sites_skips_incomplete_json_stub() {
        with_temp_data(|| {
            create_site("example.com", "cpnowner", None, None, None).expect("create");
            let stub = sites_dir().join("filegator-lab.local.json");
            fs::write(
                &stub,
                r#"{"domain":"filegator-lab.local","home":"/home/filegator-lab.local","docroot":"/home/filegator-lab.local/public_html","created_unix":1}"#,
            )
            .unwrap();
            let listed = list_sites().expect("list");
            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].domain, "example.com");
        });
    }
}
