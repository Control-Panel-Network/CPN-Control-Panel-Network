//! Authenticated Panel section routes and mutating actions.

use crate::auth_api::panel_user_from_request;
use crate::installer::AppState;
use crate::login_next::login_redirect;
use crate::packages::require_site_create_allowed;
use crate::panel_admin::is_panel_admin;
use crate::panel_hub_http::{
    authenticated_panel_shell, captured_session_exp, html_blocking, html_blocking_shell_fn,
    panel_shell_blocking,
};
use crate::panel_hub_pages_category_overviews::websites_hub_main;
use crate::panel_hub_routes::{databases_hub_html, email_hub_html};
use crate::panel_ops_ssl_origin_retry::spawn_origin_backup_pass;
use crate::panel_plugin_settings::{
    plugin_dashboard_main, plugin_settings_main_with_tab, settings_from_form,
};
use crate::panel_plugins::{PluginsPageQuery, plugins_main};
use crate::panel_sections::{
    run_mariadb_install, set_websites_docroot_pref, set_websites_remote_preview_pref,
};
use crate::panel_website_manage::website_manage_main;
use crate::panel_websites_create_ui::{
    require_domain_in_cloudflare_zones, resolve_create_domain, subdomains_create_main,
    websites_create_main,
};
use crate::panel_websites_list_ui::{subdomains_main, websites_main};
use crate::plugin_activation::{
    activate_host_plugin_for_domain, deactivate_host_plugin_for_domain, install_host_plugin,
    is_host_owned_install, is_host_scoped_plugin, is_site_installable_plugin,
    uninstall_host_plugin,
};
use crate::plugin_cpn_scope::{
    install_cpn_plugin, is_cpn_domain, parse_cpn_owner, set_cpn_plugin_enabled,
    uninstall_cpn_plugin,
};
use crate::plugins::{install_plugin, set_plugin_enabled, uninstall_plugin};
use crate::plugins_settings::{
    declared_settings_fields, load_plugin_settings, save_plugin_settings,
};
use crate::site_acl::{SitePerm, require_manage_site, sites_manageable_by};
pub use crate::site_preview_thumb_routes::{site_preview_image, site_preview_refresh};
use crate::sites::{
    SiteModify, SuspendActor, create_site_with_ssl, delete_site_with_dns_report, modify_site,
};
pub use crate::website_preview_routes::{
    preview_content, preview_mode_page, websites_pretty_manage, websites_preview_redirect,
};
use actix_web::{HttpRequest, HttpResponse, get, post, web};
use std::sync::Arc;

pub use crate::panel_app_routes::{
    apps_activate, apps_deactivate, apps_install, apps_page, apps_reinstall, apps_start, apps_stop,
    apps_uninstall,
};
pub use crate::panel_backup_routes::{backups_delete, backups_page, backups_run};
pub use crate::panel_mail_routes::{
    email_account_create, email_account_delete, email_account_disable, email_account_enable,
    email_account_modify, email_account_restore,
};

fn require_panel_user(state: &AppState, http: &HttpRequest) -> Option<String> {
    panel_user_from_request(state, http)
}

fn html_ok(body: String) -> HttpResponse {
    HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(body)
}

#[get("/websites")]
pub async fn websites_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if query
        .get("view")
        .map(|v| v.trim().eq_ignore_ascii_case("create"))
        .unwrap_or(false)
    {
        return HttpResponse::SeeOther()
            .append_header(("Location", "/websites/create"))
            .finish();
    }
    if query.contains_key("q")
        || query.contains_key("notice")
        || query.contains_key("error")
        || query
            .get("view")
            .map(|v| v.trim().eq_ignore_ascii_case("list"))
            .unwrap_or(false)
    {
        let mut loc = String::from("/websites/list");
        let mut first = true;
        for (key, value) in query.iter() {
            if key == "view" {
                continue;
            }
            loc.push(if first { '?' } else { '&' });
            first = false;
            loc.push_str(key);
            loc.push('=');
            loc.push_str(&urlencoding_simple(value));
        }
        return HttpResponse::SeeOther()
            .append_header(("Location", loc))
            .finish();
    }
    html_blocking_shell_fn(&http, user, "websites", "Websites", websites_hub_main).await
}

#[get("/websites/list")]
pub async fn websites_list_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let q = query.get("q").cloned();
    let page = query.get("page").cloned();
    let per_page = query.get("per_page").cloned();
    let mode = query.get("mode").cloned();
    let session_exp = captured_session_exp(&http);
    let spa = crate::panel_spa_nav::request_wants_spa_fragment(&http);
    spawn_origin_backup_pass();
    html_blocking(move || {
        let body = websites_main(
            &user,
            notice.as_deref(),
            error.as_deref(),
            q.as_deref(),
            page.as_deref(),
            per_page.as_deref(),
            mode.as_deref(),
        );
        crate::panel_spa_nav::with_spa_fragment(spa, || {
            panel_shell_blocking(&user, "websites", "List Websites", &body, session_exp)
        })
    })
    .await
}

#[get("/websites/create")]
pub async fn websites_create_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "websites",
        "Create Website",
        &websites_create_main(&user, notice, error),
    ))
}

