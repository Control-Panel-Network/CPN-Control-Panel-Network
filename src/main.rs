use actix_web::{
    App, HttpRequest, HttpResponse, HttpServer, Responder, guard, http::Method, post, route, web,
};
use cpn_installer::account::{account_public_from_disk, default_password_policy};
use cpn_installer::auth_api::panel_user_from_request;
use cpn_installer::auth_api::{
    account_setup, api_logout_get, api_logout_post, apple_touch_icon, cpn_brand_mark, cpn_logo,
    dashboard_page, favicon_ico, favicon_svg, login_mfa_page, login_mfa_submit, login_page,
    login_services_status, login_submit, logout_get, logout_post, panel_alias,
};
use cpn_installer::auth_pages::installer_token_required_html;
use cpn_installer::auth_password_reset_api::{
    forgot_password_page, forgot_password_submit, reset_password_page, reset_password_submit,
};
use cpn_installer::http_helpers::{
    VERSION, authorized_request, build_allowed_hosts, enrich_status,
    extend_allowed_hosts_with_aliases, extend_allowed_hosts_with_public_url, install_finished,
    install_session_cookie_header, normalize_language, panel_account_ready, remote_origin_ok,
    smtp_status_public, token_matches, wants_html, websocket_origin_ok,
};
use cpn_installer::installer::AppState;
use cpn_installer::installer_transitions::{can_start_mail, can_start_server};
use cpn_installer::listen_port::{resolve_listen_port, validate_listen_port};
use cpn_installer::manifest::detect_existing_install;
use cpn_installer::model::{
    InstallPathRequest, InstallRequest, InstallerEvent, InstallerStatus, LanguageRequest,
    ListenPortRequest, MailInstallRequest, OptionalTokenQuery, SessionBootstrapRequest, TokenQuery,
};
use cpn_installer::panel_admin::is_panel_admin;
use cpn_installer::panel_dashboard_layout_routes::{
    panel_dashboard_layout_get, panel_dashboard_layout_restore, panel_dashboard_layout_set,
};
use cpn_installer::panel_dashboard_metrics::dashboard_metrics;
use cpn_installer::panel_docs_routes::{docs_image, docs_page, documentation_alias};
use cpn_installer::panel_feedback::panel_feedback_submit;
use cpn_installer::panel_hub_routes::{
    account_security_change_password_get, account_security_change_password_post,
    account_security_enroll_2fa_begin, account_security_enroll_2fa_begin_get,
    account_security_enroll_2fa_confirm, account_security_enroll_2fa_get,
    account_security_enroll_cli, account_security_enroll_cli_post, acl_create_get, acl_create_post,
    acl_delete_post, acl_modify_get, api_access_create_post, api_access_revoke_post,
    api_access_route, backups_create_route, backups_destinations_route, backups_destinations_save,
    backups_dropbox_route, backups_dropbox_save, backups_dropbox_test, backups_ftp_route,
    backups_ftp_save, backups_ftp_test, backups_gdrive_route, backups_gdrive_save,
    backups_gdrive_test, backups_incremental_route, backups_incremental_run,
    backups_incremental_save, backups_local_route, backups_local_save, backups_onedrive_route,
    backups_onedrive_save, backups_onedrive_test, backups_remote_route, backups_remote_save,
    backups_remote_test, backups_restore_plan_route, backups_restore_route, backups_restore_run,
    backups_s3_route, backups_s3_save, backups_s3_test, backups_schedule_route,
    backups_schedule_save, cloudflare_add_post, cloudflare_delete_post, cloudflare_dns_get,
    cloudflare_oauth_callback_get, cloudflare_oauth_client_post, cloudflare_oauth_connect_post,
    cloudflare_oauth_disconnect_post, cloudflare_proxy_post, cloudflare_settings_post,
    cloudflare_sync_post, cloudflare_test_post, cloudflare_update_post,
    dashboard_ssh_security_review_show, dashboard_ssh_security_review_snooze, databases_all_route,
    databases_create_get, databases_create_post, databases_delete_get, databases_delete_post,
    databases_manager_route, databases_password_get, databases_password_post,
    databases_phpmyadmin_open, databases_phpmyadmin_route, docker_apps_action, docker_apps_deploy,
    docker_apps_route, docker_container_action, docker_create_container, docker_create_route,
    docker_export_route, docker_home, docker_image_delete, docker_image_prune, docker_image_pull,
    docker_images_route, docker_list_route, docker_logs_route, docker_stack_create,
    docker_stack_refresh, docker_stacks_route, docker_view_exec, docker_view_route,
    email_accounts_route, email_autoresponders_delete, email_autoresponders_route,
    email_autoresponders_save, email_bimi_push_cf, email_bimi_route, email_bimi_save,
    email_catchall_route, email_catchall_save, email_create_route, email_debugger,
    email_delivery_route, email_dkim_ensure, email_dkim_route, email_filters_delete,
    email_filters_route, email_filters_save, email_forwarding_apply, email_forwarding_delete,
    email_forwarding_route, email_forwarding_save, email_limits, email_limits_delete,
    email_limits_save, email_lists_apply, email_lists_create, email_lists_delete,
    email_lists_member_add, email_lists_member_delete, email_lists_route, email_mailscanner,
    email_mailscanner_enable, email_marketing, email_marketing_list, email_marketing_recipient,
    email_marketing_send, email_mta_sts_push_cf, email_mta_sts_route, email_mta_sts_save,
    email_password, email_password_save, email_pattern_fwd, email_pattern_fwd_apply,
    email_pattern_fwd_delete, email_pattern_fwd_save, email_plus, email_plus_save,
    email_proton_route, email_proton_save, email_queue, email_queue_delete, email_queue_delete_all,
    email_queue_flush, email_rspamd, email_rspamd_enable, email_spamassassin,
    email_spamassassin_enable, email_webmail_app_route, email_webmail_regenerate_path,
    email_webmail_route, email_webmail_settings_save, filemanager_alias, ftp_accounts_route,
    ftp_create, ftp_create_post, ftp_delete, ftp_delete_post, ftp_overview_route, ftp_reset,
    ftp_reset_password_post, ftp_reset_post, login_mfa_session, panel_migrate_apply,
    panel_migrate_route, panel_migrate_wipe, passkey_delete_post, passkey_login_finish,
    passkey_login_start, passkey_mfa_finish, passkey_mfa_start, passkey_register_finish,
    passkey_register_start, passkey_rename_post, security_csf, security_csf_enable,
    security_csf_install, security_fail2ban, security_fail2ban_bans, security_fail2ban_unban,
    security_firewall, security_firewall_ban_add, security_firewall_ban_delete,
    security_firewall_ban_unban, security_firewall_ban_update, security_firewall_banned_import,
    security_firewall_enable, security_firewall_export_banned, security_firewall_export_rules,
    security_firewall_reload, security_firewall_rule_add, security_firewall_rule_delete,
    security_firewall_rule_update, security_firewall_rules_import, security_firewall_start,
    security_firewall_stop, security_firewall_trusted_add, security_firewall_trusted_delete,
    security_firewall_trusted_update, security_malware, security_malware_run, security_modsec,
    security_modsec_rules, security_page, security_rule_packs, security_ssh,
    security_ssh_show_review, security_ssh_toggle, security_ssl, security_ssl_defaults,
    security_ssl_hostname, security_ssl_hostname_enable, security_ssl_issue,
    security_ssl_issue_all, security_ssl_mail, security_ssl_mail_issue, security_ssl_manage,
    security_ssl_mark_custom, security_ssl_origin_backup, security_ssl_provider,
    security_ssl_renew, security_ssl_restore_le, security_ssl_upload, server_cloudflare_redirect,
    server_cpn_usage_page, server_dns_defaults, server_dns_defaults_save, server_dns_nameservers,
    server_dns_nameservers_add, server_dns_nameservers_delete, server_dns_nameservers_save,
    server_dns_record_add, server_dns_record_delete, server_dns_zones, server_dns_zones_create_get,
    server_dns_zones_create_post, server_dns_zones_delete, server_dns_zones_manage,
    server_dns_zones_save, server_docker_apps, server_docker_containers, server_docker_images,
    server_filemanager_alias, server_files_asset_css, server_files_asset_js, server_files_list,
    server_files_op, server_files_page, server_files_post, server_files_upload,
    server_litespeed_downgrade, server_litespeed_enterprise_page, server_litespeed_license_key,
    server_litespeed_license_refresh, server_litespeed_page, server_litespeed_plans_page,
    server_litespeed_serial, server_litespeed_tier, server_litespeed_trial,
    server_litespeed_upgrade, server_litespeed_webadmin_url, server_log_view_route,
    server_logs_route, server_openlitespeed_guest, server_openlitespeed_guest_remove,
    server_openlitespeed_page, server_openlitespeed_password, server_openlitespeed_password_get,
    server_openlitespeed_reset_cpn, server_packages_page, server_page, server_php_configs,
    server_php_configs_post, server_php_configs_restart, server_php_configs_save_advanced,
    server_php_configs_save_basic, server_php_configs_set_default,
    server_php_configs_set_default_get, server_php_extensions, server_php_extensions_install,
    server_php_extensions_set_default, server_php_extensions_set_default_get,
    server_php_extensions_uninstall, server_php_overview, server_php_tuning, server_processes_kill,
    server_processes_page, server_services_control, server_services_page, settings_audit_export,
    settings_audit_page, settings_audit_save, settings_connect_page, settings_cpn_settings_save,
    settings_design_page, settings_error_messages_page, settings_error_messages_preview,
    settings_error_messages_restore_all, settings_error_messages_restore_forbidden,
    settings_error_messages_restore_internal, settings_error_messages_restore_not_found,
    settings_error_messages_save, settings_logs_page, settings_logs_save,
    settings_markdown_preview, settings_page, settings_port_ip_backup, settings_port_page,
    settings_setup_page, settings_setup_save, settings_site_messages_page,
    settings_site_messages_preview_site_ready, settings_site_messages_reset,
    settings_site_messages_restore_site_ready, settings_site_messages_restore_suspend,
    settings_site_messages_save, settings_system_repair_redirect, settings_ui_prefs_save,
    settings_version_page, sidebar_acl_delete_post, sidebar_acl_get, sidebar_acl_post,
    site_filemanager_alias, site_files_list, site_files_op, site_files_page_route,
    site_files_upload, system_repair_api_route, system_repair_heal_route,
    system_repair_report_route, system_repair_route, users_admin_details_post,
    users_assign_package_post, users_create_get, users_create_post, users_delete_post,
    users_list_route, users_manage_fragment_route, users_modify_get, users_password_post,
    users_plans_page, users_profile_details_post, users_profile_password_post, users_profile_route,
    users_profile_totp_begin, users_profile_totp_confirm, users_profile_totp_disable,
    users_rename_post, users_reseller_assign_post, users_reseller_branding_post,
    users_reseller_create_user_post, users_reseller_demote_post, users_reseller_promote_post,
    users_reseller_quotas_post, users_reseller_route, users_reseller_unassign_post,
    users_status_post, users_subusers_capabilities_post, users_subusers_create_post,
    users_subusers_delete_post, users_subusers_get,
};
use cpn_installer::panel_mr_agent::{
    plugins_mr_agent_host_policy, plugins_mr_agent_page, plugins_mr_agent_prune,
    plugins_mr_agent_setup,
};
use cpn_installer::panel_mr_agent_stats_route::plugins_mr_agent_stats;
use cpn_installer::panel_network::{
    OldPortPolicy, active_redirect_migration, apply_network_change, network_public,
    purge_expired_migration, save_panel_hostname,
};
use cpn_installer::panel_notifications_remote_routes::panel_notifications_remote_broadcast;
use cpn_installer::panel_notifications_routes::{
    panel_notifications_get, panel_notifications_mark_read, panel_notifications_push,
};
use cpn_installer::panel_package_bulk_routes::{packages_bulk, packages_duplicate};
use cpn_installer::panel_package_routes::{
    packages_assign, packages_create, packages_delete, packages_edit_page, packages_new_page,
    packages_page, packages_update,
};
use cpn_installer::panel_plugin_float::{plugins_float_asset, plugins_float_chat};
use cpn_installer::panel_public_url::{clear_panel_public_url, save_panel_public_url};
use cpn_installer::panel_routes::{
    apps_activate, apps_deactivate, apps_install, apps_page, apps_reinstall, apps_start, apps_stop,
    apps_uninstall, backups_delete, backups_page, backups_run, databases_create,
    databases_ftp_create, databases_install_mariadb, databases_page, email_account_create,
    email_account_delete, email_account_disable, email_account_enable, email_account_modify,
    email_account_restore, email_page, plugins_activate_host, plugins_dashboard_page,
    plugins_deactivate_host, plugins_disable, plugins_disable_cpn, plugins_enable,
    plugins_enable_cpn, plugins_install, plugins_install_cpn, plugins_install_host, plugins_page,
    plugins_settings_page, plugins_settings_save, plugins_uninstall, plugins_uninstall_cpn,
    plugins_uninstall_host, preview_content, preview_mode_page, site_preview_image,
    site_preview_refresh, subdomains_create, subdomains_create_page, subdomains_page,
    websites_create, websites_create_page, websites_delete, websites_list_page,
    websites_mail_support, websites_manage, websites_page, websites_prefs, websites_pretty_manage,
    websites_preview_prefs, websites_preview_redirect, websites_reset_placeholder, websites_resume,
    websites_suspend, websites_suspend_message, websites_suspend_message_restore,
};
use cpn_installer::panel_site_apps_routes::{websites_apps_get, websites_apps_post};
use cpn_installer::panel_site_tools_routes::{
    websites_clone_post, websites_git_post, websites_terminal_ws, websites_tools_csrf_get,
};
use cpn_installer::panel_theme_routes::{
    panel_color_mode_get, panel_color_mode_set, panel_design_get, panel_design_preset,
    panel_design_restore, panel_design_save, panel_minimalist_mode_get, panel_minimalist_mode_set,
};
use cpn_installer::panel_themes_api::{
    panel_themes_actions, panel_themes_apply, panel_themes_asset, panel_themes_catalog,
    panel_themes_install, panel_themes_redeem, panel_themes_uninstall, panel_themes_update_all,
};
use cpn_installer::panel_website_alias_cron_routes::{
    websites_alias_add, websites_alias_remove, websites_cron_add, websites_cron_delete,
    websites_cron_update,
};
use cpn_installer::panel_website_logs_routes::websites_manage_logs;
use cpn_installer::panel_website_metrics_routes::websites_manage_metrics;
use cpn_installer::panel_wordpress_routes::{
    wordpress_delete_post, wordpress_ensure_wpcli_post, wordpress_install_get,
    wordpress_install_post, wordpress_list_route, wordpress_manage_route, wordpress_overview_route,
    wordpress_plugin_install_post, wordpress_refresh_post, wordpress_scan_post,
    wordpress_subsites_install_get, wordpress_subsites_install_post, wordpress_subsites_list_route,
    wordpress_subsites_scan_post, wordpress_theme_activate_post, wordpress_toggle_debug_post,
    wordpress_toggle_maintenance_post, wordpress_toggle_password_post,
    wordpress_toggle_search_post,
};
use cpn_installer::status_pages::status_html_page;
use futures_util::StreamExt;
use rand::{Rng, distr::Alphanumeric};
use rust_embed::Embed;
use std::{
    env,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};
