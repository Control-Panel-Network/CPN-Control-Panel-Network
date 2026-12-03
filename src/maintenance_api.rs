//! HTTP endpoints for installer maintenance (upgrade / repair / downgrade).

use crate::auth_api::panel_user_from_request;
use crate::http_helpers::authorized_request;
use crate::installer::AppState;
use crate::manifest::{detect_existing_install, reconcile_stale_package_identity};
use crate::model::{MaintenanceAction, MaintenanceInfo, MaintenanceRequest, TokenQuery};
use crate::panel_admin::is_panel_admin;
use crate::releases;
use crate::releases_installed_color::{InstalledPackageColor, installed_package_color};
use crate::releases_source::{
    self, UpdateSourceConfig, github_token_configured, load_update_source, save_github_token,
    save_update_source,
};
use crate::upgrade::{build_plan, spawn_maintenance};
use actix_web::{HttpRequest, HttpResponse, Responder, get, post, web};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn running_binary_version() -> String {
    crate::build_meta::resolve_installed_binary_version()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| VERSION.to_string())
}

fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Installer token/session, or signed-in panel admin.
fn maintenance_authorized(state: &AppState, query: &TokenQuery, http: &HttpRequest) -> bool {
    if authorized_request(state, query, http) {
        return true;
    }
    matches!(
        panel_user_from_request(state, http),
        Some(user) if is_panel_admin(&user)
    )
}

/// Installer token/session, or any signed-in panel user (read-only version info).
pub(crate) fn version_read_authorized(
    state: &AppState,
    query: &TokenQuery,
    http: &HttpRequest,
) -> bool {
    if authorized_request(state, query, http) {
        return true;
    }
    panel_user_from_request(state, http).is_some()
}

fn busy_phase(phase: &str) -> bool {
    crate::upgrade_busy::is_busy_phase(phase)
}

pub async fn load_maintenance_info() -> MaintenanceInfo {
    load_maintenance_info_with_options(false).await
}