#[get("/subdomains")]
pub async fn subdomains_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if query
        .get("view")
        .map(|v| v.trim().eq_ignore_ascii_case("create"))
        .unwrap_or(false)
    {
        return HttpResponse::SeeOther()
            .append_header(("Location", "/subdomains/create"))
            .finish();
    }
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let q = query.get("q").cloned();
    let page = query.get("page").cloned();
    let per_page = query.get("per_page").cloned();
    let mode = query.get("mode").cloned();
    let session_exp = captured_session_exp(&http);
    let spa = crate::panel_spa_nav::request_wants_spa_fragment(&http);
    spawn_origin_backup_pass();
    html_blocking(move || {
        let body = subdomains_main(
            &user,
            notice.as_deref(),
            error.as_deref(),
            q.as_deref(),
            page.as_deref(),
            per_page.as_deref(),
            mode.as_deref(),
        );
        crate::panel_spa_nav::with_spa_fragment(spa, || {
            panel_shell_blocking(&user, "websites", "Sub-domains", &body, session_exp)
        })
    })
    .await
}

#[get("/subdomains/create")]
pub async fn subdomains_create_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    let parent = query.get("parent").map(String::as_str);
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "websites",
        "Create Sub-domain",
        &subdomains_create_main(&user, parent, notice, error),
    ))
}

#[derive(Debug, serde::Deserialize)]
pub struct SiteCreateForm {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    cf_zone: String,
    #[serde(default)]
    cf_subdomain: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    docroot: String,
}

fn create_redirect(path: &str, key: &str, message: &str) -> HttpResponse {
    HttpResponse::SeeOther()
        .append_header((
            "Location",
            format!("{}?{}={}", path, key, urlencoding_simple(message)),
        ))
        .finish()
}