use tokio::sync::broadcast;

#[derive(Embed)]
#[folder = "installer-ui/dist"]
struct UiAssets;

fn status_response(request: &HttpRequest, payload: &InstallerStatus) -> HttpResponse {
    if wants_html(request) {
        HttpResponse::Ok()
            .content_type("text/html; charset=utf-8")
            .body(status_html_page(payload))
    } else {
        HttpResponse::Ok().json(payload)
    }
}

fn serve_index_html() -> HttpResponse {
    match UiAssets::get("index.html") {
        Some(asset) => HttpResponse::Ok()
            .content_type("text/html; charset=utf-8")
            .body(asset.data),
        None => HttpResponse::ServiceUnavailable()
            .body("The web interface is not embedded in this binary yet"),
    }
}

#[route("/", method = "GET", method = "HEAD")]
async fn root_page(
    request: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<OptionalTokenQuery>,
) -> HttpResponse {
    let status = state
        .status
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if install_finished(&status) {
        return HttpResponse::Found()
            .append_header(("Location", "/login"))
            .finish();
    }
    let from_query = query.token.as_deref();
    // Query token is bootstrap-only. SPA exchanges it for HttpOnly cookie + Bearer storage
    // and strips ?token= from the address bar (issue #1).
    if token_matches(&state, from_query) {
        return serve_index_html();
    }
    // Cookie / header may already authorize without putting the token in the URL.
    let fake = TokenQuery {
        token: String::new(),
    };
    if authorized_request(&state, &fake, &request) {
        return serve_index_html();
    }
    // Already-installed systems (incl. maintenance phase): send token-less visitors
    // to panel login instead of the "installation is not finished" blocker.
    // Installer SPA remains available with ?token= above.
    if panel_account_ready(&status) {
        return HttpResponse::Found()
            .append_header(("Location", "/login"))
            .finish();
    }
    HttpResponse::Unauthorized()
        .content_type("text/html; charset=utf-8")
        .body(installer_token_required_html())
}

#[post("/api/session")]
async fn bootstrap_session(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    body: web::Json<SessionBootstrapRequest>,
) -> HttpResponse {
    // Token must arrive in JSON body (not query) so Set-Cookie is not tied to ?token= (CodeQL / #1).
    if !token_matches(&state, Some(body.token.as_str())) {
        return HttpResponse::Unauthorized().json(serde_json::json!({"error": "invalid token"}));
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Origin not allowed"}));
    }
    // Avoid connection_info()/Host-derived allocs (CodeQL rust/uncontrolled-allocation-size).
    let secure = cpn_installer::panel_session::request_https_from_headers(&http);
    HttpResponse::Ok()
        .append_header((
            actix_web::http::header::SET_COOKIE,
            install_session_cookie_header(
                &state.session_id,
                secure,
                cpn_installer::panel_session::request_auth_cookie_port(&http),
            ),
        ))
        .append_header((
            actix_web::http::header::CACHE_CONTROL,
            "no-store, no-cache, must-revalidate",
        ))
        .json(serde_json::json!({"ok": true}))
}

#[route("/api/status", method = "GET", method = "HEAD")]
async fn api_status(
    request: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !authorized_request(&state, &query, &request) {
        return HttpResponse::Unauthorized().finish();
    }
    let payload = enrich_status(
        match state.status.try_read() {
            Ok(guard) => guard.clone(),
            Err(_) => {
                // Prefer brief wait over wedging an Actix worker on a write lock.
                for _ in 0..20 {
                    std::thread::sleep(Duration::from_millis(5));
                    if let Ok(guard) = state.status.try_read() {
                        return status_response(
                            &request,
                            &enrich_status(guard.clone(), &state.token),
                        );
                    }
                }
                return HttpResponse::ServiceUnavailable()
                    .json(serde_json::json!({"error": "status busy"}));
            }
        },
        &state.token,
    );
    status_response(&request, &payload)
}