pub async fn load_maintenance_info_with_options(force_network: bool) -> MaintenanceInfo {
    // Clear phantom 1.0.0/1.0.1 manifest when live RPM (or binary-only tip) is already 0.2.x.
    let running_version = running_binary_version();
    let _ = reconcile_stale_package_identity(&running_version);
    let existing = detect_existing_install(&running_version);
    let integrity = crate::upgrade_rpm_integrity::assess_integrity(None);
    let check = releases::version_check_with_options(
        &running_version,
        &existing.package_version,
        force_network,
    )
    .await;
    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let color = installed_package_color(
        &existing.package_version,
        existing.installed_at_unix,
        now_unix,
        &check.releases,
        check.stable_update_available,
    );
    let color_label = match color {
        InstalledPackageColor::Current => "current",
        InstalledPackageColor::UpdateAvailable => "update_available",
        InstalledPackageColor::StaleBehind => "stale_behind",
    };
    let plan = Some(build_plan(
        MaintenanceAction::Repair,
        Some(&existing.package_version),
        &existing.package_version,
        false,
    ));
    MaintenanceInfo {
        existing_install: existing.detected,
        installed_version: existing.package_version,
        running_version: running_version.clone(),
        latest_version: check.latest_version.clone(),
        latest_tag: check.latest_tag.clone(),
        update_available: check.update_available,
        downgrade_possible: check.downgrade_possible,
        repo: check.repo,
        source: check.source,
        releases: check.releases,
        has_manifest: existing.has_manifest,
        has_bootstrap: existing.has_bootstrap,
        plan,
        check_error: check.error,
        installed_at_unix: existing.installed_at_unix,
        installed_at_source: existing.installed_at_source,
        installed_package_color: Some(color_label.into()),
        from_cache: check.from_cache,
        cache_age_secs: check.cache_age_secs,
        rate_limited: check.rate_limited,
        retry_after_secs: check.retry_after_secs,
        cache_note: check.cache_note,
        using_fork: check.using_fork,
        token_configured: check.token_configured,
        upstream_repo: check.upstream_repo,
        upstream_latest_version: check.upstream_latest_version,
        upstream_latest_tag: check.upstream_latest_tag,

        running_sha: check.running_sha,
        running_sha_source: check.running_sha_source,
        stable_tip_sha: check.stable_tip_sha,
        stable_tip_short: check.stable_tip_short,
        stable_branch: check.stable_branch,
        stable_tip_label: check.stable_tip_label,
        stable_update_available: check.stable_update_available,
        release_update_available: check.release_update_available,
        tip_check_error: check.tip_check_error,
        installer_integrity_ok: Some(integrity.ok),
        installer_integrity_note: if integrity.ok {
            None
        } else {
            Some(integrity.summary)
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionSourcePublic {
    pub repo: String,
    pub official_repo: String,
    pub using_fork: bool,
    pub token_configured: bool,
    pub updated_at_unix: u64,
    /// Branch followed by "Upgrade to latest commits" (`stable` default, `dev` for labs).
    pub branch: String,
    pub default_branch: String,
    pub branch_is_production: bool,
    pub branch_label: String,
}

#[derive(Debug, Deserialize)]
pub struct VersionSourceRequest {
    #[serde(default)]
    pub repo: String,
    /// Missing => keep the stored branch; empty string => `stable`.
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub github_token: String,
    #[serde(default)]
    pub clear_token: bool,
}

pub(crate) fn version_source_public(cfg: &UpdateSourceConfig) -> VersionSourcePublic {
    VersionSourcePublic {
        repo: cfg.repo.clone(),
        official_repo: releases::OFFICIAL_GITHUB_REPO.to_string(),
        using_fork: !releases_source::is_official_repo(&cfg.repo),
        token_configured: github_token_configured(),
        updated_at_unix: cfg.updated_at_unix,
        branch: cfg.branch.clone(),
        default_branch: releases_source::DEFAULT_UPDATE_BRANCH.to_string(),
        branch_is_production: releases_source::is_production_branch(&cfg.branch),
        branch_label: releases_source::branch_label(&cfg.branch),
    }
}

#[get("/api/version-source")]
pub async fn api_version_source_get(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !version_read_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    let cfg = load_update_source();
    HttpResponse::Ok().json(version_source_public(&cfg))
}

#[post("/api/version-source")]
pub async fn api_version_source_post(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    body: web::Json<VersionSourceRequest>,
) -> HttpResponse {
    if !maintenance_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    let request = body.into_inner();
    let cfg = match save_update_source(&request.repo, request.branch.as_deref()) {
        Ok(cfg) => cfg,
        Err(error) => {
            return HttpResponse::BadRequest().json(serde_json::json!({ "error": error }));
        }
    };
    if request.clear_token {
        if let Err(error) = save_github_token("", true) {
            return HttpResponse::BadRequest().json(serde_json::json!({ "error": error }));
        }
    } else if let Err(error) = save_github_token(&request.github_token, false) {
        return HttpResponse::BadRequest().json(serde_json::json!({ "error": error }));
    }
    HttpResponse::Ok().json(version_source_public(&cfg))
}

#[get("/api/version-check")]
pub async fn api_version_check(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !version_read_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    let force = http
        .uri()
        .query()
        .map(|q| {
            q.split('&').any(|part| {
                part == "refresh=1"
                    || part == "refresh=true"
                    || part.starts_with("refresh=1")
                    || part == "force=1"
            })
        })
        .unwrap_or(false);
    let info = load_maintenance_info_with_options(force).await;
    let mut status = state.status.write().unwrap_or_else(|e| e.into_inner());
    status.maintenance = Some(info.clone());
    HttpResponse::Ok().json(info)
}

#[get("/api/releases")]
pub async fn api_releases(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !version_read_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    match releases::list_releases(releases::RELEASE_LIST_LIMIT).await {
        Ok(list) => {
            let list = releases::releases_for_version_picker(list);
            HttpResponse::Ok().json(list)
        }
        Err(error) => HttpResponse::BadGateway().json(serde_json::json!({ "error": error })),
    }
}

#[get("/api/maintenance/status")]
pub async fn api_maintenance_status(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !maintenance_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    crate::upgrade_busy::heal_orphaned_busy(&state);
    let status = state.status.read().unwrap_or_else(|e| e.into_inner());
    let busy = busy_phase(status.phase);
    let log = crate::upgrade_session_log::tail_session();
    // Server-side elapsed time feeds the Version Management ETA so a page
    // reload mid-upgrade does not restart the estimate from zero.
    let elapsed =
        crate::upgrade_busy::elapsed_for_status(busy, crate::upgrade_busy::job_elapsed_secs());
    let started = crate::upgrade_busy::job_started_unix();
    HttpResponse::Ok().json(serde_json::json!({
        "phase": status.phase,
        "progress": status.progress,
        "message": status.message,
        "busy": busy,
        "error": status.error,
        "version": status.version,
        "restart_scheduled": status.restart_scheduled,
        "job_elapsed_secs": elapsed,
        "job_started_unix": if busy && started > 0 { Some(started) } else { None },
        "log": log,
    }))
}

#[post("/api/maintenance")]
pub async fn start_maintenance(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<MaintenanceRequest>,
) -> impl Responder {
    if !maintenance_authorized(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    if !is_root() {
        return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "Package upgrade/downgrade requires root. Run cpn-installer.service as root, or use: sudo cpn-installer --upgrade"
        }));
    }
    if !request.confirm_execute && !matches!(request.action, MaintenanceAction::ConfigOnly) {
        return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "confirm_execute is required for upgrade, downgrade, and repair"
        }));
    }
    if matches!(request.action, MaintenanceAction::Downgrade) && !request.confirm_downgrade {
        return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "confirm_downgrade is required for downgrade"
        }));
    }
    crate::upgrade_busy::heal_orphaned_busy(&state);
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    if busy_phase(current.phase) {
        let hint = if crate::upgrade_busy::job_in_flight()
            || crate::upgrade_busy::worker_descendant_running()
        {
            "An operation is already in progress (upgrade/repair still running). Wait for Version Management progress, or refresh this page; do not start a second job."
        } else {
            "An operation is already in progress"
        };
        return HttpResponse::Conflict().json(serde_json::json!({ "error": hint }));
    }
    let existing = detect_existing_install(VERSION);
    let plan = build_plan(
        request.action,
        request.version.as_deref(),
        &existing.package_version,
        request.reset_data,
    );
    if let Some(info) = current.maintenance.as_mut() {
        info.plan = Some(plan.clone());
    } else {
        current.maintenance = Some(MaintenanceInfo {
            existing_install: existing.detected,
            installed_version: existing.package_version.clone(),
            running_version: VERSION.into(),
            latest_version: None,
            latest_tag: None,
            update_available: false,
            downgrade_possible: false,
            repo: releases::github_repo(),
            source: releases::package_source_label(),
            releases: Vec::new(),
            has_manifest: existing.has_manifest,
            has_bootstrap: existing.has_bootstrap,
            plan: Some(plan.clone()),
            check_error: None,
            installed_at_unix: existing.installed_at_unix,
            installed_at_source: existing.installed_at_source,
            installed_package_color: None,
            from_cache: false,
            cache_age_secs: None,
            rate_limited: false,
            retry_after_secs: None,
            cache_note: None,
            using_fork: !releases_source::is_official_repo(&releases::github_repo()),
            token_configured: github_token_configured(),
            upstream_repo: releases::OFFICIAL_GITHUB_REPO.to_string(),
            upstream_latest_version: None,
            upstream_latest_tag: None,
            running_sha: None,
            running_sha_source: None,
            stable_tip_sha: None,
            stable_tip_short: None,
            stable_branch: Some(crate::releases_stable_tip::stable_branch()),
            stable_tip_label: None,
            stable_update_available: false,
            release_update_available: false,
            tip_check_error: None,
            installer_integrity_ok: None,
            installer_integrity_note: None,
        });
    }
    crate::upgrade_busy::mark_job_started();
    current.phase = "downloading";
    current.progress = 1;
    current.error = None;
    current.message = plan.summary.clone();
    drop(current);
    tokio::spawn(spawn_maintenance(
        state.get_ref().clone(),
        request.into_inner(),
    ));
    HttpResponse::Accepted().json(plan)
}