#[post("/websites/create")]
pub async fn websites_create(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteCreateForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let admin = crate::packages::is_panel_admin(&user);
    let self_owner = crate::panel_subusers::resource_owner_for(&user);
    let owner = if form.owner.trim().is_empty() {
        self_owner
    } else if admin {
        form.owner.trim().to_string()
    } else {
        // Non-admins (including sub-users) create under their resource owner.
        self_owner
    };
    let cloudflare_mode =
        crate::panel_ops_cloudflare::cloudflare_configured() && !form.cf_zone.trim().is_empty();
    let domain = match resolve_create_domain(
        &form.domain,
        &form.cf_zone,
        &form.cf_subdomain,
        cloudflare_mode,
    ) {
        Ok(d) => d,
        Err(error) => return create_redirect("/websites/create", "error", &error),
    };
    if crate::backups::is_subdomain_site(&domain)
        || crate::sites::resolve_parent_domain(&domain)
            .ok()
            .flatten()
            .is_some()
    {
        return create_redirect(
            "/websites/create",
            "error",
            "Use Create Sub-domain for nested sites. List Websites is for main domains only.",
        );
    }
    if let Err(error) = require_domain_in_cloudflare_zones(&domain) {
        return create_redirect("/websites/create", "error", &error);
    }
    // Package users cannot override docroot (ACL / package path layout).
    let docroot = if admin { form.docroot.trim() } else { "" };
    if let Err(error) = require_site_create_allowed(&owner, &domain) {
        return create_redirect("/websites/create", "error", &error);
    }
    let result = create_site_with_ssl(
        &domain,
        &owner,
        if docroot.is_empty() {
            None
        } else {
            Some(docroot)
        },
        None,
        None,
        None,
    );
    match result {
        Ok((site, report)) => {
            let mut notice = format!("Created {} at {}.", site.domain, site.docroot);
            if !report.steps.is_empty() {
                notice.push(' ');
                notice.push_str(&report.steps.join(" | "));
            }
            if !report.warnings.is_empty() {
                notice.push_str(" Warnings: ");
                notice.push_str(&report.warnings.join(" | "));
            }
            create_redirect("/websites/list", "notice", &notice)
        }
        Err(error) => create_redirect("/websites/create", "error", &error),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct SubdomainCreateForm {
    #[serde(default)]
    parent: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    docroot: String,
    /// HTML checkbox: present when "Enable mail support" is checked.
    #[serde(default)]
    mail_support: Option<String>,
    #[serde(default)]
    mail_dns_mode: String,
}

#[post("/subdomains/create")]
pub async fn subdomains_create(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SubdomainCreateForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let admin = crate::packages::is_panel_admin(&user);
    let self_owner = crate::panel_subusers::resource_owner_for(&user);
    let owner = if form.owner.trim().is_empty() {
        self_owner
    } else if admin {
        form.owner.trim().to_string()
    } else {
        self_owner
    };
    let parent = match crate::sites::normalize_domain(&form.parent) {
        Ok(d) => d,
        Err(error) => return create_redirect("/subdomains/create", "error", &error),
    };
    if crate::backups::is_subdomain_site(&parent) {
        return create_redirect(
            "/subdomains/create",
            "error",
            "Parent must be a main website, not another sub-domain.",
        );
    }
    if crate::sites::load_site(&parent).is_err() {
        return create_redirect(
            "/subdomains/create",
            "error",
            &format!("Parent website `{parent}` was not found. Create it under Websites first."),
        );
    }
    let label = form.label.trim().trim_matches('.').to_ascii_lowercase();
    if label.is_empty() {
        return create_redirect(
            "/subdomains/create",
            "error",
            "Sub-domain label is required (for example blog).",
        );
    }
    if label.contains('.') {
        return create_redirect(
            "/subdomains/create",
            "error",
            "Enter a single label only (blog), not a full FQDN.",
        );
    }
    let domain = format!("{label}.{parent}");
    let domain = match crate::sites::normalize_domain(&domain) {
        Ok(d) => d,
        Err(error) => return create_redirect("/subdomains/create", "error", &error),
    };
    match crate::sites::resolve_parent_domain(&domain) {
        Ok(Some(resolved)) if resolved.eq_ignore_ascii_case(&parent) => {}
        Ok(Some(other)) => {
            return create_redirect(
                "/subdomains/create",
                "error",
                &format!("Resolved parent `{other}` does not match selected parent `{parent}`."),
            );
        }
        Ok(None) => {
            return create_redirect(
                "/subdomains/create",
                "error",
                "Could not resolve parent for this sub-domain.",
            );
        }
        Err(error) => return create_redirect("/subdomains/create", "error", &error),
    }
    if let Err(error) = require_domain_in_cloudflare_zones(&domain) {
        return create_redirect("/subdomains/create", "error", &error);
    }
    let docroot = if admin { form.docroot.trim() } else { "" };
    if let Err(error) = require_site_create_allowed(&owner, &domain) {
        return create_redirect("/subdomains/create", "error", &error);
    }
    let want_mail = form
        .mail_support
        .as_deref()
        .map(|v| {
            let v = v.trim();
            v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false);
    let mail_mode = crate::sites::MailDnsMode::parse(&form.mail_dns_mode);
    let result = create_site_with_ssl(
        &domain,
        &owner,
        if docroot.is_empty() {
            None
        } else {
            Some(docroot)
        },
        None,
        None,
        None,
    );
    match result {
        Ok((site, report)) => {
            let mut notice = format!("Created sub-domain {} at {}.", site.domain, site.docroot);
            if !report.steps.is_empty() {
                notice.push(' ');
                notice.push_str(&report.steps.join(" | "));
            }
            if !report.warnings.is_empty() {
                notice.push_str(" Warnings: ");
                notice.push_str(&report.warnings.join(" | "));
            }
            if want_mail {
                match crate::site_mail_support::enable_mail_support(&site.domain, Some(mail_mode))
                {
                    Ok(msg) => {
                        notice.push(' ');
                        notice.push_str(&msg);
                    }
                    Err(e) => {
                        notice.push_str(" Mail support warning: ");
                        notice.push_str(&e);
                    }
                }
            }
            create_redirect("/subdomains", "notice", &notice)
        }
        Err(error) => create_redirect("/subdomains/create", "error", &error),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct SiteDeleteForm {
    #[serde(default)]
    domain: String,
}

#[post("/websites/delete")]
pub async fn websites_delete(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteDeleteForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = form.domain.trim();
    let list_path = if crate::backups::is_subdomain_site(domain) {
        "/subdomains"
    } else {
        "/websites/list"
    };
    match delete_site_with_dns_report(domain) {
        Ok(dns_note) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "{list_path}?notice={}",
                    urlencoding_simple(&format!("Deleted {}. {}", domain, dns_note))
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("{list_path}?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct WebsitePrefsForm {
    #[serde(default)]
    show_document_roots: String,
}

#[post("/websites/prefs")]
pub async fn websites_prefs(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<WebsitePrefsForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let show = matches!(form.show_document_roots.trim(), "1" | "true" | "on" | "yes");
    match set_websites_docroot_pref(show) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/list?notice={}",
                    urlencoding_simple(if show {
                        "Document roots visible"
                    } else {
                        "Document roots hidden"
                    })
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct WebsitePreviewPrefsForm {
    #[serde(default)]
    remote_site_previews: String,
}

/// Toggle the Microlink screenshot fallback used by Site preview thumbnails.
#[post("/websites/preview-prefs")]
pub async fn websites_preview_prefs(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<WebsitePreviewPrefsForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let enabled = matches!(
        form.remote_site_previews.trim(),
        "1" | "true" | "on" | "yes"
    );
    match set_websites_remote_preview_pref(enabled) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/list?notice={}",
                    urlencoding_simple(if enabled {
                        "Screenshot service thumbnails enabled"
                    } else {
                        "Screenshot service thumbnails disabled"
                    })
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[get("/websites/manage")]
pub async fn websites_manage(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = query.get("domain").map(String::as_str).unwrap_or("");
    let tab = query.get("tab").map(String::as_str);
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    match require_manage_site(&user, domain, SitePerm::Enable) {
        Ok(site) => {
            let tab_l = tab.unwrap_or("").trim().to_ascii_lowercase();
            if tab_l == "apps" || tab_l == "applications" {
                let user_owned = user.clone();
                let notice_owned = notice.map(str::to_string);
                let error_owned = error.map(str::to_string);
                let session_exp = captured_session_exp(&http);
                return crate::panel_hub_http::html_blocking(move || {
                    panel_shell_blocking(
                        &user_owned,
                        "websites",
                        &format!("Manage {}", site.domain),
                        &website_manage_main(
                            &site,
                            &user_owned,
                            Some("apps"),
                            notice_owned.as_deref(),
                            error_owned.as_deref(),
                        ),
                        session_exp,
                    )
                })
                .await;
            }
            html_ok(authenticated_panel_shell(
                &http,
                &user,
                "websites",
                &format!("Manage {}", site.domain),
                &website_manage_main(&site, &user, tab, notice, error),
            ))
        }
        Err(err) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&err)),
            ))
            .finish(),
    }
}

#[post("/websites/suspend")]
pub async fn websites_suspend(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteDeleteForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish();
    }
    match modify_site(
        &form.domain,
        SiteModify {
            enabled: Some(false),
            suspended_by: Some(Some(if is_panel_admin(&user) {
                SuspendActor::Admin
            } else {
                SuspendActor::Owner
            })),
            ..Default::default()
        },
    ) {
        Ok(site) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&notice={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple("Site suspended")
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[post("/websites/resume")]
pub async fn websites_resume(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteDeleteForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish();
    }
    match modify_site(
        &form.domain,
        SiteModify {
            enabled: Some(true),
            suspended_by: Some(None),
            ..Default::default()
        },
    ) {
        Ok(site) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&notice={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple("Site resumed")
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct SuspendMessageForm {
    domain: String,
    #[serde(default)]
    owner_suspend_message: String,
}

#[post("/websites/suspend-message")]
pub async fn websites_suspend_message(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SuspendMessageForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish();
    }
    match modify_site(
        &form.domain,
        SiteModify {
            owner_suspend_message: Some(form.owner_suspend_message.clone()),
            ..Default::default()
        },
    ) {
        Ok(site) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&notice={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple("Suspend message saved")
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&error={}",
                    urlencoding_simple(form.domain.trim()),
                    urlencoding_simple(&error)
                ),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct SiteMailSupportForm {
    domain: String,
    #[serde(default)]
    mail_support: Option<String>,
    #[serde(default)]
    mail_dns_mode: String,
}

#[post("/websites/mail-support")]
pub async fn websites_mail_support(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteMailSupportForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish();
    }
    let enable = form
        .mail_support
        .as_deref()
        .map(|v| {
            let v = v.trim();
            v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true")
        })
        .unwrap_or(false);
    match crate::site_mail_support::apply_mail_support_form(
        &form.domain,
        enable,
        &form.mail_dns_mode,
    ) {
        Ok(msg) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&notice={}",
                    urlencoding_simple(form.domain.trim()),
                    urlencoding_simple(&msg)
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&error={}",
                    urlencoding_simple(form.domain.trim()),
                    urlencoding_simple(&error)
                ),
            ))
            .finish(),
    }
}

#[post("/websites/suspend-message/restore")]
pub async fn websites_suspend_message_restore(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteDeleteForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/websites/list?error={}", urlencoding_simple(&error)),
            ))
            .finish();
    }
    match modify_site(
        &form.domain,
        SiteModify {
            owner_suspend_message: Some(String::new()),
            ..Default::default()
        },
    ) {
        Ok(site) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&notice={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple("Suspend message restored to panel default")
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&error={}",
                    urlencoding_simple(form.domain.trim()),
                    urlencoding_simple(&error)
                ),
            ))
            .finish(),
    }
}

#[post("/websites/reset-placeholder")]
pub async fn websites_reset_placeholder(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<SiteDeleteForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let site = match require_manage_site(&user, &form.domain, SitePerm::Enable) {
        Ok(site) => site,
        Err(error) => {
            return HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    format!("/websites/list?error={}", urlencoding_simple(&error)),
                ))
                .finish();
        }
    };
    match crate::site_messages::reset_placeholder_index(&site.docroot) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&notice={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple("Placeholder index.html reset")
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/websites/manage?domain={}&tab=config&error={}",
                    urlencoding_simple(&site.domain),
                    urlencoding_simple(&error)
                ),
            ))
            .finish(),
    }
}

