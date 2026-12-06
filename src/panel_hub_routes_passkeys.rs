//! Passkey (WebAuthn) HTTP routes: register, list/delete, and login ceremonies.

use crate::account_mgmt::find_account;
use crate::account_passkeys::{
    PasskeyAuthenticatorMeta, PasskeySummary, delete_passkey, list_passkey_summaries,
    rename_passkey,
};
use crate::auth_api::panel_user_from_request;
use crate::installer::AppState;
use crate::login_service_gate::{
    evaluate_login_services, fail_closed_or_stale, login_services_ready,
};
use crate::panel_hub_http::{login_redirect, redirect_notice, require_panel_user};
use crate::panel_session::{
    create_session_token, read_mfa_pending_cookie, request_auth_cookie_port,
    request_https_from_headers, session_secret, verify_mfa_pending_token,
};
use crate::panel_webauthn::{
    RegisterAuthenticatorKind, enrich_assertion_challenge, finish_authentication,
    finish_registration, start_authentication, start_authentication_for_user, start_registration,
    webauthn_for_request_origin,
};
use actix_web::{HttpRequest, HttpResponse, get, post, web};
use serde::Deserialize;
use std::sync::Arc;
use webauthn_rs::prelude::{PublicKeyCredential, RegisterPublicKeyCredential};

fn host_header(http: &HttpRequest) -> Option<&str> {
    http.headers()
        .get(actix_web::http::header::HOST)
        .and_then(|v| v.to_str().ok())
}

fn origin_header(http: &HttpRequest) -> Option<&str> {
    http.headers()
        .get(actix_web::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok())
}

fn webauthn_from_http(http: &HttpRequest) -> Result<webauthn_rs::prelude::Webauthn, String> {
    let https = request_https_from_headers(http);
    webauthn_for_request_origin(host_header(http), https, origin_header(http)).map(|(w, _)| w)
}

fn log_webauthn_failure(op: &str, error: &str) {
    let safe = strip_urls(error);
    crate::upgrade_tip_log::log_tagged("webauthn", "error", &format!("{op} failed: {safe}"));
}

fn strip_urls(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(idx) = rest.find("http://").or_else(|| rest.find("https://")) {
        out.push_str(&rest[..idx]);
        let after = &rest[idx..];
        let end = after
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | ',' | ';' | '"' | '\''))
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn json_err(status: actix_web::http::StatusCode, message: &str) -> HttpResponse {
    let safe = strip_urls(message);
    HttpResponse::build(status).json(serde_json::json!({ "error": safe }))
}

fn json_webauthn_err(op: &str, status: actix_web::http::StatusCode, error: &str) -> HttpResponse {
    log_webauthn_failure(op, error);
    json_err(status, error)
}

/// The MFA pending cookie is missing, expired, or invalid: tell the page to go back
/// to /login (client redirects after a short notice) instead of trapping on passkey.
fn mfa_session_expired_json() -> HttpResponse {
    HttpResponse::Unauthorized().json(serde_json::json!({
        "error": "Your sign-in session expired. Returning to sign in...",
        "code": "mfa_session_expired",
        "redirect": "/login",
    }))
}

fn json_ok(value: serde_json::Value) -> HttpResponse {
    HttpResponse::Ok().json(value)
}

