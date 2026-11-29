//! Email hub feature routes.

use crate::installer::AppState;
use crate::mail_postfix_maps::owner_for_mail_domain;
use crate::packages::{QuotaResource, require_quota};
use crate::panel_hub_http::{
    authenticated_panel_shell, captured_session_exp, flash_messages, html_blocking, html_ok,
    html_ok_pop_flash, login_redirect, panel_shell_blocking, redirect_flash, redirect_notice,
    require_panel_user,
};
use crate::panel_hub_pages_email_auth::{
    email_bimi_page, email_mta_sts_page, push_bimi_cloudflare, push_mta_sts_cloudflare,
    save_bimi_form, save_mta_sts_form,
};
use crate::panel_hub_pages_email_features::email_forwarding_page_v2;
use crate::panel_hub_pages_hosting::{
    add_catchall, email_accounts_page, email_catchall_page, email_create_page, email_delivery_page,
    email_dkim_page, ensure_dkim,
};
use crate::panel_hub_pages_webmail::{
    apply_regenerate_path, apply_webmail_settings_form, email_webmail_app_page, email_webmail_page,
};
use crate::panel_ops_email_acl::require_email_csrf;
use crate::panel_ops_mail_extra::{add_forward_for, apply_forward_maps, remove_forward};
use actix_web::{HttpRequest, HttpResponse, get, post, web};
use std::sync::Arc;

#[get("/email/accounts")]
pub async fn email_accounts_route(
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
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let session_exp = captured_session_exp(&http);
    let spa = crate::panel_spa_nav::request_wants_spa_fragment(&http);
    html_blocking(move || {
        let backend_ready =
            status.mail_backend_ready || crate::apps_email::mail_backend_ready_fast();
        let body = email_accounts_page(
            &user,
            status.selected_mail,
            status.mail_client_ready,
            backend_ready,
            notice.as_deref(),
            error.as_deref(),
        );
        crate::panel_spa_nav::with_spa_fragment(spa, || {
            panel_shell_blocking(&user, "email", "Email Accounts", &body, session_exp)
        })
    })
    .await
}

#[get("/email/create")]
pub async fn email_create_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "email",
        "Create Email",
        &email_create_page(
            &user,
            query.get("notice").map(String::as_str),
            query.get("error").map(String::as_str),
        ),
    ))
}

#[get("/email/forwarding")]
pub async fn email_forwarding_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "email",
        "Forwarding",
        &email_forwarding_page_v2(
            &user,
            query.get("notice").map(String::as_str),
            query.get("error").map(String::as_str),
        ),
    ))
}

#[post("/email/forwarding/save")]
pub async fn email_forwarding_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Some(resp) = require_email_csrf(&http, &user, &form, "/email/forwarding") {
        return resp;
    }
    let from = form.get("from").map(String::as_str).unwrap_or("");
    let to = form.get("to").map(String::as_str).unwrap_or("");
    let owner = from
        .rsplit_once('@')
        .and_then(|(_, d)| owner_for_mail_domain(d))
        .unwrap_or_else(|| user.clone());
    match require_quota(&owner, QuotaResource::Forwarders)
        .and_then(|_| add_forward_for(&user, from, to))
    {
        Ok(msg) => redirect_notice("/email/forwarding", Some(&msg), None),
        Err(err) => redirect_notice("/email/forwarding", None, Some(&err)),
    }
}

#[post("/email/forwarding/delete")]
pub async fn email_forwarding_delete(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Some(resp) = require_email_csrf(&http, &user, &form, "/email/forwarding") {
        return resp;
    }
    let from = form.get("from").map(String::as_str).unwrap_or("");
    match remove_forward(&user, from) {
        Ok(msg) => redirect_notice("/email/forwarding", Some(&msg), None),
        Err(err) => redirect_notice("/email/forwarding", None, Some(&err)),
    }
}

#[post("/email/forwarding/apply")]
pub async fn email_forwarding_apply(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if let Some(resp) = require_email_csrf(&http, &user, &form, "/email/forwarding") {
        return resp;
    }
    match apply_forward_maps() {
        Ok(msg) => redirect_notice("/email/forwarding", Some(&msg), None),
        Err(err) => redirect_notice("/email/forwarding", None, Some(&err)),
    }
}

#[get("/email/catchall")]
pub async fn email_catchall_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "email",
        "Catch-All",
        &email_catchall_page(
            query.get("notice").map(String::as_str),
            query.get("error").map(String::as_str),
        ),
    ))
}