#[route("/status", method = "GET", method = "HEAD")]
async fn status_page(
    request: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> HttpResponse {
    if !authorized_request(&state, &query, &request) {
        return HttpResponse::Unauthorized()
            .content_type("text/html; charset=utf-8")
            .body("<!DOCTYPE html><html lang=\"en\"><body><h1>Access denied</h1><p>Invalid token.</p></body></html>");
    }
    let payload = enrich_status(
        state
            .status
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone(),
        &state.token,
    );
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(status_html_page(&payload))
}

#[post("/api/language")]
async fn set_language(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<LanguageRequest>,
) -> HttpResponse {
    if !authorized_request(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Origin not allowed"}));
    }
    let language = match normalize_language(&request.language) {
        Ok(value) => value,
        Err(error) => {
            return HttpResponse::BadRequest().json(serde_json::json!({"error": error}));
        }
    };
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    current.language = language;
    let payload = enrich_status(current.clone(), &state.token);
    HttpResponse::Ok().json(payload)
}

fn listen_port_json_err(status: u16, message: &str) -> HttpResponse {
    let body = serde_json::json!({ "ok": false, "error": message });
    match status {
        401 => HttpResponse::Unauthorized().json(body),
        403 => HttpResponse::Forbidden().json(body),
        400 => HttpResponse::BadRequest().json(body),
        _ => HttpResponse::InternalServerError().json(body),
    }
}

/// Installer bootstrap token, or signed-in panel admin (Change Port UI).
fn listen_port_authorized(
    state: &AppState,
    query: &TokenQuery,
    http: &HttpRequest,
) -> Option<HttpResponse> {
    if authorized_request(state, query, http) {
        return None;
    }
    match panel_user_from_request(state, http) {
        Some(user) if is_panel_admin(&user) => None,
        Some(_) => Some(listen_port_json_err(
            403,
            "Only the panel admin can change the listen port",
        )),
        None => Some(listen_port_json_err(401, "Login required")),
    }
}

/// Public base the browser should open after a port/public-URL change.
fn listen_port_new_url(preferred: u16, http: &HttpRequest) -> String {
    if let Some(url) = cpn_installer::panel_public_url::load_panel_public_url() {
        return url.trim_end_matches('/').to_string();
    }
    if let Some(host_hdr) = http
        .headers()
        .get(actix_web::http::header::HOST)
        .and_then(|value| value.to_str().ok())
    {
        let host = host_hdr.trim();
        let hostname = host
            .rsplit_once(':')
            .filter(|(_, port)| port.parse::<u16>().is_ok())
            .map(|(name, _)| name)
            .unwrap_or(host);
        if !hostname.is_empty() {
            if preferred == 443 {
                return format!("https://{hostname}");
            }
            if preferred == 80 {
                return format!("http://{hostname}");
            }
            return format!("http://{hostname}:{preferred}");
        }
    }
    cpn_installer::panel_public_url::local_listen_base_url(preferred)
}

fn schedule_panel_listen_restart(preferred: u16) {
    #[cfg(unix)]
    {
        std::thread::spawn(move || {
            // Let the JSON response flush before tearing down this process.
            std::thread::sleep(std::time::Duration::from_millis(900));
            let _ = preferred;
            let _ = std::process::Command::new("systemctl")
                .args(["stop", "cpn-installer.service"])
                .status();
            let _ = std::process::Command::new("systemctl")
                .args(["kill", "-s", "SIGKILL", "cpn-installer.service"])
                .status();
            std::thread::sleep(std::time::Duration::from_millis(400));
            let _ = std::process::Command::new("systemctl")
                .args(["reset-failed", "cpn-installer.service"])
                .status();
            let _ = std::process::Command::new("systemctl")
                .args(["start", "cpn-installer.service"])
                .status();
        });
    }
    #[cfg(not(unix))]
    {
        let _ = preferred;
    }
}

#[post("/api/listen-port")]
async fn set_listen_port(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<ListenPortRequest>,
) -> HttpResponse {
    if let Some(resp) = listen_port_authorized(&state, &query, &http) {
        return resp;
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return listen_port_json_err(403, "Origin not allowed");
    }
    let port = match validate_listen_port(request.port) {
        Ok(value) => value,
        Err(error) => {
            return listen_port_json_err(400, &error);
        }
    };
    let policy = match request.old_port_policy.as_deref() {
        None => None,
        Some(raw) => match OldPortPolicy::parse(raw) {
            Ok(value) => Some(value),
            Err(error) => {
                return listen_port_json_err(400, &error);
            }
        },
    };
    let hostname_update = request.panel_hostname.as_ref().map(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });
    let (preferred, migration) =
        match apply_network_change(port, state.bind_port, policy, hostname_update) {
            Ok(value) => value,
            Err(error) => {
                return listen_port_json_err(400, &error);
            }
        };

    if let Some(ref public_url) = request.panel_public_url {
        let trimmed = public_url.trim();
        let result = if trimmed.is_empty() {
            clear_panel_public_url()
        } else {
            let normalized =
                cpn_installer::panel_public_url::coerce_panel_public_url_input(trimmed);
            save_panel_public_url(&normalized)
        };
        if let Err(error) = result {
            return listen_port_json_err(400, &error);
        }
    }

    let _ = cpn_installer::panel_ops_firewall::ensure_panel_port_open();

    let restart_required = preferred != state.bind_port;
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    if !restart_required {
        current.listen_port = preferred;
        if let Some(env_info) = current.environment.as_mut() {
            env_info.port = preferred;
        }
        current.panel_login_url = None;
    }
    let payload = enrich_status(current.clone(), &state.token);
    let new_url = listen_port_new_url(preferred, &http);
    let redirect_url = format!("{new_url}/settings/port");
    let note = if restart_required {
        let policy_note = migration
            .as_ref()
            .map(|value| {
                format!(
                    " Old-port policy: {} (expires unix {}). Panel service restart scheduled; redirect helper starts automatically when policy is redirect_*.",
                    value.mode.as_str(),
                    value.expires_at
                )
            })
            .unwrap_or_default();
        format!(
            "Preferred listen port {preferred} saved. Rebinding from {} to {preferred}.{policy_note}",
            state.bind_port
        )
    } else {
        format!("Listen port {preferred} confirmed for this session")
    };
    let network = network_public(state.bind_port, None);
    if restart_required {
        schedule_panel_listen_restart(preferred);
    }
    HttpResponse::Ok().json(serde_json::json!({
        "ok": true,
        "status": payload,
        "listen_port": state.bind_port,
        "preferred_listen_port": preferred,
        "restart_required": restart_required,
        "restart_scheduled": restart_required,
        "message": note,
        "new_url": new_url,
        "redirect_url": redirect_url,
        "network": network,
        "port_migration": migration,
    }))
}

#[post("/api/install/path")]
async fn set_install_path(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<InstallPathRequest>,
) -> HttpResponse {
    if !authorized_request(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Origin not allowed"}));
    }
    let panels = cpn_installer::foreign_panel::install_intent::foreign_panels_public();
    if panels.is_empty() {
        return HttpResponse::BadRequest()
            .json(serde_json::json!({"error": "No foreign panel is detected on this host"}));
    }
    let target =
        if request.mode == cpn_installer::foreign_panel::install_intent::InstallPathMode::Migrate {
            let trimmed = request
                .target_panel_id
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            if let Some(id) = trimmed {
                if !panels.iter().any(|row| row.id == id) {
                    return HttpResponse::BadRequest().json(serde_json::json!({
                        "error": format!("Unknown panel id `{id}`. Choose from the detected list."),
                    }));
                }
                Some(id.to_string())
            } else {
                cpn_installer::foreign_panel::install_intent::default_migrate_target(
                    &cpn_installer::foreign_panel::install_intent::detected_panels(),
                )
            }
        } else {
            None
        };
    let record = cpn_installer::foreign_panel::install_intent::InstallPathRecord {
        mode: request.mode,
        target_panel_id: target.clone(),
        chosen_at_unix: cpn_installer::http_helpers::now_unix(),
    };
    if let Err(error) = cpn_installer::foreign_panel::install_intent::save_install_path(&record) {
        return HttpResponse::InternalServerError().json(serde_json::json!({"error": error}));
    }
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    current.install_path = Some(record.mode);
    current.install_path_target_id = record.target_panel_id.clone();
    current.foreign_panels = panels;
    let payload = enrich_status(current.clone(), &state.token);
    drop(current);
    HttpResponse::Ok().json(serde_json::json!({
        "ok": true,
        "status": payload,
        "install_path": record.mode,
        "target_panel_id": record.target_panel_id,
    }))
}

#[post("/api/install/server")]
async fn start_install(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<InstallRequest>,
) -> impl Responder {
    if !authorized_request(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Origin not allowed"}));
    }
    #[cfg(unix)]
    if unsafe { libc::geteuid() } != 0 {
        return HttpResponse::BadRequest()
            .json(serde_json::json!({"error": "Run the installer as root (sudo cpn-installer)"}));
    }
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    if let Err(denied) = can_start_server(&current, request.force_reinstall) {
        return HttpResponse::Conflict().json(serde_json::json!({"error": denied.message}));
    }
    current.selected_server = Some(request.server);
    if request.force_reinstall {
        current.selected_mail = None;
        current.server_ready = false;
        current.external_ports_configured = false;
    } else {
        current.selected_mail = None;
    }
    current.phase = "configuring";
    current.progress = 0;
    current.error = None;
    drop(current);
    // Support tickets need a complete transcript, regardless of client payload.
    state.set_install_log_detail(cpn_installer::installer::InstallLogDetail::Full);
    // Dedicated OS thread + runtime so sync/package work cannot starve Actix HTTP.
    let install_state = state.get_ref().clone();
    let server = request.server;
    let database = request.database;
    let install_phpmyadmin = request.install_phpmyadmin;
    let enable_proxy_front = request.enable_proxy_front;
    let php_version = request.php_version.clone();
    let _ = std::thread::Builder::new()
        .name("cpn-install-server".into())
        .spawn(move || {
            // current_thread keeps package work off Actix workers without a second
            // multi-thread runtime competing for a 1-vCPU matrix guest.
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                eprintln!("cpn-installer: failed to build install runtime");
                return;
            };
            rt.block_on(cpn_installer::installer::install_with_database(
                install_state,
                server,
                database,
                install_phpmyadmin,
                enable_proxy_front,
                php_version,
            ));
        });
    HttpResponse::Accepted().finish()
}