#[get("/email")]
pub async fn email_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let status = state
        .status
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    let _ = (status, notice, error);
    html_blocking_shell_fn(&http, user, "email", "Email", email_hub_html).await
}

#[get("/databases")]
pub async fn databases_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    let _ = (notice, error);
    html_blocking_shell_fn(
        &http,
        user,
        "databases",
        "Databases & FTP",
        databases_hub_html,
    )
    .await
}

#[post("/databases/install-mariadb")]
pub async fn databases_install_mariadb(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match run_mariadb_install() {
        Ok(message) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/databases/manager?notice={}", urlencoding_simple(&message)),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/databases/manager?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct DatabaseCreateForm {
    #[serde(default)]
    name: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    domain: String,
}

#[post("/databases/create")]
pub async fn databases_create(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<DatabaseCreateForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let owner = if form.owner.trim().is_empty() {
        user.clone()
    } else if crate::packages::is_panel_admin(&user) {
        form.owner.trim().to_string()
    } else {
        user.clone()
    };
    let result = crate::packages::require_quota(&owner, crate::packages::QuotaResource::Databases)
        .and_then(|_| {
            crate::packages::require_quota(&owner, crate::packages::QuotaResource::DatabaseDiskMb)
        })
        .and_then(|_| crate::resource_accounts::create_database(&owner, &form.name, &form.domain));
    match result {
        Ok(db) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/databases?notice={}",
                    urlencoding_simple(&format!("Registered database {}", db.name))
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/databases?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct FtpCreateForm {
    #[serde(default)]
    username: String,
    #[serde(default)]
    owner: String,
    #[serde(default)]
    domain: String,
}

#[post("/databases/ftp-create")]
pub async fn databases_ftp_create(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<FtpCreateForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let owner = if form.owner.trim().is_empty() {
        user.clone()
    } else if crate::packages::is_panel_admin(&user) {
        form.owner.trim().to_string()
    } else {
        user.clone()
    };
    let result =
        crate::packages::require_quota(&owner, crate::packages::QuotaResource::FtpAccounts)
            .and_then(|_| {
                crate::resource_accounts::create_ftp_account(&owner, &form.username, &form.domain)
            });
    match result {
        Ok(ftp) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!(
                    "/databases?notice={}",
                    urlencoding_simple(&format!("Registered FTP account {}", ftp.username))
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                format!("/databases?error={}", urlencoding_simple(&error)),
            ))
            .finish(),
    }
}

#[get("/plugins")]
pub async fn plugins_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    // Legacy Host packages tab: send bookmarks to unified Store Host category.
    if matches!(
        query.get("view").map(String::as_str),
        Some("host") | Some("apps")
    ) {
        let mut loc = String::from("/plugins?view=store&target=host");
        for (key, value) in query.iter() {
            if key == "view" || key == "category" {
                continue;
            }
            if value.trim().is_empty() {
                continue;
            }
            loc.push('&');
            loc.push_str(key);
            loc.push('=');
            loc.push_str(&urlencoding_simple(value));
        }
        return HttpResponse::MovedPermanently()
            .append_header(("Location", loc))
            .finish();
    }
    if query.get("view").is_none()
        && !query.contains_key("view-store")
        && !query.contains_key("notice")
        && !query.contains_key("error")
        && !query.contains_key("q")
        && !query.contains_key("category")
        && !query.contains_key("status")
        && !query.contains_key("domain")
        && !query.contains_key("partial")
    {
        return html_ok(authenticated_panel_shell(
            &http,
            &user,
            "plugins",
            "Plugins",
            &crate::panel_hub_pages_category_overviews::plugins_hub_main(),
        ));
    }
    let view = if query.contains_key("view-store")
        || query.get("view").map(String::as_str) == Some("store")
        || query.get("view").map(String::as_str) == Some("view-store")
    {
        "store".to_string()
    } else if query.get("view").map(String::as_str) == Some("overview") {
        return html_ok(authenticated_panel_shell(
            &http,
            &user,
            "plugins",
            "Plugins",
            &crate::panel_hub_pages_category_overviews::plugins_hub_main(),
        ));
    } else {
        query
            .get("view")
            .cloned()
            .unwrap_or_else(|| "installed".to_string())
    };
    let view = view.as_str();
    let layout = query.get("layout").map(String::as_str).unwrap_or("grid");
    let q = query.get("q").map(String::as_str).unwrap_or("");
    let category = query.get("category").map(String::as_str).unwrap_or("");
    let status = query.get("status").map(String::as_str).unwrap_or("");
    let domain = query.get("domain").map(String::as_str).unwrap_or("");
    let store_target = query.get("target").map(String::as_str).unwrap_or("");
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    let refresh = query.get("refresh").map(String::as_str) == Some("1");
    let mode = query.get("mode").map(String::as_str).unwrap_or("page");
    let page = crate::panel_plugins_spa::page_from_query(
        query.get("page").map(String::as_str).unwrap_or("1"),
    );
    let per_page = crate::panel_plugins_spa::per_page_from_query(
        query.get("per_page").map(String::as_str).unwrap_or("4"),
    );
    let partial = query.get("partial").map(String::as_str) == Some("1")
        || http
            .headers()
            .get("X-CPN-Partial")
            .and_then(|v| v.to_str().ok())
            == Some("1");
    let sites = sites_manageable_by(&user).unwrap_or_default();
    let domain = if domain.trim().is_empty() {
        ""
    } else if sites
        .iter()
        .any(|s| s.domain.eq_ignore_ascii_case(domain.trim()))
    {
        domain.trim()
    } else {
        ""
    };
    let body = plugins_main(PluginsPageQuery {
        view,
        layout,
        q,
        category,
        status,
        domain,
        store_target,
        notice,
        error,
        refresh,
        mode,
        page,
        per_page,
        sites: &sites,
        username: &user,
    });
    if partial {
        return html_ok(body);
    }
    html_ok(authenticated_panel_shell(
        &http, &user, "plugins", "Plugins", &body,
    ))
}

#[derive(Debug, serde::Deserialize)]
pub struct PluginIdForm {
    #[serde(default)]
    id: String,
    #[serde(default)]
    domain: String,
    /// Must be `1` from the uninstall confirm dialog (ignored by other actions).
    #[serde(default)]
    confirm: String,
    /// When `installed`, prefer Installed hub after host uninstall.
    #[serde(default)]
    return_view: String,
    /// Mr Agent site publish: `folder` (default) or `vhost`.
    #[serde(default)]
    install_mode: String,
    /// Required when install_mode=vhost (must be yes/1/true).
    #[serde(default)]
    confirm_vhost: String,
}

fn plugins_redirect(domain: &str, view: &str, notice: Option<&str>, error: Option<&str>) -> String {
    let mut url = format!(
        "/plugins?view={}&domain={}",
        urlencoding_simple(view),
        urlencoding_simple(domain)
    );
    if let Some(notice) = notice {
        url.push_str(&format!("&notice={}", urlencoding_simple(notice)));
    }
    if let Some(error) = error {
        url.push_str(&format!("&error={}", urlencoding_simple(error)));
    }
    url
}

#[post("/plugins/install")]
pub async fn plugins_install(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    // Host-only: never full-copy under a site. Dual-scoped (Mr Agent) falls through to site install.
    if is_host_scoped_plugin(&form.id) && !is_site_installable_plugin(&form.id) {
        if crate::plugin_activation::host_plugin_installed(&form.id) {
            if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
                return HttpResponse::SeeOther()
                    .append_header((
                        "Location",
                        plugins_redirect(&form.domain, "store", None, Some(&error)),
                    ))
                    .finish();
            }
            return match activate_host_plugin_for_domain(&form.domain, &form.id) {
                Ok(manifest) => HttpResponse::SeeOther()
                    .append_header((
                        "Location",
                        plugins_redirect(
                            &form.domain,
                            "installed",
                            Some(&format!("Activated {}", manifest.name)),
                            None,
                        ),
                    ))
                    .finish(),
                Err(error) => HttpResponse::SeeOther()
                    .append_header((
                        "Location",
                        plugins_redirect(&form.domain, "store", None, Some(&error)),
                    ))
                    .finish(),
            };
        }
        if !is_panel_admin(&user) {
            return HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(
                        &form.domain,
                        "store",
                        None,
                        Some(
                            "This is a Host package. Ask the panel admin to Install on Host first.",
                        ),
                    ),
                ))
                .finish();
        }
        return match install_host_plugin(&form.id) {
            Ok(manifest) => {
                let notice = if form.domain.trim().is_empty() {
                    format!("Installed {} on Host", manifest.name)
                } else {
                    match activate_host_plugin_for_domain(&form.domain, &form.id) {
                        Ok(_) => format!(
                            "Installed {} on Host and activated for {}",
                            manifest.name,
                            form.domain.trim()
                        ),
                        Err(err) => format!(
                            "Installed {} on Host, but site activate failed: {}",
                            manifest.name, err
                        ),
                    }
                };
                HttpResponse::SeeOther()
                    .append_header((
                        "Location",
                        plugins_redirect(&form.domain, "store", Some(&notice), None),
                    ))
                    .finish()
            }
            Err(error) => HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "store", None, Some(&error)),
                ))
                .finish(),
        };
    }
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Install) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish();
    }
    if let Err(error) = crate::mr_agent_policy::refuse_site_install_if_disabled(&form.id) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish();
    }
    let mode = crate::mr_agent_install::normalize_install_mode(&form.install_mode);
    if crate::mr_agent_install::is_mr_agent(&form.id)
        && mode == "vhost"
        && !crate::mr_agent_install::vhost_confirm_accepted(&form.confirm_vhost)
    {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "store",
                    None,
                    Some(
                        "Mr Agent vhost mode cancelled: confirmation required. This takes over the site document root. Use folder mode (default), or tick Confirm vhost takeover.",
                    ),
                ),
            ))
            .finish();
    }
    match install_plugin(&form.domain, &form.id) {
        Ok(manifest) => {
            let mut notice = format!("Installed {}", manifest.name);
            if crate::mr_agent_install::is_mr_agent(&form.id) {
                match crate::mr_agent_install::run_setup(&form.domain, &mode, &form.confirm_vhost) {
                    Ok(pub_notice) => {
                        notice = format!("{notice}. {pub_notice}");
                    }
                    Err(err) => {
                        notice = format!(
                            "{notice}. Setup incomplete: {err}. Open Plugin settings and use Run setup.",
                        );
                    }
                }
            }
            HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "installed", Some(&notice), None),
                ))
                .finish()
        }
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/install-cpn")]
pub async fn plugins_install_cpn(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match install_cpn_plugin(&user, &form.id) {
        Ok(manifest) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    "",
                    "installed",
                    Some(&format!("Installed {} for User Panel", manifest.name)),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect("", "store", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/uninstall-cpn")]
pub async fn plugins_uninstall_cpn(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let view = if form.return_view.trim().eq_ignore_ascii_case("installed") {
        "installed"
    } else {
        "store"
    };
    match uninstall_cpn_plugin(&user, &form.id) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect("", view, Some("Uninstalled User Panel plugin"), None),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header(("Location", plugins_redirect("", view, None, Some(&error))))
            .finish(),
    }
}

#[post("/plugins/enable-cpn")]
pub async fn plugins_enable_cpn(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match set_cpn_plugin_enabled(&user, &form.id, true) {
        Ok(manifest) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    "",
                    "installed",
                    Some(&format!("Activated {}", manifest.name)),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect("", "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/disable-cpn")]
pub async fn plugins_disable_cpn(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match set_cpn_plugin_enabled(&user, &form.id, false) {
        Ok(manifest) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    "",
                    "installed",
                    Some(&format!("Deactivated {}", manifest.name)),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect("", "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/install-host")]
pub async fn plugins_install_host(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if !is_panel_admin(&user) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "store",
                    None,
                    Some("Only the panel admin can install Host plugins"),
                ),
            ))
            .finish();
    }
    match install_host_plugin(&form.id) {
        Ok(manifest) => {
            let notice = if form.domain.trim().is_empty() {
                format!("Installed {} on Host", manifest.name)
            } else if require_manage_site(&user, &form.domain, SitePerm::Enable).is_ok() {
                match activate_host_plugin_for_domain(&form.domain, &form.id) {
                    Ok(_) => format!(
                        "Installed {} on Host and activated for {}",
                        manifest.name,
                        form.domain.trim()
                    ),
                    Err(err) => format!(
                        "Installed {} on Host, but site activate failed: {}",
                        manifest.name, err
                    ),
                }
            } else {
                format!("Installed {} on Host", manifest.name)
            };
            HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "store", Some(&notice), None),
                ))
                .finish()
        }
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/activate-host")]
pub async fn plugins_activate_host(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish();
    }
    match activate_host_plugin_for_domain(&form.domain, &form.id) {
        Ok(manifest) => {
            let mut notice = format!("Activated {}", manifest.name);
            if crate::mr_agent_install::is_mr_agent(&form.id) {
                let mode = crate::mr_agent_install::normalize_install_mode(&form.install_mode);
                let mode = if mode.is_empty() || mode == "folder" {
                    crate::mr_agent_install::install_mode_from_settings(&form.domain)
                } else {
                    mode
                };
                match crate::mr_agent_install::run_setup(&form.domain, &mode, &form.confirm_vhost) {
                    Ok(msg) => notice = format!("{notice}. {msg}"),
                    Err(err) => {
                        notice = format!(
                            "{notice}. Setup incomplete: {err}. Open Plugin settings and use Run setup."
                        );
                    }
                }
            }
            HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "installed", Some(&notice), None),
                ))
                .finish()
        }
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "store", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/deactivate-host")]
pub async fn plugins_deactivate_host(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish();
    }
    match deactivate_host_plugin_for_domain(&form.domain, &form.id) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "installed",
                    Some(&format!("Deactivated {}", form.id.trim())),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/uninstall-host")]