#[derive(Debug, serde::Deserialize)]
pub struct CatchAllForm {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    target: String,
}

#[post("/email/catchall/save")]
pub async fn email_catchall_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<CatchAllForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match add_catchall(&form.domain, &form.target) {
        Ok(msg) => redirect_notice("/email/catchall", Some(&msg), None),
        Err(err) => redirect_notice("/email/catchall", None, Some(&err)),
    }
}

#[get("/email/dkim")]
pub async fn email_dkim_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let (notice, error) = flash_messages(
        &http,
        query.get("notice").map(String::as_str),
        query.get("error").map(String::as_str),
    );
    html_ok_pop_flash(
        &http,
        authenticated_panel_shell(
            &http,
            &user,
            "email",
            "DKIM Manager",
            &email_dkim_page(notice.as_deref(), error.as_deref()),
        ),
    )
}

#[post("/email/dkim/ensure")]
pub async fn email_dkim_ensure(http: HttpRequest, state: web::Data<Arc<AppState>>) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match ensure_dkim() {
        Ok(msg) => redirect_flash("/email/dkim", Some(&msg), None),
        Err(err) => redirect_flash("/email/dkim", None, Some(&err)),
    }
}

#[get("/email/webmail")]
pub async fn email_webmail_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let session_exp = captured_session_exp(&http);
    let spa = crate::panel_spa_nav::request_wants_spa_fragment(&http);
    html_blocking(move || {
        let body = email_webmail_page(notice.as_deref(), error.as_deref());
        crate::panel_spa_nav::with_spa_fragment(spa, || {
            panel_shell_blocking(&user, "email", "Webmail", &body, session_exp)
        })
    })
    .await
}

#[get("/email/webmail/app")]
pub async fn email_webmail_app_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let session_exp = captured_session_exp(&http);
    let spa = crate::panel_spa_nav::request_wants_spa_fragment(&http);
    html_blocking(move || {
        let body = email_webmail_app_page();
        crate::panel_spa_nav::with_spa_fragment(spa, || {
            panel_shell_blocking(&user, "email", "Internal Webmail", &body, session_exp)
        })
    })
    .await
}

#[derive(Debug, serde::Deserialize)]
pub struct WebmailSettingsForm {
    #[serde(default)]
    auto_login_account: String,
    #[serde(default)]
    public_path: String,
    #[serde(default)]
    internal_embed: Option<String>,
}

#[post("/email/webmail/settings")]
pub async fn email_webmail_settings_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<WebmailSettingsForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let embed = form.internal_embed.as_deref() == Some("1");
    match apply_webmail_settings_form(&form.auto_login_account, &form.public_path, embed) {
        Ok(msg) => redirect_notice("/email/webmail", Some(&msg), None),
        Err(err) => redirect_notice("/email/webmail", None, Some(&err)),
    }
}

#[post("/email/webmail/regenerate-path")]
pub async fn email_webmail_regenerate_path(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match apply_regenerate_path() {
        Ok(msg) => redirect_notice("/email/webmail", Some(&msg), None),
        Err(err) => redirect_notice("/email/webmail", None, Some(&err)),
    }
}

#[get("/email/delivery")]
pub async fn email_delivery_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    html_ok(authenticated_panel_shell(
        &http,
        &user,
        "email",
        "Email Delivery",
        &email_delivery_page(),
    ))
}

#[get("/email/mta-sts")]
pub async fn email_mta_sts_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    // Unlock checks and host probes must not pin an Actix worker (408 under load).
    let domain = query.get("domain").cloned().unwrap_or_default();
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let session_exp = captured_session_exp(&http);
    html_blocking(move || {
        if !crate::panel_feature_gate::mta_sts_unlocked() {
            return panel_shell_blocking(
                &user,
                "email",
                "MTA-STS",
                &crate::panel_feature_gate::email_auth_plugin_required_page("MTA-STS", "mtaSts"),
                session_exp,
            );
        }
        panel_shell_blocking(
            &user,
            "email",
            "MTA-STS",
            &email_mta_sts_page(&domain, notice.as_deref(), error.as_deref()),
            session_exp,
        )
    })
    .await
}

#[derive(Debug, serde::Deserialize)]
pub struct MtaStsForm {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    enabled: Option<String>,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    max_age: String,
    #[serde(default)]
    mx: String,
}