#[derive(Debug, Deserialize)]
pub struct PasskeyRegisterStartBody {
    #[serde(default)]
    kind: String,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyRegisterFinishBody {
    #[serde(default)]
    ceremony_id: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    next: Option<String>,
    /// Optional browser hints (attachment, transports, registration path).
    #[serde(default)]
    authenticator: Option<PasskeyAuthenticatorMeta>,
    credential: RegisterPublicKeyCredential,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyDeleteForm {
    #[serde(default)]
    id: String,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyRenameForm {
    #[serde(default)]
    id: String,
    #[serde(default)]
    label: String,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyLoginStartBody {
    #[serde(default)]
    username: String,
}

#[derive(Debug, Deserialize)]
pub struct PasskeyLoginFinishBody {
    #[serde(default)]
    ceremony_id: String,
    credential: PublicKeyCredential,
    #[serde(default)]
    next: Option<String>,
}

#[post("/account/users/profile/passkey/register/start")]
pub async fn passkey_register_start(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    body: web::Json<PasskeyRegisterStartBody>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return HttpResponse::Unauthorized().json(serde_json::json!({"error": "Sign in required"}));
    };
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    let kind = RegisterAuthenticatorKind::parse(&body.kind);
    match start_registration(&webauthn, &user, kind) {
        Ok((ceremony_id, ccr)) => {
            let mut value = match serde_json::to_value(&ccr) {
                Ok(v) => v,
                Err(err) => {
                    return json_err(
                        actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("Could not encode challenge: {err}"),
                    );
                }
            };
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ceremony_id".into(), serde_json::Value::String(ceremony_id));
                obj.insert(
                    "kind".into(),
                    serde_json::Value::String(kind.as_str().to_string()),
                );
            }
            json_ok(value)
        }
        Err(error) => json_webauthn_err(
            "register/start",
            actix_web::http::StatusCode::BAD_REQUEST,
            &error,
        ),
    }
}

#[post("/account/users/profile/passkey/register/finish")]
pub async fn passkey_register_finish(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    body: web::Json<PasskeyRegisterFinishBody>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return HttpResponse::Unauthorized().json(serde_json::json!({"error": "Sign in required"}));
    };
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    let client_meta = body.authenticator.clone().unwrap_or_default();
    match finish_registration(
        &webauthn,
        &user,
        body.ceremony_id.trim(),
        body.label.trim(),
        &body.credential,
        client_meta,
    ) {
        Ok(()) => {
            let redirect = crate::login_next::passkey_register_location(body.next.as_deref());
            json_ok(serde_json::json!({ "ok": true, "redirect": redirect }))
        }
        Err(error) => json_webauthn_err(
            "register/finish",
            actix_web::http::StatusCode::BAD_REQUEST,
            &error,
        ),
    }
}

#[post("/account/users/profile/passkey/delete")]
pub async fn passkey_delete_post(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PasskeyDeleteForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match delete_passkey(&user, form.id.trim()) {
        Ok(()) => redirect_notice(
            "/account/users/modify?tab=security",
            Some("Passkey removed"),
            None,
        ),
        Err(error) => redirect_notice("/account/users/modify?tab=security", None, Some(&error)),
    }
}

#[post("/account/users/profile/passkey/rename")]
pub async fn passkey_rename_post(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    form: web::Form<PasskeyRenameForm>,
) -> HttpResponse {
    let Some(user) = require_panel_user(&state, &http) else {
        return login_redirect(&http);
    };
    match rename_passkey(&user, form.id.trim(), form.label.trim()) {
        Ok(()) => redirect_notice(
            "/account/users/modify?tab=security",
            Some("Passkey renamed"),
            None,
        ),
        Err(error) => redirect_notice("/account/users/modify?tab=security", None, Some(&error)),
    }
}

fn services_unavailable_json() -> HttpResponse {
    let gate = evaluate_login_services();
    let message = if gate.message.is_empty() {
        "Panel services are still starting. Sign-in is temporarily disabled.".to_string()
    } else {
        gate.message
    };
    json_err(actix_web::http::StatusCode::SERVICE_UNAVAILABLE, &message)
}

fn json_session_ok(
    http: &HttpRequest,
    state: &AppState,
    session_user: &str,
    next: Option<&str>,
) -> HttpResponse {
    let secret = session_secret(Some(&state.token));
    let token = create_session_token(session_user, &secret);
    let response = crate::auth_api::login_success_response(http, &token, session_user, next);
    let location = response
        .headers()
        .get(actix_web::http::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("/dashboard")
        .to_string();
    let mut builder = HttpResponse::Ok();
    for cookie_hdr in response
        .headers()
        .get_all(actix_web::http::header::SET_COOKIE)
    {
        builder.append_header((actix_web::http::header::SET_COOKIE, cookie_hdr.clone()));
    }
    builder.json(serde_json::json!({
        "ok": true,
        "redirect": location,
        "username": session_user,
    }))
}

#[post("/login/passkey/start")]
pub async fn passkey_login_start(
    http: HttpRequest,
    body: web::Json<PasskeyLoginStartBody>,
) -> HttpResponse {
    let _ = &body.username; // Accepted for backward compatibility; login is RP-wide.
    let gate_ready = match tokio::time::timeout(
        std::time::Duration::from_millis(5000),
        tokio::task::spawn_blocking(login_services_ready),
    )
    .await
    {
        Ok(Ok(ready)) => ready,
        Ok(Err(_)) | Err(_) => {
            crate::upgrade_tip_log::log_failure(
                "login_service_gate: passkey start gate timed out; sign-in blocked until health is confirmed",
                None,
            );
            fail_closed_or_stale().ready
        }
    };
    if !gate_ready {
        return services_unavailable_json();
    }
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    match start_authentication(&webauthn) {
        Ok((ceremony_id, rcr)) => {
            let mut value = match serde_json::to_value(&rcr) {
                Ok(v) => v,
                Err(err) => {
                    return json_err(
                        actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("Could not encode challenge: {err}"),
                    );
                }
            };
            enrich_assertion_challenge(&mut value, None);
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ceremony_id".into(), serde_json::Value::String(ceremony_id));
            }
            json_ok(value)
        }
        Err(error) => json_webauthn_err(
            "login/start",
            actix_web::http::StatusCode::BAD_REQUEST,
            &error,
        ),
    }
}

#[post("/login/passkey/finish")]
pub async fn passkey_login_finish(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    body: web::Json<PasskeyLoginFinishBody>,
) -> HttpResponse {
    let gate_ready = match tokio::time::timeout(
        std::time::Duration::from_millis(5000),
        tokio::task::spawn_blocking(login_services_ready),
    )
    .await
    {
        Ok(Ok(ready)) => ready,
        Ok(Err(_)) | Err(_) => {
            crate::upgrade_tip_log::log_failure(
                "login_service_gate: passkey finish gate timed out; sign-in blocked until health is confirmed",
                None,
            );
            fail_closed_or_stale().ready
        }
    };
    if !gate_ready {
        return services_unavailable_json();
    }
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    match finish_authentication(&webauthn, body.ceremony_id.trim(), &body.credential) {
        Ok(username) => {
            let session_user = find_account(&username)
                .map(|(boot, _)| boot.username)
                .unwrap_or(username);
            let cookie = http
                .headers()
                .get(actix_web::http::header::COOKIE)
                .and_then(|value| value.to_str().ok());
            let port = request_auth_cookie_port(&http);
            let next = crate::login_next::first_safe_next(&[
                body.next.as_deref(),
                crate::login_next::read_login_return_cookie(cookie, port).as_deref(),
            ]);
            json_session_ok(&http, &state, &session_user, next.as_deref())
        }
        Err(error) => json_webauthn_err(
            "login/finish",
            actix_web::http::StatusCode::UNAUTHORIZED,
            &error,
        ),
    }
}

fn mfa_pending_username(http: &HttpRequest, state: &AppState) -> Option<String> {
    let cookie = http
        .headers()
        .get(actix_web::http::header::COOKIE)
        .and_then(|value| value.to_str().ok());
    let port = request_auth_cookie_port(http);
    let secret = session_secret(Some(&state.token));
    read_mfa_pending_cookie(cookie, port)
        .and_then(|token| verify_mfa_pending_token(&token, &secret))
}

/// Lightweight probe so an open /login/2fa page can leave once its session is gone.
#[get("/login/2fa/session")]
pub async fn login_mfa_session(http: HttpRequest, state: web::Data<Arc<AppState>>) -> HttpResponse {
    let pending = mfa_pending_username(&http, &state).is_some();
    let signed_in = panel_user_from_request(&state, &http).is_some();
    HttpResponse::Ok()
        .insert_header(("Cache-Control", "no-store"))
        .json(mfa_session_probe_json(pending, signed_in))
}

/// JSON for `/login/2fa/session`. A full panel session means the sign-in already
/// succeeded (the pending cookie is cleared on success), so the page must go to the
/// dashboard and never show the expired-session error.
pub(crate) fn mfa_session_probe_json(pending: bool, signed_in: bool) -> serde_json::Value {
    if signed_in {
        serde_json::json!({
            "valid": true,
            "signed_in": true,
            "redirect": "/dashboard",
        })
    } else {
        serde_json::json!({
            "valid": pending,
            "signed_in": false,
            "redirect": "/login",
        })
    }
}

#[post("/login/2fa/passkey/start")]
pub async fn passkey_mfa_start(http: HttpRequest, state: web::Data<Arc<AppState>>) -> HttpResponse {
    let Some(username) = mfa_pending_username(&http, &state) else {
        return mfa_session_expired_json();
    };
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    match start_authentication_for_user(&webauthn, &username) {
        Ok((ceremony_id, rcr)) => {
            let mut value = match serde_json::to_value(&rcr) {
                Ok(v) => v,
                Err(err) => {
                    return json_err(
                        actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
                        &format!("Could not encode challenge: {err}"),
                    );
                }
            };
            enrich_assertion_challenge(&mut value, Some(&username));
            if let Some(obj) = value.as_object_mut() {
                obj.insert("ceremony_id".into(), serde_json::Value::String(ceremony_id));
            }
            json_ok(value)
        }
        Err(error) => json_webauthn_err(
            "mfa/start",
            actix_web::http::StatusCode::BAD_REQUEST,
            &error,
        ),
    }
}

#[post("/login/2fa/passkey/finish")]
pub async fn passkey_mfa_finish(
    http: HttpRequest,
    state: web::Data<Arc<AppState>>,
    body: web::Json<PasskeyLoginFinishBody>,
) -> HttpResponse {
    let Some(pending_user) = mfa_pending_username(&http, &state) else {
        // A duplicate finish (auto-start plus click, or a retry) can arrive after the
        // first one already created the session and cleared the pending cookie. That is
        // a success, not an expired sign-in.
        if let Some(session_user) = panel_user_from_request(&state, &http) {
            let cookie = http
                .headers()
                .get(actix_web::http::header::COOKIE)
                .and_then(|value| value.to_str().ok());
            let port = request_auth_cookie_port(&http);
            let next = crate::login_next::first_safe_next(&[
                body.next.as_deref(),
                crate::login_next::read_login_return_cookie(cookie, port).as_deref(),
            ]);
            return json_ok(serde_json::json!({
                "ok": true,
                "redirect": next.unwrap_or_else(|| "/dashboard".to_string()),
                "username": session_user,
            }));
        }
        return mfa_session_expired_json();
    };
    let webauthn = match webauthn_from_http(&http) {
        Ok(w) => w,
        Err(error) => {
            log_webauthn_failure("builder", &error);
            return json_err(actix_web::http::StatusCode::BAD_REQUEST, &error);
        }
    };
    match finish_authentication(&webauthn, body.ceremony_id.trim(), &body.credential) {
        Ok(username) => {
            if !username.eq_ignore_ascii_case(&pending_user) {
                return json_err(
                    actix_web::http::StatusCode::UNAUTHORIZED,
                    "That passkey belongs to a different account.",
                );
            }
            let session_user = find_account(&username)
                .map(|(boot, _)| boot.username)
                .unwrap_or(username);
            let cookie = http
                .headers()
                .get(actix_web::http::header::COOKIE)
                .and_then(|value| value.to_str().ok());
            let port = request_auth_cookie_port(&http);
            let next = crate::login_next::first_safe_next(&[
                body.next.as_deref(),
                crate::login_next::read_login_return_cookie(cookie, port).as_deref(),
            ]);
            // login_success_response (via json_session_ok) already clears the MFA pending cookie.
            json_session_ok(&http, &state, &session_user, next.as_deref())
        }
        Err(error) => json_webauthn_err(
            "mfa/finish",
            actix_web::http::StatusCode::UNAUTHORIZED,
            &error,
        ),
    }
}

pub fn passkey_list_for_profile(username: &str) -> Vec<PasskeySummary> {
    list_passkey_summaries(username)
}

#[cfg(test)]
mod mfa_session_probe_tests {
    use super::mfa_session_probe_json;

    #[test]
    fn signed_in_probe_is_success_not_expired() {
        let v = mfa_session_probe_json(false, true);
        assert_eq!(v["valid"], true);
        assert_eq!(v["signed_in"], true);
        assert_eq!(v["redirect"], "/dashboard");
    }

    #[test]
    fn pending_only_probe_is_valid_and_stays_on_2fa() {
        let v = mfa_session_probe_json(true, false);
        assert_eq!(v["valid"], true);
        assert_eq!(v["signed_in"], false);
    }

    #[test]
    fn no_pending_and_no_session_is_expired() {
        let v = mfa_session_probe_json(false, false);
        assert_eq!(v["valid"], false);
        assert_eq!(v["signed_in"], false);
        assert_eq!(v["redirect"], "/login");
    }
}