#[post("/api/install/mail")]
async fn start_mail_install(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
    request: web::Json<MailInstallRequest>,
) -> impl Responder {
    if !authorized_request(&state, &query, &http) {
        return HttpResponse::Unauthorized().finish();
    }
    if !remote_origin_ok(&http, state.allow_remote, &state.allowed_hosts) {
        return HttpResponse::Forbidden().json(serde_json::json!({"error": "Origin not allowed"}));
    }
    #[cfg(unix)]
    if unsafe { libc::geteuid() } != 0 {
        return HttpResponse::BadRequest()
            .json(serde_json::json!({"error": "Run the installer as root (sudo cpn-installer)"}));
    }
    let mut current = state.status.write().unwrap_or_else(|e| e.into_inner());
    if let Err(denied) = can_start_mail(&current, request.force_reinstall) {
        return HttpResponse::Conflict().json(serde_json::json!({"error": denied.message}));
    }
    current.selected_mail = Some(request.mail);
    current.phase = "downloading";
    current.progress = 0;
    current.error = None;
    drop(current);
    let install_state = state.get_ref().clone();
    let mail = request.mail;
    let _ = std::thread::Builder::new()
        .name("cpn-install-mail".into())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                eprintln!("cpn-installer: failed to build mail install runtime");
                return;
            };
            rt.block_on(cpn_installer::installer::install_mail(install_state, mail));
        });
    HttpResponse::Accepted().finish()
}

async fn websocket(
    request: HttpRequest,
    body: web::Payload,
    state: web::Data<Arc<AppState>>,
    query: web::Query<TokenQuery>,
) -> actix_web::Result<HttpResponse> {
    if !authorized_request(&state, &query, &request) {
        return Ok(HttpResponse::Unauthorized().finish());
    }
    if !websocket_origin_ok(&request, state.allow_remote, &state.allowed_hosts) {
        return Ok(HttpResponse::Forbidden().finish());
    }
    let (response, mut session, mut messages) = actix_ws::handle(&request, body)?;
    let mut events = state.events.subscribe();
    let snapshot = InstallerEvent::Snapshot {
        status: enrich_status(
            state
                .status
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
            &state.token,
        ),
    };
    actix_web::rt::spawn(async move {
        let _ = session
            .text(serde_json::to_string(&snapshot).unwrap_or_default())
            .await;
        loop {
            tokio::select! {
                event = events.recv() => match event {
                    Ok(event) => if session.text(serde_json::to_string(&event).unwrap_or_default()).await.is_err() { break; },
                    Err(broadcast::error::RecvError::Lagged(_)) => continue, Err(_) => break,
                },
                message = messages.next() => match message {
                    Some(Ok(actix_ws::Message::Ping(value))) => { let _ = session.pong(&value).await; }
                    Some(Ok(actix_ws::Message::Close(reason))) => { let _ = session.close(reason).await; break; }
                    None | Some(Err(_)) => break, _ => {}
                }
            }
        }
    });
    Ok(response)
}

/// Kept for direct route wiring; `panel_catch_all` calls `static_asset_for` after webmail proxy checks.
#[allow(dead_code)]
async fn static_asset(path: web::Path<String>) -> impl Responder {
    static_asset_for(&path.into_inner())
}

fn static_asset_for(requested: &str) -> HttpResponse {
    // Never treat empty path as the installer SPA here; `root_page` owns `/`.
    if requested.is_empty() {
        return HttpResponse::NotFound().finish();
    }
    let name = requested;
    // Serve only real embedded assets. Do not fall back to installer index.html for
    // extensionless panel paths (e.g. /account/security/enroll-2fa/begin on GET refresh),
    // which previously showed the Installing SPA with "Could not query the installer".
    match UiAssets::get(name) {
        Some(asset) => {
            let content_type = match name.rsplit('.').next() {
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                Some("svg") => "image/svg+xml",
                Some("png") => "image/png",
                Some("ico") => "image/x-icon",
                Some("woff2") => "font/woff2",
                Some("map") => "application/json",
                _ => "application/octet-stream",
            };
            HttpResponse::Ok()
                .content_type(content_type)
                .body(asset.data)
        }
        None => HttpResponse::NotFound().finish(),
    }
}

async fn phpmyadmin_mount_proxy(
    req: HttpRequest,
    payload: web::Payload,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    if !cpn_installer::panel_phpmyadmin_proxy::allowed_proxy_method(req.method()) {
        return HttpResponse::MethodNotAllowed().finish();
    }
    if cpn_installer::panel_hub_http::require_panel_user(state.get_ref(), &req).is_none() {
        return cpn_installer::panel_hub_http::login_redirect(&req);
    }
    cpn_installer::panel_phpmyadmin_proxy::phpmyadmin_panel_proxy(req, payload).await
}

async fn ols_webadmin_mount_proxy(
    req: HttpRequest,
    payload: web::Payload,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    if !cpn_installer::panel_ols_webadmin_proxy::allowed_proxy_method(req.method()) {
        return HttpResponse::MethodNotAllowed().finish();
    }
    if cpn_installer::panel_hub_http::require_panel_user(state.get_ref(), &req).is_none() {
        return cpn_installer::panel_hub_http::login_redirect(&req);
    }
    cpn_installer::panel_ols_webadmin_proxy::ols_webadmin_panel_proxy(req, payload).await
}

/// SOGo mount entry without a method guard and without the `{path}` extractor, so WebDAV
/// verbs (PROPFIND, REPORT, OPTIONS, MKCALENDAR, MOVE) on `/SOGo`, `/SOGo/...`, `/SOGo.woa/...`,
/// and `/.well-known/caldav|carddav` reach the proxy. Delegates to `panel_catch_all`, which
/// only proxies when SOGo is installed and otherwise serves the normal panel response.
async fn sogo_mount_route(
    req: HttpRequest,
    payload: web::Payload,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    let rel = req.path().trim_start_matches('/').to_string();
    panel_catch_all(req, payload, web::Path::from(rel), state).await
}

async fn panel_catch_all(
    req: HttpRequest,
    payload: web::Payload,
    path: web::Path<String>,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    // SOGo owns /SOGo, /SOGo.woa, and the CalDAV/CardDAV well-known paths whenever it is
    // installed (independent of the PHP webmail mount, which may still serve Tachyon).
    if cpn_installer::panel_sogo_proxy::path_should_proxy_sogo(req.path()) {
        return cpn_installer::panel_sogo_proxy::sogo_panel_proxy(req, payload).await;
    }
    if cpn_installer::panel_webmail::webmail_ready()
        && cpn_installer::panel_webmail::path_should_proxy_webmail(req.path())
    {
        return cpn_installer::panel_webmail_proxy::webmail_panel_proxy(req, payload).await;
    }
    if cpn_installer::panel_phpmyadmin_proxy::path_should_proxy_phpmyadmin(req.path()) {
        return phpmyadmin_mount_proxy(req, payload, state).await;
    }
    if cpn_installer::panel_ols_webadmin_proxy::path_should_proxy_ols_webadmin(req.path()) {
        return ols_webadmin_mount_proxy(req, payload, state).await;
    }
    if matches!(*req.method(), Method::GET | Method::HEAD) {
        let name = path.into_inner();
        let asset = static_asset_for(&name);
        if asset.status() != actix_web::http::StatusCode::NOT_FOUND {
            return asset;
        }
        return HttpResponse::NotFound()
            .content_type("text/html; charset=utf-8")
            .body(cpn_installer::panel_error_messages::not_found_page_html());
    }
    HttpResponse::NotFound()
        .content_type("text/html; charset=utf-8")
        .body(cpn_installer::panel_error_messages::not_found_page_html())
}

fn allow_remote_listen() -> bool {
    cpn_installer::panel_service::allow_remote_requested()
}