#[post("/email/mta-sts/save")]
pub async fn email_mta_sts_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<MtaStsForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if !crate::panel_feature_gate::mta_sts_unlocked() {
        return redirect_notice(
            "/email/mta-sts",
            None,
            Some("Install the free mtaSts plugin from the Plugin Store first."),
        );
    }
    let enabled = form.enabled.as_deref() == Some("1");
    match save_mta_sts_form(&form.domain, enabled, &form.mode, &form.max_age, &form.mx) {
        Ok(msg) => redirect_notice(
            &format!("/email/mta-sts?domain={}", urlencoding_simple(&form.domain)),
            Some(&msg),
            None,
        ),
        Err(err) => redirect_notice(
            &format!("/email/mta-sts?domain={}", urlencoding_simple(&form.domain)),
            None,
            Some(&err),
        ),
    }
}

#[post("/email/mta-sts/push-cloudflare")]
pub async fn email_mta_sts_push_cf(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if !crate::panel_feature_gate::mta_sts_unlocked() {
        return redirect_notice(
            "/email/mta-sts",
            None,
            Some("Install the free mtaSts plugin from the Plugin Store first."),
        );
    }
    let domain = form.get("domain").map(String::as_str).unwrap_or("");
    match push_mta_sts_cloudflare(domain) {
        Ok(msg) => redirect_notice(
            &format!("/email/mta-sts?domain={}", urlencoding_simple(domain)),
            Some(&msg),
            None,
        ),
        Err(err) => redirect_notice(
            &format!("/email/mta-sts?domain={}", urlencoding_simple(domain)),
            None,
            Some(&err),
        ),
    }
}

#[get("/email/bimi")]
pub async fn email_bimi_route(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    query: web::Query<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    let domain = query.get("domain").cloned().unwrap_or_default();
    let notice = query.get("notice").cloned();
    let error = query.get("error").cloned();
    let session_exp = captured_session_exp(&http);
    html_blocking(move || {
        if !crate::panel_feature_gate::bimi_unlocked() {
            return panel_shell_blocking(
                &user,
                "email",
                "BIMI",
                &crate::panel_feature_gate::email_auth_plugin_required_page("BIMI", "bimi"),
                session_exp,
            );
        }
        panel_shell_blocking(
            &user,
            "email",
            "BIMI",
            &email_bimi_page(&domain, notice.as_deref(), error.as_deref()),
            session_exp,
        )
    })
    .await
}

#[derive(Debug, serde::Deserialize)]
pub struct BimiForm {
    #[serde(default)]
    domain: String,
    #[serde(default)]
    enabled: Option<String>,
    #[serde(default)]
    logo_svg_url: String,
    #[serde(default)]
    authority_url: String,
}

#[post("/email/bimi/save")]
pub async fn email_bimi_save(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<BimiForm>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if !crate::panel_feature_gate::bimi_unlocked() {
        return redirect_notice(
            "/email/bimi",
            None,
            Some("Install the free bimi plugin from the Plugin Store first."),
        );
    }
    let enabled = form.enabled.as_deref() == Some("1");
    match save_bimi_form(
        &form.domain,
        enabled,
        &form.logo_svg_url,
        &form.authority_url,
    ) {
        Ok(msg) => redirect_notice(
            &format!("/email/bimi?domain={}", urlencoding_simple(&form.domain)),
            Some(&msg),
            None,
        ),
        Err(err) => redirect_notice(
            &format!("/email/bimi?domain={}", urlencoding_simple(&form.domain)),
            None,
            Some(&err),
        ),
    }
}

#[post("/email/bimi/push-cloudflare")]
pub async fn email_bimi_push_cf(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<std::collections::HashMap<String, String>>,
) -> HttpResponse {
    let Some(_user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    if !crate::panel_feature_gate::bimi_unlocked() {
        return redirect_notice(
            "/email/bimi",
            None,
            Some("Install the free bimi plugin from the Plugin Store first."),
        );
    }
    let domain = form.get("domain").map(String::as_str).unwrap_or("");
    match push_bimi_cloudflare(domain) {
        Ok(msg) => redirect_notice(
            &format!("/email/bimi?domain={}", urlencoding_simple(domain)),
            Some(&msg),
            None,
        ),
        Err(err) => redirect_notice(
            &format!("/email/bimi?domain={}", urlencoding_simple(domain)),
            None,
            Some(&err),
        ),
    }
}

fn urlencoding_simple(value: &str) -> String {
    crate::panel_hub_http::urlencoding_simple(value)
}