pub async fn plugins_uninstall_host(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let view = if form.return_view.trim().eq_ignore_ascii_case("installed") {
        "installed"
    } else {
        "store"
    };
    if !is_panel_admin(&user) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    view,
                    None,
                    Some("Only the panel admin can uninstall Host plugins"),
                ),
            ))
            .finish();
    }
    if !crate::uninstall_confirm::confirm_accepted(&form.confirm) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    view,
                    None,
                    Some(crate::uninstall_confirm::CONFIRM_REQUIRED_MSG),
                ),
            ))
            .finish();
    }
    match uninstall_host_plugin(&form.id) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    view,
                    Some(&format!("Uninstalled host plugin {}", form.id.trim())),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, view, None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/uninstall")]
pub async fn plugins_uninstall(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if is_host_owned_install(&form.domain, &form.id) && !is_panel_admin(&user) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "installed",
                    None,
                    Some(
                        "This plugin is installed on the Host. Use Deactivate, or ask the admin to uninstall from Host.",
                    ),
                ),
            ))
            .finish();
    }
    if !crate::uninstall_confirm::confirm_accepted(&form.confirm) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "installed",
                    None,
                    Some(crate::uninstall_confirm::CONFIRM_REQUIRED_MSG),
                ),
            ))
            .finish();
    }
    if is_host_owned_install(&form.domain, &form.id) && is_panel_admin(&user) {
        return match uninstall_host_plugin(&form.id) {
            Ok(()) => HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(
                        &form.domain,
                        "store",
                        Some(&format!("Uninstalled host plugin {}", form.id.trim())),
                        None,
                    ),
                ))
                .finish(),
            Err(error) => HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "installed", None, Some(&error)),
                ))
                .finish(),
        };
    }
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Uninstall) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish();
    }
    match uninstall_plugin(&form.domain, &form.id) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "installed",
                    Some(&format!("Uninstalled {}", form.id.trim())),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/enable")]