/// Ignore SIGHUP so SSH disconnect / closed PTY does not kill a long-running
/// installer (common VirtualBox lab failure when starting without systemd).
#[cfg(unix)]
fn ignore_sighup() {
    // SAFETY: SIG_IGN is a valid disposition; we only change SIGHUP handling.
    unsafe {
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
}

#[cfg(not(unix))]
fn ignore_sighup() {}

fn apply_startup_network_flags(args: &[String], listen_port: u16) {
    let mut hostname: Option<String> = None;
    let mut policy: Option<OldPortPolicy> = None;
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if arg == "--panel-hostname" {
            if let Some(value) = iter.next() {
                hostname = Some(value.clone());
            }
        } else if let Some(value) = arg.strip_prefix("--panel-hostname=") {
            hostname = Some(value.to_string());
        } else if arg == "--old-port-policy" {
            if let Some(value) = iter.next() {
                match OldPortPolicy::parse(value) {
                    Ok(parsed) => policy = Some(parsed),
                    Err(error) => eprintln!("cpn-installer: {error}"),
                }
            }
        } else if let Some(value) = arg.strip_prefix("--old-port-policy=") {
            match OldPortPolicy::parse(value) {
                Ok(parsed) => policy = Some(parsed),
                Err(error) => eprintln!("cpn-installer: {error}"),
            }
        }
    }
    // Capture previous preferred port before --port overwrites preferences on apply.
    let previous_preferred = cpn_installer::listen_port::load_preferred_listen_port();
    if let Some(host) = hostname {
        match save_panel_hostname(&host) {
            Ok(()) => println!("  Panel hostname saved: {host}"),
            Err(error) => eprintln!("cpn-installer: could not save panel hostname: {error}"),
        }
    }
    if let Some(policy) = policy {
        let old = previous_preferred.unwrap_or(cpn_installer::listen_port::DEFAULT_PORT);
        if old != listen_port {
            match cpn_installer::panel_network::build_port_migration(old, listen_port, policy) {
                Ok(Some(migration)) => {
                    if let Err(error) =
                        cpn_installer::panel_network::save_port_migration(&migration)
                    {
                        eprintln!("cpn-installer: could not save port migration: {error}");
                    } else {
                        println!(
                            "  Old-port policy {}: {} -> {} (expires unix {})",
                            policy.as_str(),
                            migration.old_port,
                            migration.new_port,
                            migration.expires_at
                        );
                    }
                }
                Ok(None) => {}
                Err(error) => eprintln!("cpn-installer: {error}"),
            }
        }
        let _ = cpn_installer::listen_port::save_preferred_listen_port(listen_port);
    }
}

