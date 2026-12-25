//! OpenLiteSpeed stability: LSAPI pool normalization, log wiring, distress watch.

use crate::litespeed_stack::{any_litespeed_installed, restart_litespeed};
use crate::package_limits::is_unlimited;
use crate::sites::{SiteRecord, list_sites};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const REMEDIATION_STATE: &str = "/var/lib/cpn/ols-remediation.json";
const TIMER_NAME: &str = "cpn-ols-stability";
const MIN_REMEDIATE_COOLDOWN_SECS: u64 = 1200;
const WATCH_LOG: &str = "/var/log/cpn/ols-stability-watch.log";

fn safe_vhost_name(domain: &str) -> String {
    domain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct RemediationState {
    last_unix: u64,
    last_reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct OlsStabilitySummary {
    pub lsapi_heal: String,
    pub distress: String,
    pub timer: String,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn read_mem_swap_kb() -> (u64, u64, u64) {
    let mut avail_kb = 0u64;
    let mut total_kb = 0u64;
    let mut swap_used_kb = 0u64;
    if let Ok(raw) = fs::read_to_string("/proc/meminfo") {
        for line in raw.lines() {
            if let Some(v) = line.strip_prefix("MemAvailable:") {
                avail_kb = v.trim().trim_end_matches(" kB").parse().unwrap_or(0);
            }
            if let Some(v) = line.strip_prefix("MemTotal:") {
                total_kb = v.trim().trim_end_matches(" kB").parse().unwrap_or(0);
            }
        }
    }
    if let Ok(raw) = fs::read_to_string("/proc/swaps") {
        for line in raw.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 {
                let size: u64 = cols.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
                let used: u64 = cols.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
                swap_used_kb = swap_used_kb.saturating_add(used);
                let _ = size;
            }
        }
    }
    let _ = total_kb;
    (avail_kb, total_kb, swap_used_kb)
}

/// Host-wide LSAPI child budget from RAM/swap pressure (swap-heavy hosts stay conservative).
pub fn recommended_lsapi_children_for_site(package_memory_mb: i64) -> u32 {
    let (avail_kb, _total_kb, swap_used_kb) = read_mem_swap_kb();
    let mut budget = if swap_used_kb > 12 * 1024 * 1024 {
        25
    } else if swap_used_kb > 8 * 1024 * 1024 {
        28
    } else if avail_kb > 18 * 1024 * 1024 {
        35
    } else if avail_kb > 10 * 1024 * 1024 {
        30
    } else {
        22
    };
    if !is_unlimited(package_memory_mb) && package_memory_mb > 0 {
        let from_pkg = (package_memory_mb / 128).clamp(10, 40) as u32;
        budget = budget.min(from_pkg);
    }
    budget.clamp(20, 40)
}

fn lsapi_children_line(children: u32, indent: &str) -> String {
    format!("{indent}env                     LSAPI_CHILDREN={children}\n")
}

fn maxconns_line(children: u32, indent: &str) -> String {
    format!("{indent}maxConns                {children}\n")
}

fn line_is_lsapi_children_env(trimmed: &str) -> bool {
    trimmed.starts_with("env")
        && (trimmed.contains("LSAPI_CHILDREN") || trimmed.contains("PHP_LSAPI_CHILDREN"))
}

fn extprocessor_block_end(conf: &str, start: usize) -> Option<usize> {
    let bytes = conf.as_bytes();
    let mut depth = 0i32;
    let mut seen_open = false;
    let mut i = start;
    while i < conf.len() {
        match bytes[i] {
            b'{' => {
                depth += 1;
                seen_open = true;
            }
            b'}' => {
                depth -= 1;
                if seen_open && depth == 0 {
                    let mut end = i + 1;
                    if end < conf.len() && bytes[end] == b'\n' {
                        end += 1;
                    }
                    return Some(end);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn normalize_lsapi_extprocessor_block(block: &str, children: u32) -> (String, bool) {
    let is_lsapi = block.lines().any(|l| {
        let t = l.trim();
        t.starts_with("type") && t.split_whitespace().nth(1) == Some("lsapi")
    });
    if !is_lsapi {
        return (block.to_string(), false);
    }
    let mut normalized = String::with_capacity(block.len() + 48);
    let mut indent = "  ";
    let mut changed = false;
    let mut had_maxconns = false;
    let mut prior_children = 0usize;
    let want_env = format!("LSAPI_CHILDREN={children}");
    let want_max = format!("maxConns                {children}");
    for line in block.lines() {
        let trimmed = line.trim_start();
        let indent_len = line.len().saturating_sub(trimmed.len());
        if indent_len > 0 {
            indent = &line[..indent_len];
        }
        if line_is_lsapi_children_env(trimmed) {
            prior_children += 1;
            if !trimmed.contains(&want_env) {
                changed = true;
            }
            continue;
        }
        if trimmed.starts_with("maxConns") {
            if trimmed != want_max {
                changed = true;
            }
            normalized.push_str(&maxconns_line(children, indent));
            had_maxconns = true;
            continue;
        }
        if trimmed == "}" {
            if !had_maxconns {
                normalized.push_str(&maxconns_line(children, indent));
                changed = true;
            }
            normalized.push_str(&lsapi_children_line(children, indent));
            if prior_children != 1 {
                changed = true;
            }
            normalized.push_str(line);
            normalized.push('\n');
            continue;
        }
        normalized.push_str(line);
        normalized.push('\n');
    }
    if prior_children != 1 || !block.contains(&want_env) {
        changed = true;
    }
    let out = if block.ends_with('\n') {
        normalized
    } else {
        normalized.trim_end().to_string()
    };
    (out, changed)
}

fn strip_all_lsapi_children_env_lines(conf: &str) -> (String, bool) {
    let mut out = String::with_capacity(conf.len());
    let mut changed = false;
    for line in conf.lines() {
        if line_is_lsapi_children_env(line.trim_start()) {
            changed = true;
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if conf.ends_with('\n') {
        (out, changed)
    } else {
        while out.ends_with('\n') {
            out.pop();
        }
        (out, changed)
    }
}

/// Remove duplicate/conflicting LSAPI_CHILDREN lines inside each `extprocessor` lsapi block.
pub fn normalize_vhconf_lsapi(conf: &str, children: u32) -> (String, bool) {
    let (stripped, stripped_changed) = strip_all_lsapi_children_env_lines(conf);
    let mut out = String::with_capacity(stripped.len() + 64);
    let mut changed = stripped_changed;
    let mut i = 0usize;
    let conf = stripped;
    while i < conf.len() {
        let rel = conf[i..]
            .find("extprocessor ")
            .or_else(|| conf[i..].find("extProcessor "));
        let Some(rel) = rel else {
            out.push_str(&conf[i..]);
            break;
        };
        let start = i + rel;
        out.push_str(&conf[i..start]);
        let end = extprocessor_block_end(&conf, start).unwrap_or(conf.len());
        let block = &conf[start..end];
        let (norm, ch) = normalize_lsapi_extprocessor_block(block, children);
        changed |= ch;
        out.push_str(&norm);
        i = end;
    }
    (out, changed)
}

fn rewrite_site_vhost_lsapi(site: &SiteRecord, children: u32) -> Result<bool, String> {
    let vh_name = safe_vhost_name(&site.domain);
    let vh_dir = PathBuf::from(format!("/usr/local/lsws/conf/vhosts/{vh_name}"));
    let mut any = false;
    for name in ["vhost.conf", "vhconf.conf"] {
        let path = vh_dir.join(name);
        if !path.is_file() {
            continue;
        }
        let prev =
            fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
        let (body, changed) = normalize_vhconf_lsapi(&prev, children);
        if changed && body != prev {
            fs::write(&path, &body).map_err(|e| format!("write {}: {e}", path.display()))?;
            any = true;
        }
    }
    Ok(any)
}

/// Heal LSAPI pools for all registered sites (idempotent).
pub fn heal_all_site_lsapi_pools() -> Result<String, String> {
    if cfg!(windows) || !is_root() {
        return Ok("skipped (not Linux root)".into());
    }
    if !any_litespeed_installed() {
        return Ok("openlitespeed not installed; skipped".into());
    }
    let sites = list_sites()?;
    let mut touched = 0usize;
    for site in &sites {
        let (cpu, mem) =
            crate::host_resource_limits::host_limits_for_account(&site.owner).unwrap_or((-1, -1));
        let _ = cpu;
        let children = recommended_lsapi_children_for_site(mem);
        if rewrite_site_vhost_lsapi(site, children)? {
            touched += 1;
        }
    }
    if touched > 0 {
        let _ = restart_litespeed();
    }
    Ok(format!(
        "OLS LSAPI pool heal: {touched} vhost(s) updated (children budget 20-40 from RAM/swap)"
    ))
}

fn load_remediation_state() -> RemediationState {
    fs::read_to_string(REMEDIATION_STATE)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_remediation_state(state: &RemediationState) -> Result<(), String> {
    if let Some(parent) = Path::new(REMEDIATION_STATE).parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let raw = serde_json::to_string_pretty(state).map_err(|e| format!("json: {e}"))?;
    fs::write(REMEDIATION_STATE, raw).map_err(|e| format!("write state: {e}"))?;
    Ok(())
}

fn append_watch_log(line: &str) {
    let _ = fs::create_dir_all("/var/log/cpn");
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(WATCH_LOG)
    {
        let _ = writeln!(f, "{} {line}", chrono_like_timestamp());
    }
}

fn chrono_like_timestamp() -> String {
    let output = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => format!("unix={}", now_unix()),
    }
}

#[derive(Debug, Clone)]
struct DistressReport {
    reason: String,
    orphan_lsphp: usize,
    hot_workers: usize,
    stderr_hits: usize,
}

fn detect_distress() -> Option<DistressReport> {
    if !any_litespeed_installed() {
        return None;
    }
    let ps = Command::new("ps")
        .args(["-eo", "pid,ppid,pcpu,etime,comm"])
        .output()
        .ok()?;
    if !ps.status.success() {
        return None;
    }
    let mut orphan_lsphp = 0usize;
    let mut hot_workers = 0usize;
    for line in String::from_utf8_lossy(&ps.stdout).lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 {
            continue;
        }
        let ppid: u32 = cols.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let pcpu: f32 = cols.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let etime = cols.get(3).copied().unwrap_or("");
        let comm = cols.get(4).copied().unwrap_or("");
        if comm == "lsphp" && ppid <= 1 {
            orphan_lsphp += 1;
        }
        if comm.contains("lshttpd") && pcpu > 85.0 && etime_looks_stuck(etime) {
            hot_workers += 1;
        }
    }
    let stderr_hits = stderr_corruption_hits();
    if orphan_lsphp >= 25 {
        return Some(DistressReport {
            reason: format!("{orphan_lsphp} orphan lsphp processes (ppid<=1)"),
            orphan_lsphp,
            hot_workers,
            stderr_hits,
        });
    }
    if hot_workers >= 2 {
        return Some(DistressReport {
            reason: format!("{hot_workers} lshttpd workers above 85% CPU"),
            orphan_lsphp,
            hot_workers,
            stderr_hits,
        });
    }
    if stderr_hits >= 3 && (orphan_lsphp >= 8 || hot_workers >= 1) {
        return Some(DistressReport {
            reason: format!(
                "recent OLS stderr corruption signals ({stderr_hits} hits) with worker stress"
            ),
            orphan_lsphp,
            hot_workers,
            stderr_hits,
        });
    }
    None
}

fn etime_looks_stuck(etime: &str) -> bool {
    if etime.contains('-') {
        return true;
    }
    let parts: Vec<&str> = etime.split(':').collect();
    match parts.len() {
        1 => parts[0].parse::<u32>().map(|m| m >= 20).unwrap_or(false),
        2 => {
            let mins = parts[0].parse::<u32>().unwrap_or(0);
            mins >= 15
        }
        3 => {
            let hrs = parts[0].parse::<u32>().unwrap_or(0);
            hrs > 0 || parts[1].parse::<u32>().unwrap_or(0) >= 10
        }
        _ => false,
    }
}

fn stderr_corruption_hits() -> usize {
    let path = Path::new("/usr/local/lsws/logs/stderr.log");
    if !path.is_file() {
        return 0;
    }
    let tail = Command::new("tail")
        .args(["-n", "400"])
        .arg(path)
        .output()
        .ok();
    let Some(output) = tail else {
        return 0;
    };
    if !output.status.success() {
        return 0;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .filter(|l| {
            let lower = l.to_ascii_lowercase();
            lower.contains("corrupted")
                || lower.contains("malloc")
                || lower.contains("received signal")
                || lower.contains("sigsegv")
                || lower.contains("sigabrt")
                || lower.contains("double free")
        })
        .count()
}

fn kill_orphan_lsphp() -> usize {
    let output = Command::new("ps").args(["-eo", "pid,ppid,comm"]).output();
    let Ok(out) = output else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let mut killed = 0usize;
    for line in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 3 {
            continue;
        }
        if cols[2] != "lsphp" {
            continue;
        }
        let ppid: u32 = cols.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
        if ppid > 1 {
            continue;
        }
        let pid: i32 = cols[0].parse().unwrap_or(0);
        if pid > 1
            && Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        {
            killed += 1;
        }
    }
    killed
}

fn graceful_then_hard_ols_restart() -> String {
    let ctrl = Path::new("/usr/local/lsws/bin/lswsctrl");
    if ctrl.is_file() {
        let _ = Command::new(ctrl).arg("stop").status();
        std::thread::sleep(std::time::Duration::from_secs(25));
    }
    let orphans = kill_orphan_lsphp();
    for unit in ["lshttpd", "openlitespeed", "lsws"] {
        if Path::new(&format!("/usr/lib/systemd/system/{unit}.service")).exists() {
            let _ = Command::new("systemctl").args(["stop", unit]).status();
        }
    }
    std::thread::sleep(std::time::Duration::from_secs(5));
    let _ = kill_orphan_lsphp();
    restart_litespeed();
    format!("OLS restart after orphan cleanup ({orphans} lsphp SIGTERM)")
}

/// Distress remediation with cooldown (does not bounce healthy workers every minute).
pub fn remediate_ols_distress_if_needed(force: bool) -> Result<String, String> {
    if cfg!(windows) || !is_root() {
        return Ok("skipped (not Linux root)".into());
    }
    let Some(report) = detect_distress() else {
        return Ok("OLS distress: none detected".into());
    };
    let state = load_remediation_state();
    let elapsed = now_unix().saturating_sub(state.last_unix);
    if !force && elapsed < MIN_REMEDIATE_COOLDOWN_SECS {
        return Ok(format!(
            "OLS distress ({}) noted; cooldown {}s remaining",
            report.reason,
            MIN_REMEDIATE_COOLDOWN_SECS.saturating_sub(elapsed)
        ));
    }
    append_watch_log(&format!(
        "remediate: {} (orphan_lsphp={} hot_workers={} stderr_hits={})",
        report.reason, report.orphan_lsphp, report.hot_workers, report.stderr_hits
    ));
    let msg = graceful_then_hard_ols_restart();
    save_remediation_state(&RemediationState {
        last_unix: now_unix(),
        last_reason: report.reason.clone(),
    })?;
    Ok(format!("{}; {}", report.reason, msg))
}

pub fn ensure_ols_stability_timer() -> Result<String, String> {
    if cfg!(windows) || !is_root() {
        return Ok("timer skipped (not Linux root)".into());
    }
    let service = "[Unit]\nDescription=CPN OpenLiteSpeed stability watch\nAfter=network-online.target\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/cpn ols-stability-watch\nNice=10\n".to_string();
    let timer = "[Unit]\nDescription=CPN OpenLiteSpeed stability watch timer\n\n[Timer]\nOnBootSec=3min\nOnUnitActiveSec=5min\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n".to_string();
    let svc_path = format!("/etc/systemd/system/{TIMER_NAME}.service");
    let timer_path = format!("/etc/systemd/system/{TIMER_NAME}.timer");
    fs::write(&svc_path, service).map_err(|e| format!("write service: {e}"))?;
    fs::write(&timer_path, timer).map_err(|e| format!("write timer: {e}"))?;
    let _ = Command::new("systemctl").args(["daemon-reload"]).status();
    let _ = Command::new("systemctl")
        .args(["enable", "--now", &format!("{TIMER_NAME}.timer")])
        .status();
    Ok(format!("{TIMER_NAME}.timer enabled (5m watch)"))
}

/// One-shot watch entry (CLI + systemd timer).
pub fn run_ols_stability_watch() -> Result<String, String> {
    let mut parts = Vec::new();
    match heal_all_site_lsapi_pools() {
        Ok(msg) => parts.push(msg),
        Err(e) => parts.push(format!("LSAPI heal error: {e}")),
    }
    match remediate_ols_distress_if_needed(false) {
        Ok(msg) => parts.push(msg),
        Err(e) => parts.push(format!("distress remediation error: {e}")),
    }
    match ensure_ols_stability_timer() {
        Ok(msg) => parts.push(msg),
        Err(e) => parts.push(format!("timer error: {e}")),
    }
    let line = parts.join(" | ");
    append_watch_log(&line);
    Ok(line)
}

/// Panel start / upgrade hook (non-blocking caller should spawn a thread).
pub fn run_ols_stability_heal_logged(caller: &str) -> OlsStabilitySummary {
    let lsapi = heal_all_site_lsapi_pools().unwrap_or_else(|e| e);
    let distress = remediate_ols_distress_if_needed(false).unwrap_or_else(|e| e);
    let timer = ensure_ols_stability_timer().unwrap_or_else(|e| e);
    let sockets = crate::ols_socket_path::heal_ols_socket_paths_logged();
    crate::upgrade_tip_log::log_tagged_main_only("ols-stability", "info", caller);
    crate::upgrade_tip_log::log_tagged_main_only("ols-stability", "info", &lsapi);
    crate::upgrade_tip_log::log_tagged_main_only("ols-stability", "info", &distress);
    crate::upgrade_tip_log::log_tagged_main_only("ols-stability", "info", &sockets);
    OlsStabilitySummary {
        lsapi_heal: lsapi,
        distress,
        timer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupe_conflicting_lsapi_children() {
        let conf = r#"extprocessor lsphp {
  type                    lsapi
  maxConns                10
  env                     LSAPI_CHILDREN=10
  env                     LSAPI_CHILDREN=60
}
context / {
  allowBrowse 1
}
"#;
        let (out, changed) = normalize_vhconf_lsapi(conf, 30);
        assert!(changed);
        assert_eq!(out.matches("LSAPI_CHILDREN=10").count(), 0);
        assert_eq!(out.matches("LSAPI_CHILDREN=60").count(), 0);
        assert_eq!(out.matches("LSAPI_CHILDREN=30").count(), 1);
        assert!(out.contains("maxConns                30"));
    }

    #[test]
    fn preserve_non_lsapi_extprocessor() {
        let conf = r#"extprocessor backend {
  type                    proxy
  address                 http://127.0.0.1:8080
}
"#;
        let (out, changed) = normalize_vhconf_lsapi(conf, 30);
        assert!(!changed);
        assert_eq!(out, conf);
    }

    #[test]
    fn etime_stuck_heuristic() {
        assert!(etime_looks_stuck("25:01"));
        assert!(etime_looks_stuck("1-02:00:00"));
        assert!(!etime_looks_stuck("02:15"));
    }
}