pub async fn plugins_enable(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish();
    }
    match set_plugin_enabled(&form.domain, &form.id, true) {
        Ok(manifest) => {
            let mut notice = format!("Activated {}", manifest.name);
            if crate::mr_agent_install::is_mr_agent(&form.id) {
                let mode = crate::mr_agent_install::normalize_install_mode(&form.install_mode);
                let mode = if form.install_mode.trim().is_empty() {
                    crate::mr_agent_install::install_mode_from_settings(&form.domain)
                } else {
                    mode
                };
                match crate::mr_agent_install::run_setup(&form.domain, &mode, &form.confirm_vhost) {
                    Ok(msg) => notice = format!("{notice}. {msg}"),
                    Err(err) => {
                        notice = format!(
                            "{notice}. Setup incomplete: {err}. Open Plugin settings and use Run setup."
                        );
                    }
                }
            }
            HttpResponse::SeeOther()
                .append_header((
                    "Location",
                    plugins_redirect(&form.domain, "installed", Some(&notice), None),
                ))
                .finish()
        }
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

#[post("/plugins/disable")]
pub async fn plugins_disable(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PluginIdForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Err(error) = require_manage_site(&user, &form.domain, SitePerm::Enable) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish();
    }
    match set_plugin_enabled(&form.domain, &form.id, false) {
        Ok(manifest) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(
                    &form.domain,
                    "installed",
                    Some(&format!("Deactivated {}", manifest.name)),
                    None,
                ),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(&form.domain, "installed", None, Some(&error)),
            ))
            .finish(),
    }
}