fn listen_hosts() -> Vec<String> {
    if allow_remote_listen() {
        vec!["0.0.0.0".into()]
    } else {
        vec!["127.0.0.1".into()]
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let _ = std::hint::black_box(cpn_installer::build_meta::CPN_BUILD_SHA_MARKER);
    let args: Vec<String> = env::args().collect();
    if let Some(mode) = cpn_installer::cli_maintenance::parse_cli(&args) {
        let code = cpn_installer::cli_maintenance::run_cli(mode).await;
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }

    let frontend = match cpn_installer::cli_install::resolve_install_frontend(&args) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("cpn-installer: {error}");
            std::process::exit(2);
        }
    };
    if frontend == cpn_installer::cli_install::InstallFrontend::Cli {
        let code = cpn_installer::cli_install::run_interactive_cli(&args).await;
        if code != 0 {
            std::process::exit(code);
        }
        return Ok(());
    }

    ignore_sighup();

    let listen_port = match resolve_listen_port(&args) {
        Ok(port) => port,
        Err(error) => {
            eprintln!("cpn-installer: {error}");
            std::process::exit(2);
        }
    };
    apply_startup_network_flags(&args, listen_port);
    if let Err(error) = cpn_installer::foreign_panel::install_intent::apply_cli_flags(&args) {
        eprintln!("cpn-installer: install path flags: {error}");
    }
    purge_expired_migration();
    match cpn_installer::panel_migrate::run_pending_migrations() {
        Ok(applied) if !applied.is_empty() => {
            eprintln!(
                "cpn-installer: applied panel migrations: {}",
                applied.join(", ")
            );
        }
        Err(error) => {
            eprintln!("cpn-installer: warning: panel migrations: {error}");
        }
        _ => {}
    }
    #[cfg(unix)]
    if listen_port < 1024 && unsafe { libc::geteuid() } != 0 {
        eprintln!(
            "Warning: port {listen_port} is privileged (<1024). Usually requires root, or choose a port >1024 (default {}).",
            cpn_installer::listen_port::DEFAULT_PORT
        );
    }

    println!("\nCPN Server Panel · Installer {VERSION}");
    cpn_installer::foreign_panel::install_notice::print_install_migration_notice();
    println!("Starting the web installer (language detected from browser/system)...\n");
    cpn_installer::motd::ensure_motd_installed();
    // Clear restarting / expired upgrade maintenance flags after a healthy boot.
    cpn_installer::panel_maintenance_mode::heal_on_startup();
    // Sweep staging left by an upgrade job that died with the previous process
    // (for example a commit build cut short by the upgrade restart). Age and
    // in-use checks keep a CLI job that runs beside the panel safe.
    std::thread::spawn(|| {
        for line in cpn_installer::upgrade_staging::sweep_on_startup() {
            cpn_installer::upgrade_tip_log::log_tagged_main_only("upgrade", "info", &line);
        }
    });
    // CyberPanel-style light email heal after upgrade/restart (maps sync included).
    // No-op when mail/webmail are absent. Never runs heavy Reset Email.
    std::thread::spawn(|| {
        cpn_installer::mail_light_heal::run_light_email_heal_logged("panel start");
    });
    std::thread::spawn(|| {
        let _ = cpn_installer::ols_stability_heal::run_ols_stability_heal_logged("panel start");
    });
    std::thread::spawn(|| {
        if let Err(error) = cpn_installer::host_resource_limits::heal_host_resources() {
            cpn_installer::upgrade_tip_log::log_tagged_main_only("host-resources", "warn", &error);
        }
    });
    // Rotate any weak or default secret (idempotent; strong random secrets are kept) and
    // tighten secret file modes. Runs on every start, so it also covers tip upgrades.
    std::thread::spawn(|| {
        cpn_installer::secret_hygiene_audit::ensure_logged("panel start");
    });
    // Move panel state into MariaDB (`cpn_panel` / `cpn_mail`). A full, backed-up,
    // idempotent migration runs once per installed version (package upgrade, tip
    // upgrade, fresh install); otherwise only a cheap incremental sync. Never blocks boot.
    std::thread::spawn(|| {
        cpn_installer::panel_db::state::ensure_logged("panel start");
    });
    std::thread::spawn(cpn_installer::panel_perf_warm::spawn_startup_warm);
    // Keep the webmail admin owner bridge (login + session reuse) alive across webmail-only
    // updates that replace the hooked files without running any CPN heal.
    cpn_installer::tachyon_admin_bridge_install::spawn_bridge_watch();
    // Minimal installs ship firewalld stopped; bring it up with a safe baseline
    // unless the operator stopped it on purpose.
    std::thread::spawn(|| {
        let _ = cpn_installer::panel_ops_firewall_heal::heal_firewalld("panel start");
    });
    let session_id: String = rand::rng()
        .sample_iter(&Alphanumeric)
        .take(28)
        .map(char::from)
        .collect();
    let environment = cpn_installer::environment::inspect(listen_port).await;
    let remote = allow_remote_listen();
    if remote {
        if let Err(error) = cpn_installer::panel_service::save_allow_remote_preference(true) {
            eprintln!("cpn-installer: could not save allow_remote preference: {error}");
        }
        match cpn_installer::environment::open_installer_port(&environment).await {
            Ok(()) => {}
            Err(error) => eprintln!("Warning: {error}"),
        }
    }
    let mail_releases = cpn_installer::mail_releases::load_mail_releases().await;
    let maintenance = cpn_installer::maintenance_api::load_maintenance_info().await;
    let existing = detect_existing_install(VERSION);
    let (events, _) = broadcast::channel(256);
    let bootstrap_account = account_public_from_disk();
    let phase = if maintenance.existing_install {
        "maintenance"
    } else if bootstrap_account.is_some() {
        "completed"
    } else {
        "ready"
    };
    let has_bootstrap_account = bootstrap_account.is_some();
    let token =
        cpn_installer::paths::resume_or_new_installer_bootstrap_token(has_bootstrap_account, phase);
    let message = if maintenance.existing_install {
        format!(
            "CPN {} is already installed. Choose upgrade, repair, or continue config.",
            existing.package_version
        )
    } else if let Some(banner) =
        cpn_installer::foreign_panel::install_notice::format_detection_banner(
            &cpn_installer::foreign_panel::install_notice::detect_foreign_panels(),
        )
    {
        format!("The system is ready to continue.\n\n{banner}")
    } else {
        "The system is ready to continue".into()
    };
    let mut initial = InstallerStatus {
        phase,
        progress: 0,
        message,
        selected_server: existing.selected_server,
        selected_mail: existing.selected_mail,
        environment: Some(environment.clone()),
        error: None,
        language: cpn_installer::http_helpers::detect_system_language(),
        listen_port,
        panel_hostname: None,
        panel_public_url: None,
        port_migration: None,
        public_base_url: None,
        account: bootstrap_account,
        password_policy: default_password_policy(),
        panel_login_path: "/login".into(),
        panel_login_url: None,
        version: VERSION.into(),
        server_ready: existing.selected_server.is_some() || existing.has_manifest,
        mail_client_ready: false,
        mail_backend_ready: false,
        external_ports_configured: false,
        access_note: None,
        mail_releases,
        smtp: Some(smtp_status_public()),
        maintenance: Some(maintenance),
        restart_scheduled: false,
        foreign_panels: Vec::new(),
        install_path: None,
        install_path_target_id: None,
    };
    initial = enrich_status(initial, &token);
    cpn_installer::installer::persist_status_snapshot(&initial);
    let startup_hostname = initial.panel_hostname.clone();
    let startup_migration = initial.port_migration.clone();
    let mut host_seeds = environment.addresses.clone();
    if let Some(hostname) = startup_hostname.as_ref() {
        host_seeds.push(hostname.clone());
    }
    for alias in cpn_installer::panel_host_aliases::load_panel_host_aliases() {
        if !host_seeds.iter().any(|h| h.eq_ignore_ascii_case(&alias)) {
            host_seeds.push(alias);
        }
    }
    let mut allowed_hosts = build_allowed_hosts(listen_port, &host_seeds);
    // NAT / reverse-proxy public URL (for example host 2090 -> guest 2087).
    extend_allowed_hosts_with_public_url(&mut allowed_hosts);
    // Extra reverse-proxy hostnames (same install; see panel_host_aliases).
    extend_allowed_hosts_with_aliases(&mut allowed_hosts, listen_port);
    let state = Arc::new(AppState {
        status: std::sync::RwLock::new(initial),
        events,
        token: token.clone(),
        session_id,
        bind_port: listen_port,
        allow_remote: remote,
        allowed_hosts,
        cancel_requested: AtomicBool::new(false),
        active_child_pids: std::sync::Mutex::new(Vec::new()),
        install_log_detail: std::sync::Mutex::new(cpn_installer::installer::InstallLogDetail::Full),
    });
    println!("âœ“ The web installer is ready:");
    cpn_installer::motd::print_panel_ready_banner(
        VERSION,
        listen_port,
        startup_hostname.as_deref(),
    );
    if phase == "completed" && has_bootstrap_account {
        cpn_installer::paths::clear_installer_bootstrap_token();
        println!("Panel account is already set up. Open the login URL above (no installer token).");
    } else {
        match cpn_installer::paths::persist_bootstrap_token_for_startup(&token, remote) {
            Ok(Some(path)) => {
                if remote {
                    println!("  Bootstrap token file (mode 0600): {}", path.display());
                    println!("  Read once with: sudo cat {}", path.display());
                }
            }
            Ok(None) => {
                eprintln!(
                    "cpn-installer: could not persist bootstrap token file (continuing; token is printed for local bind)"
                );
            }
            Err(error) => {
                eprintln!("cpn-installer: {error}");
                std::process::exit(1);
            }
        }
    }
    if phase != "completed" || !has_bootstrap_account {
        if remote {
            println!(
                "  --allow-remote mode: listening on 0.0.0.0:{listen_port} (HTTP without TLS)."
            );
            println!(
                "  Do not open https://IP:{listen_port} (plain HTTP; browsers show ERR_SSL_PROTOCOL_ERROR)."
            );
            println!("  Prefer a hostname + reverse proxy on 443, or an SSH tunnel.");
            println!("  Prefer SSH tunnel or set the install cookie via first local visit.");
            println!(
                "  Bootstrap once: http://127.0.0.1:{listen_port}/?token=<full-token-from-secure-channel>"
            );
            println!(
                "  Token fingerprint (last 4): ...{}",
                &token[token.len().saturating_sub(4)..]
            );
            println!("  Full token also accepted via Authorization: Bearer or X-CPN-Token.");
        } else {
            println!("  http://127.0.0.1:{listen_port}/?token={token}");
            println!(
                "  Recommended remote access via SSH tunnel, for example:\n  ssh -L {listen_port}:127.0.0.1:{listen_port} user@host"
            );
            println!("  To listen on all interfaces: --allow-remote or CPN_ALLOW_REMOTE=1");
        }
    }
    println!("  Listen port: {listen_port} (change with --port, CPN_LISTEN_PORT, or the UI)");
    if let Some(hostname) = startup_hostname.as_ref() {
        println!(
            "  Panel hostname: https://{hostname}/login (DNS + reverse proxy on 443 -> {listen_port})"
        );
    }
    if let Some(migration) = startup_migration.as_ref() {
        println!(
            "  Port migration: {} -> {} ({}; expires unix {})",
            migration.old_port, migration.new_port, migration.mode, migration.expires_at
        );
    }
    println!("\nKeep this window open until you finish. Press Ctrl+C to stop.\n");
    println!("Tip: use `sudo cpn-installer --cli` for an SSH/CLI install without the browser.\n");
    let hosts = listen_hosts();
    if let Some(migration) = active_redirect_migration(listen_port) {
        let redirect_hosts = hosts.clone();
        tokio::spawn(async move {
            cpn_installer::port_redirect::run_redirect_listeners(redirect_hosts, migration).await;
        });
    }
    let cancel_state = state.clone();
    let auto_upgrade_state = state.clone();
    let mut server = HttpServer::new(move || {
        App::new()
            .wrap(cpn_installer::sidebar_access_guard::SidebarAccessGuard)
            .wrap(cpn_installer::panel_action_log_guard::ActionLogGuard)
            .wrap(cpn_installer::panel_flash_guard::FlashGuard)
            .wrap(cpn_installer::panel_maintenance_guard::PanelMaintenanceGuard)
            .app_data(web::Data::new(state.clone()))
            .app_data(web::JsonConfig::default().limit(64 * 1024))
            .app_data(web::PayloadConfig::new(64 * 1024))
            .service(root_page)
            .service(api_status)
            .service(status_page)
            .service(login_page)
            .service(login_services_status)
            .service(cpn_installer::tachyon_admin_bridge::tachyon_admin_verify)
            .service(cpn_installer::tachyon_admin_session::tachyon_admin_session)
            .service(cpn_logo)
            .service(cpn_installer::panel_static_assets::panel_stylesheet)
            .service(cpn_installer::panel_static_assets::panel_script)
            .service(favicon_ico)
            .service(favicon_svg)
            .service(apple_touch_icon)
            .service(cpn_brand_mark)
            .service(login_submit)
            .service(login_mfa_page)
            .service(login_mfa_submit)
            .service(passkey_login_start)
            .service(passkey_login_finish)
            .service(login_mfa_session)
            .service(passkey_mfa_start)
            .service(passkey_mfa_finish)
            .service(dashboard_page)
            .service(dashboard_ssh_security_review_snooze)
            .service(dashboard_ssh_security_review_show)
            .service(websites_page)
            .service(websites_list_page)
            // Static /websites/create before /websites/{domain} catch-all.
            .service(websites_create_page)
            .service(subdomains_page)
            .service(subdomains_create_page)
            .service(subdomains_create)
            .service(websites_manage)
            .service(websites_alias_add)
            .service(websites_alias_remove)
            .service(websites_cron_add)
            .service(websites_cron_update)
            .service(websites_cron_delete)
            .service(site_files_list)
            .service(site_files_page_route)
            .service(site_filemanager_alias)
            .service(site_files_op)
            .service(site_files_upload)
            .service(websites_preview_redirect)
            // Site preview image/refresh before /websites/{domain} catch-all.
            .service(site_preview_image)
            .service(site_preview_refresh)
            .service(websites_pretty_manage)
            .service(preview_mode_page)
            .service(preview_content)
            .service(websites_create)
            .service(websites_delete)
            .service(websites_suspend)
            .service(websites_resume)
            .service(websites_suspend_message)
            .service(websites_suspend_message_restore)
            .service(websites_mail_support)
            .service(websites_reset_placeholder)
            .service(websites_prefs)
            .service(websites_preview_prefs)
            .service(wordpress_overview_route)
            .service(wordpress_list_route)
            .service(wordpress_subsites_list_route)
            .service(wordpress_install_get)
            .service(wordpress_subsites_install_get)
            .service(wordpress_install_post)
            .service(wordpress_subsites_install_post)
            .service(wordpress_manage_route)
            .service(wordpress_scan_post)
            .service(wordpress_subsites_scan_post)
            .service(wordpress_ensure_wpcli_post)
            .service(wordpress_refresh_post)
            .service(wordpress_delete_post)
            .service(wordpress_plugin_install_post)
            .service(wordpress_theme_activate_post)
            .service(wordpress_toggle_search_post)
            .service(wordpress_toggle_debug_post)
            .service(wordpress_toggle_maintenance_post)
            .service(wordpress_toggle_password_post)
            .service(panel_color_mode_get)
            .service(panel_color_mode_set)
            .service(panel_minimalist_mode_get)
            .service(panel_minimalist_mode_set)
            .service(panel_dashboard_layout_get)
            .service(panel_dashboard_layout_set)
            .service(panel_dashboard_layout_restore)
            .service(dashboard_metrics)
            .service(panel_notifications_get)
            .service(panel_notifications_mark_read)
            .service(panel_notifications_push)
            .service(panel_notifications_remote_broadcast)
            .service(panel_feedback_submit)
            .service(websites_manage_metrics)
            .service(websites_manage_logs)
            .service(websites_git_post)
            .service(websites_clone_post)
            .service(websites_apps_get)
            .service(websites_apps_post)
            .service(websites_tools_csrf_get)
            .route(
                "/api/websites/terminal/ws",
                web::get().to(websites_terminal_ws),
            )
            .service(panel_design_get)
            .service(panel_design_save)
            .service(panel_design_preset)
            .service(panel_design_restore)
            .service(panel_themes_catalog)
            .service(panel_themes_asset)
            .service(panel_themes_redeem)
            .service(panel_themes_install)
            .service(panel_themes_uninstall)
            .service(panel_themes_update_all)
            .service(panel_themes_actions)
            .service(panel_themes_apply)
            .service(email_page)
            .service(email_account_create)
            .service(email_account_enable)
            .service(email_account_disable)
            .service(email_account_delete)
            .service(email_account_restore)
            .service(email_account_modify)
            .service(databases_page)
            .service(databases_install_mariadb)
            .service(databases_create)
            .service(databases_ftp_create)
            .service(docs_page)
            .service(documentation_alias)
            .service(docs_image)
            .service(packages_page)
            .service(packages_new_page)
            .service(packages_edit_page)
            .service(packages_create)
            .service(packages_update)
            .service(packages_duplicate)
            .service(packages_bulk)
            .service(packages_delete)
            .service(packages_assign)
            .service(apps_page)
            .service(apps_install)
            .service(apps_activate)
            .service(apps_deactivate)
            .service(apps_reinstall)
            .service(apps_uninstall)
            .service(apps_start)
            .service(apps_stop)
            .service(backups_page)
            .service(backups_run)
            .service(backups_delete)
            .service(backups_create_route)
            .service(backups_restore_route)
            .service(backups_restore_plan_route)
            .service(backups_restore_run)
            .service(backups_schedule_route)
            .service(backups_schedule_save)
            .service(backups_destinations_route)
            .service(backups_destinations_save)
            .service(backups_local_route)
            .service(backups_local_save)
            .service(backups_gdrive_route)
            .service(backups_gdrive_save)
            .service(backups_gdrive_test)
            .service(backups_remote_route)
            .service(backups_remote_save)
            .service(backups_remote_test)
            .service(backups_s3_route)
            .service(backups_s3_save)
            .service(backups_s3_test)
            .service(backups_ftp_route)
            .service(backups_ftp_save)
            .service(backups_ftp_test)
            .service(backups_dropbox_route)
            .service(backups_dropbox_save)
            .service(backups_dropbox_test)
            .service(backups_onedrive_route)
            .service(backups_onedrive_save)
            .service(backups_onedrive_test)
            .service(backups_incremental_route)
            .service(backups_incremental_save)
            .service(backups_incremental_run)
            .service(server_page)
            .service(panel_migrate_route)
            .service(panel_migrate_apply)
            .service(panel_migrate_wipe)
            .service(server_logs_route)
            .service(server_log_view_route)
            .service(server_services_page)
            .service(server_services_control)
            .service(system_repair_route)
            .service(system_repair_api_route)
            .service(system_repair_report_route)
            .service(system_repair_heal_route)
            .service(settings_system_repair_redirect)
            .service(server_openlitespeed_page)
            .service(server_openlitespeed_password_get)
            .service(server_openlitespeed_password)
            .service(server_openlitespeed_reset_cpn)
            .service(server_openlitespeed_guest)
            .service(server_openlitespeed_guest_remove)
            .service(server_litespeed_enterprise_page)
            .service(server_litespeed_page)
            .service(server_litespeed_plans_page)
            .service(server_litespeed_tier)
            .service(server_litespeed_serial)
            .service(server_litespeed_license_key)
            .service(server_litespeed_license_refresh)
            .service(server_litespeed_trial)
            .service(server_litespeed_webadmin_url)
            .service(server_litespeed_upgrade)
            .service(server_litespeed_downgrade)
            .service(server_processes_page)
            .service(server_cpn_usage_page)
            .service(server_processes_kill)
            .service(server_php_overview)
            .service(server_php_extensions)
            .service(server_php_extensions_install)
            .service(server_php_extensions_uninstall)
            // Actix: one Resource per path. Separate #[get]/#[post] .service() calls
            // drop the second method (POST /configs 404'd while GET worked).
            .service(
                web::resource("/server/php/extensions/set-default")
                    .route(web::get().to(server_php_extensions_set_default_get))
                    .route(web::post().to(server_php_extensions_set_default)),
            )
            .service(
                web::resource("/server/php/configs")
                    .route(web::get().to(server_php_configs))
                    .route(web::post().to(server_php_configs_post)),
            )
            .service(
                web::resource("/server/php/configs/set-default")
                    .route(web::get().to(server_php_configs_set_default_get))
                    .route(web::post().to(server_php_configs_set_default)),
            )
            .service(server_php_configs_save_basic)
            .service(server_php_configs_save_advanced)
            .service(server_php_configs_restart)
            .service(server_php_tuning)
            .service(server_packages_page)
            .service(server_docker_apps)
            .service(server_docker_containers)
            .service(server_docker_images)
            .service(docker_home)
            .service(docker_list_route)
            .service(docker_apps_route)
            .service(docker_apps_deploy)
            .service(docker_apps_action)
            .service(docker_images_route)
            .service(docker_logs_route)
            .service(docker_view_route)
            .service(docker_view_exec)
            .service(docker_export_route)
            .service(docker_container_action)
            .service(docker_image_pull)
            .service(docker_image_delete)
            .service(docker_image_prune)
            .service(docker_create_route)
            .service(docker_create_container)
            .service(docker_stacks_route)
            .service(docker_stack_create)
            .service(docker_stack_refresh)
            .service(server_files_asset_css)
            .service(server_files_asset_js)
            .service(server_files_list)
            .service(server_files_page)
            .service(server_files_post)
            .service(filemanager_alias)
            .service(server_filemanager_alias)
            .service(server_files_op)
            .service(server_files_upload)
            .service(server_dns_zones)
            .service(server_dns_zones_create_get)
            .service(server_dns_zones_create_post)
            .service(server_dns_zones_manage)
            .service(server_dns_zones_save)
            .service(server_dns_zones_delete)
            .service(server_dns_record_add)
            .service(server_dns_record_delete)
            .service(server_dns_nameservers)
            .service(server_dns_nameservers_add)
            .service(server_dns_nameservers_delete)
            .service(server_dns_defaults)
            .service(server_dns_defaults_save)
            .service(server_dns_nameservers_save)
            .service(cloudflare_dns_get)
            .service(server_cloudflare_redirect)
            .service(cloudflare_oauth_client_post)
            .service(cloudflare_oauth_connect_post)
            .service(cloudflare_oauth_callback_get)
            .service(cloudflare_oauth_disconnect_post)
            .service(cloudflare_settings_post)
            .service(cloudflare_test_post)
            .service(cloudflare_sync_post)
            .service(cloudflare_add_post)
            .service(cloudflare_update_post)
            .service(cloudflare_delete_post)
            .service(cloudflare_proxy_post)
            .service(settings_page)
            .service(settings_ui_prefs_save)
            .service(settings_cpn_settings_save)
            .service(settings_version_page)
            .service(settings_design_page)
            .service(settings_setup_page)
            .service(settings_setup_save)
            .service(settings_connect_page)
            .service(settings_site_messages_page)
            .service(settings_site_messages_save)
            .service(settings_site_messages_preview_site_ready)
            .service(settings_site_messages_restore_suspend)
            .service(settings_site_messages_restore_site_ready)
            .service(settings_site_messages_reset)
            .service(settings_error_messages_page)
            .service(settings_error_messages_save)
            .service(settings_markdown_preview)
            .service(settings_error_messages_preview)
            .service(settings_error_messages_restore_forbidden)
            .service(settings_error_messages_restore_not_found)
            .service(settings_error_messages_restore_internal)
            .service(settings_error_messages_restore_all)
            .service(settings_logs_page)
            .service(settings_logs_save)
            .service(settings_audit_page)
            .service(settings_audit_save)
            .service(settings_audit_export)
            .service(settings_port_page)
            .service(settings_port_ip_backup)
            .service(security_page)
            .service(security_firewall)
            .service(security_firewall_enable)
            .service(security_firewall_start)
            .service(security_firewall_stop)
            .service(security_firewall_reload)
            .service(security_firewall_rule_add)
            .service(security_firewall_rule_delete)
            .service(security_firewall_rules_import)
            .service(security_firewall_export_rules)
            .service(security_firewall_ban_add)
            .service(security_firewall_ban_unban)
            .service(security_firewall_ban_delete)
            .service(security_firewall_banned_import)
            .service(security_firewall_export_banned)
            .service(security_firewall_trusted_add)
            .service(security_firewall_trusted_delete)
            .service(security_firewall_rule_update)
            .service(security_firewall_ban_update)
            .service(security_firewall_trusted_update)
            .service(security_ssh)
            .service(security_ssh_toggle)
            .service(security_ssh_show_review)
            .service(security_fail2ban)
            .service(security_fail2ban_bans)
            .service(security_fail2ban_unban)
            .service(security_modsec)
            .service(security_modsec_rules)
            .service(security_rule_packs)
            .service(security_malware)
            .service(security_malware_run)
            .service(security_csf)
            .service(security_csf_install)
            .service(security_csf_enable)
            .service(security_ssl)
            .service(security_ssl_manage)
            .service(security_ssl_hostname)
            .service(security_ssl_hostname_enable)
            .service(security_ssl_mail)
            .service(security_ssl_mail_issue)
            .service(security_ssl_issue)
            .service(security_ssl_origin_backup)
            .service(security_ssl_issue_all)
            .service(security_ssl_renew)
            .service(security_ssl_restore_le)
            .service(security_ssl_mark_custom)
            .service(security_ssl_provider)
            .service(security_ssl_defaults)
            .service(security_ssl_upload)
            .service(users_plans_page)
            .service(users_profile_route)
            .service(users_profile_details_post)
            .service(users_profile_password_post)
            .service(users_profile_totp_begin)
            .service(users_profile_totp_confirm)
            .service(users_profile_totp_disable)
            .service(account_security_change_password_get)
            .service(account_security_change_password_post)
            .service(account_security_enroll_2fa_get)
            .service(account_security_enroll_cli)
            .service(account_security_enroll_cli_post)
            .service(account_security_enroll_2fa_begin_get)
            .service(account_security_enroll_2fa_begin)
            .service(account_security_enroll_2fa_confirm)
            .service(passkey_register_start)
            .service(passkey_register_finish)
            .service(passkey_delete_post)
            .service(passkey_rename_post)
            .service(users_list_route)
            .service(users_manage_fragment_route)
            .service(users_admin_details_post)
            .service(users_assign_package_post)
            .service(users_create_get)
            .service(users_create_post)
            .service(users_modify_get)
            .service(users_password_post)
            .service(users_delete_post)
            .service(users_rename_post)
            .service(users_status_post)
            .service(users_reseller_route)
            .service(users_reseller_promote_post)
            .service(users_reseller_demote_post)
            .service(users_reseller_quotas_post)
            .service(users_reseller_branding_post)
            .service(users_reseller_assign_post)
            .service(users_reseller_unassign_post)
            .service(users_reseller_create_user_post)
            .service(users_subusers_get)
            .service(users_subusers_create_post)
            .service(users_subusers_capabilities_post)
            .service(users_subusers_delete_post)
            .service(api_access_route)
            .service(api_access_create_post)
            .service(api_access_revoke_post)
            .service(acl_create_get)
            .service(acl_create_post)
            .service(acl_modify_get)
            .service(acl_delete_post)
            .service(sidebar_acl_get)
            .service(sidebar_acl_post)
            .service(sidebar_acl_delete_post)
            .service(email_accounts_route)
            .service(email_create_route)
            .service(email_forwarding_route)
            .service(email_forwarding_save)
            .service(email_forwarding_delete)
            .service(email_forwarding_apply)
            .service(email_autoresponders_route)
            .service(email_autoresponders_save)
            .service(email_autoresponders_delete)
            .service(email_filters_route)
            .service(email_filters_save)
            .service(email_filters_delete)
            .service(email_lists_route)
            .service(email_lists_create)
            .service(email_lists_member_add)
            .service(email_lists_member_delete)
            .service(email_lists_delete)
            .service(email_lists_apply)
            .service(email_catchall_route)
            .service(email_catchall_save)
            .service(email_dkim_route)
            .service(email_dkim_ensure)
            .service(email_webmail_route)
            .service(email_webmail_app_route)
            .service(email_webmail_settings_save)
            .service(email_webmail_regenerate_path)
            .service(email_mta_sts_route)
            .service(email_mta_sts_save)
            .service(email_mta_sts_push_cf)
            .service(email_bimi_route)
            .service(email_bimi_save)
            .service(email_bimi_push_cf)
            .service(email_proton_route)
            .service(email_proton_save)
            .service(email_delivery_route)
            .service(email_pattern_fwd)
            .service(email_pattern_fwd_save)
            .service(email_pattern_fwd_delete)
            .service(email_pattern_fwd_apply)
            .service(email_limits)
            .service(email_limits_save)
            .service(email_limits_delete)
            .service(email_password)
            .service(email_password_save)
            .service(email_debugger)
            .service(email_queue)
            .service(email_queue_flush)
            .service(email_queue_delete)
            .service(email_queue_delete_all)
            .service(email_spamassassin)
            .service(email_spamassassin_enable)
            .service(email_rspamd)
            .service(email_rspamd_enable)
            .service(email_mailscanner)
            .service(email_mailscanner_enable)
            .service(email_marketing)
            .service(email_marketing_list)
            .service(email_marketing_recipient)
            .service(email_marketing_send)
            .service(email_plus)
            .service(email_plus_save)
            .service(databases_all_route)
            .service(databases_create_get)
            .service(databases_create_post)
            .service(databases_delete_get)
            .service(databases_delete_post)
            .service(databases_password_get)
            .service(databases_password_post)
            .service(databases_manager_route)
            .service(databases_phpmyadmin_route)
            .service(databases_phpmyadmin_open)
            .service(ftp_overview_route)
            .service(ftp_accounts_route)
            .service(ftp_create)
            .service(ftp_create_post)
            .service(ftp_delete)
            .service(ftp_delete_post)
            .service(ftp_reset)
            .service(ftp_reset_post)
            .service(ftp_reset_password_post)
            .service(plugins_page)
            .service(plugins_settings_page)
            .service(plugins_settings_save)
            .service(plugins_dashboard_page)
            .service(plugins_mr_agent_page)
            .service(plugins_mr_agent_host_policy)
            .service(plugins_mr_agent_setup)
            .service(plugins_mr_agent_prune)
            .service(plugins_mr_agent_stats)
            .service(plugins_float_asset)
            .service(plugins_float_chat)
            .service(plugins_install)
            .service(plugins_install_cpn)
            .service(plugins_install_host)
            .service(plugins_activate_host)
            .service(plugins_deactivate_host)
            .service(plugins_uninstall)
            .service(plugins_uninstall_cpn)
            .service(plugins_uninstall_host)
            .service(plugins_enable)
            .service(plugins_enable_cpn)
            .service(plugins_disable)
            .service(plugins_disable_cpn)
            .service(panel_alias)
            .service(logout_get)
            .service(logout_post)
            .service(api_logout_get)
            .service(api_logout_post)
            .service(forgot_password_page)
            .service(forgot_password_submit)
            .service(reset_password_page)
            .service(reset_password_submit)
            .service(set_language)
            .service(set_listen_port)
            .service(set_install_path)
            .service(bootstrap_session)
            .service(account_setup)
            .service(start_install)
            .service(start_mail_install)
            .service(cpn_installer::maintenance_api::api_version_check)
            .service(cpn_installer::maintenance_api::api_version_source_get)
            .service(cpn_installer::maintenance_api::api_version_source_post)
            .service(cpn_installer::maintenance_api_branches::api_version_branches)
            .service(cpn_installer::auto_upgrade_api::api_auto_upgrade_get)
            .service(cpn_installer::auto_upgrade_api::api_auto_upgrade_post)
            .service(cpn_installer::auto_upgrade_api::api_auto_upgrade_check)
            .service(cpn_installer::maintenance_api::api_releases)
            .service(cpn_installer::maintenance_api::api_maintenance_status)
            .service(cpn_installer::maintenance_api::start_maintenance)
            .service(cpn_installer::panel_maintenance_api::api_panel_maintenance)
            .service(cpn_installer::panel_maintenance_api::maintenance_page)
            .route("/api/events", web::get().to(websocket))
            // SOGo groupware mount: CalDAV/CardDAV clients speak WebDAV verbs (PROPFIND,
            // REPORT, OPTIONS, MKCALENDAR, MOVE, ...) that the method-guarded catch-all below
            // never matches. Route the mount and its well-known aliases without a method
            // guard; panel_catch_all dispatches to the SOGo proxy when SOGo is installed and
            // falls through to the normal panel handling otherwise.
            .route("/SOGo", web::route().to(sogo_mount_route))
            .route("/SOGo/{path:.*}", web::route().to(sogo_mount_route))
            .route("/SOGo.woa/{path:.*}", web::route().to(sogo_mount_route))
            .route("/.well-known/caldav", web::route().to(sogo_mount_route))
            .route("/.well-known/carddav", web::route().to(sogo_mount_route))
            // Dedicated phpMyAdmin mount (must not fall through to installer SPA).
            .route(
                "/phpmyadmin",
                web::route()
                    .guard(
                        guard::Any(guard::Get())
                            .or(guard::Head())
                            .or(guard::Post())
                            .or(guard::Put())
                            .or(guard::Patch())
                            .or(guard::Delete()),
                    )
                    .to(phpmyadmin_mount_proxy),
            )
            .route(
                "/phpmyadmin/{path:.*}",
                web::route()
                    .guard(
                        guard::Any(guard::Get())
                            .or(guard::Head())
                            .or(guard::Post())
                            .or(guard::Put())
                            .or(guard::Patch())
                            .or(guard::Delete()),
                    )
                    .to(phpmyadmin_mount_proxy),
            )
            .route(
                "/ols",
                web::route()
                    .guard(
                        guard::Any(guard::Get())
                            .or(guard::Head())
                            .or(guard::Post())
                            .or(guard::Put())
                            .or(guard::Patch())
                            .or(guard::Delete()),
                    )
                    .to(ols_webadmin_mount_proxy),
            )
            .route(
                "/ols/{path:.*}",
                web::route()
                    .guard(
                        guard::Any(guard::Get())
                            .or(guard::Head())
                            .or(guard::Post())
                            .or(guard::Put())
                            .or(guard::Patch())
                            .or(guard::Delete()),
                    )
                    .to(ols_webadmin_mount_proxy),
            )
            // Use Any/or for methods. Chained .method() guards are AND'd and never match.
            .route(
                "/{path:.*}",
                web::route()
                    .guard(
                        guard::Any(guard::Get())
                            .or(guard::Head())
                            .or(guard::Post())
                            .or(guard::Put())
                            .or(guard::Patch())
                            .or(guard::Delete()),
                    )
                    .to(panel_catch_all),
            )
    })
    .keep_alive(actix_web::http::KeepAlive::Disabled)
    // Actix answers `408 Request Timeout` when a worker cannot read a request head within
    // this budget (default 5s). Panel handlers do synchronous host probes, so a briefly busy
    // worker must not turn healthy pages (enroll-2fa, plugins, docker) into 408 for the browser.
    .client_request_timeout(std::time::Duration::from_secs(30))
    // GHA matrix guests often expose 1 CPU. One Actix worker + sync install
    // work freezes /api/status for the whole smoke. Keep at least four workers so a
    // couple of slow sync handlers cannot starve login and the MFA enroll gate.
    .workers(std::cmp::max(
        4,
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2),
    ));
    for host in &hosts {
        server = server.bind((host.as_str(), listen_port))?;
    }
    println!(
        "Listening on port {listen_port} (hosts: {})",
        hosts.join(", ")
    );
    let _ = std::io::Write::flush(&mut std::io::stdout());
    cpn_installer::panel_phonehome::spawn_phonehome_worker().await;
    cpn_installer::auto_upgrade_run::spawn_auto_upgrade_worker(auto_upgrade_state).await;
    let running = server.run();
    let handle = running.handle();
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let mut sigterm = signal(SignalKind::terminate()).ok();
            let mut sigint = signal(SignalKind::interrupt()).ok();
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = async {
                    if let Some(ref mut s) = sigterm { s.recv().await; }
                } => {}
                _ = async {
                    if let Some(ref mut s) = sigint { s.recv().await; }
                } => {}
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        cancel_state.request_cancel();
        handle.stop(true).await;
    });
    let result = running.await;
    if remote {
        let _ = cpn_installer::environment::close_installer_port(&environment).await;
    }
    result
}