fn plugins_settings_authz(user: &str, domain: &str) -> Result<(), String> {
    if crate::plugins_settings::is_host_settings_domain(domain) {
        if is_panel_admin(user) {
            return Ok(());
        }
        return Err("Only panel administrators can manage Host Mr Agent settings".into());
    }
    if is_cpn_domain(domain) {
        let owner = parse_cpn_owner(domain).unwrap_or_default();
        if is_panel_admin(user) || owner.eq_ignore_ascii_case(user) {
            return Ok(());
        }
        return Err("You can only manage your own User Panel plugins".into());
    }
    require_manage_site(user, domain, SitePerm::Enable).map(|_| ())
}

fn plugins_settings_redirect(
    domain: &str,
    id: &str,
    tab: &str,
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    let mut url = format!(
        "/plugins/settings?domain={}&id={}",
        urlencoding_simple(domain),
        urlencoding_simple(id)
    );
    if !tab.trim().is_empty() {
        url.push_str(&format!("&tab={}", urlencoding_simple(tab)));
    }
    if let Some(n) = notice.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&notice={}", urlencoding_simple(n)));
    }
    if let Some(e) = error.filter(|s| !s.is_empty()) {
        url.push_str(&format!("&error={}", urlencoding_simple(e)));
    }
    url
}

#[get("/plugins/settings")]
pub async fn plugins_settings_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = query.get("domain").map(String::as_str).unwrap_or("");
    let id = query.get("id").map(String::as_str).unwrap_or("");
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    let tab = query.get("tab").map(String::as_str);
    let sites = sites_manageable_by(&user).unwrap_or_default();
    if !domain.trim().is_empty()
        && let Err(err) = plugins_settings_authz(&user, domain)
    {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(domain, "installed", None, Some(&err)),
            ))
            .finish();
    }
    let title = if crate::mr_agent_install::is_mr_agent(id) {
        "Mr Agent settings"
    } else {
        "Plugin settings"
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "plugins",
        title,
        &plugin_settings_main_with_tab(
            &sites,
            domain,
            id,
            notice,
            error,
            tab,
            is_panel_admin(&user),
        ),
    ))
}

#[post("/plugins/settings")]
pub async fn plugins_settings_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = form.get("domain").map(String::as_str).unwrap_or("");
    let id = form.get("id").map(String::as_str).unwrap_or("");
    let tab = form.get("tab").map(String::as_str).unwrap_or("general");
    if let Err(error) = plugins_settings_authz(&user, domain) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_settings_redirect(domain, id, tab, None, Some(&error)),
            ))
            .finish();
    }
    if let Err(error) = crate::panel_mr_agent_settings::save_host_policy_from_form(
        domain,
        is_panel_admin(&user),
        &form,
    ) {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_settings_redirect(domain, id, tab, None, Some(&error)),
            ))
            .finish();
    }
    let previous = load_plugin_settings(domain, id).unwrap_or_default();
    let declared: Vec<String> = declared_settings_fields(domain, id)
        .into_iter()
        .map(|f| f.key)
        .collect();
    let mut settings = settings_from_form(&form, &previous, &declared);
    settings
        .fields
        .retain(|k, _| !crate::plugins_settings::is_hidden_settings_field(k));
    if crate::plugins_settings::is_webmail_plugin_id(id) {
        let mut cfg = crate::panel_webmail::load_webmail_config();
        if let Some(account) = settings.fields.get("auto_login_account") {
            cfg.auto_login_account = account.clone();
        }
        if let Some(path) = settings.fields.get("public_path")
            && !path.trim().is_empty()
        {
            cfg.public_path = path.clone();
        }
        let embed = settings
            .fields
            .get("internal_webmail")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v == "on")
            .unwrap_or(false);
        cfg.internal_embed = embed;
        let _ = crate::panel_webmail::save_webmail_config(&cfg);
    }
    match save_plugin_settings(domain, id, &settings) {
        Ok(()) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_settings_redirect(domain, id, tab, Some("Settings saved"), None),
            ))
            .finish(),
        Err(error) => HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_settings_redirect(domain, id, tab, None, Some(&error)),
            ))
            .finish(),
    }
}

#[get("/plugins/dashboard")]
pub async fn plugins_dashboard_page(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = query.get("domain").map(String::as_str).unwrap_or("");
    let id = query.get("id").map(String::as_str).unwrap_or("");
    let notice = query.get("notice").map(String::as_str);
    let error = query.get("error").map(String::as_str);
    if !domain.trim().is_empty()
        && let Err(err) = require_manage_site(&user, domain, SitePerm::Enable)
    {
        return HttpResponse::SeeOther()
            .append_header((
                "Location",
                plugins_redirect(domain, "installed", None, Some(&err)),
            ))
            .finish();
    }
    let active = if domain.is_empty() || id.is_empty() {
        "plugins".to_string()
    } else {
        format!("plugin-{domain}-{id}")
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        &active,
        "Plugin dashboard",
        &plugin_dashboard_main(domain, id, notice, error),
    ))
}

fn urlencoding_simple(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
