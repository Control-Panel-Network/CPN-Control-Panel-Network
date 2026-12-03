//! Cloudflare DNS API Settings tab (OAuth + optional manual token fallback).

use crate::panel_ops_cloudflare::{cloudflare_public, format_verify_time};
use crate::panel_ops_cloudflare_oauth::{DEFAULT_SCOPES, oauth_public};

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Normalizes `api_sub` query values for API Settings sub-tabs.
pub fn normalize_api_sub(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "token" | "api_token" | "manual" => "token",
        "sync" | "advanced" => "sync",
        _ => "connect",
    }
}

pub fn api_settings_url(api_sub: &str) -> String {
    format!(
        "/dns/cloudflare?tab=api&api_sub={}",
        normalize_api_sub(api_sub)
    )
}

/// Redirect target after API Settings form saves (token, sync, or OAuth-adjacent posts).
pub fn api_settings_back_after_save(save_mode: &str, api_sub: &str) -> String {
    let sub = if api_sub.trim().is_empty() {
        if save_mode.trim() == "sync" {
            "sync"
        } else if save_mode.trim() == "token" {
            "token"
        } else {
            "connect"
        }
    } else {
        api_sub
    };
    api_settings_url(sub)
}

fn api_sub_bar(active: &str) -> String {
    let connect = if active == "connect" { " active" } else { "" };
    let token = if active == "token" { " active" } else { "" };
    let sync = if active == "sync" { " active" } else { "" };
    format!(
        r#"<div class="cf-api-subtabs" role="tablist">
  <a class="cf-api-subtab{connect}" href="/dns/cloudflare?tab=api&amp;api_sub=connect" role="tab">Connect (OAuth)</a>
  <a class="cf-api-subtab{token}" href="/dns/cloudflare?tab=api&amp;api_sub=token" role="tab">API token</a>
  <a class="cf-api-subtab{sync}" href="/dns/cloudflare?tab=api&amp;api_sub=sync" role="tab">Sync &amp; advanced</a>
</div>"#
    )
}

const API_SETTINGS_STYLE: &str = r#"<style>
.cf-api-subtabs { display:flex; flex-wrap:wrap; gap:6px; margin:0 0 16px; }
.cf-api-subtab { padding:8px 12px; text-decoration:none; color:inherit; opacity:0.75; border-radius:8px; border:1px solid var(--border,#333); font-size:13px; }
.cf-api-subtab.active { opacity:1; font-weight:600; border-color:var(--accent,#3b82f6); background:rgba(59,130,246,.12); }
.cf-api-test-sticky { position:sticky; top:8px; z-index:2; padding:14px 16px; margin-bottom:16px; border-radius:10px; border:1px solid var(--border,#333); background:var(--canvas,#fff); box-shadow:0 2px 8px rgba(0,0,0,.08); max-width:640px; }
[data-color-mode="dark"] .cf-api-test-sticky { background:#12151c; box-shadow:0 2px 12px rgba(0,0,0,.35); }
.cf-wizard ol { margin:8px 0 0 18px; padding:0; }
.cf-wizard li { margin-bottom:6px; }
.cf-field-hint { font-size:12px; margin:4px 0 10px; }
</style>
<script>
(function () {
  var btn = document.getElementById("cf-copy-redirect-uri");
  if (!btn) return;
  var target = document.getElementById("cf-redirect-uri-value");
  btn.addEventListener("click", function () {
    var text = target ? (target.getAttribute("data-uri") || target.textContent || "") : "";
  text = text.trim();
    function ok() {
      btn.textContent = "Copied";
      setTimeout(function () { btn.textContent = "Copy redirect URI"; }, 2000);
    }
    function legacy() {
      var ta = document.createElement("textarea");
      ta.value = text;
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand("copy"); ok(); } catch (e) { alert("Copy failed"); }
      document.body.removeChild(ta);
    }
    if (navigator.clipboard && navigator.clipboard.writeText && window.isSecureContext) {
      navigator.clipboard.writeText(text).then(ok).catch(legacy);
    } else { legacy(); }
  });
})();
</script>"#;

/// API Settings body. `tabs` is the shared Manage/API tab bar HTML from the parent page.
pub fn api_settings_body(listen_port: u16, tabs: &str, api_sub: &str) -> String {
    let api_sub = normalize_api_sub(api_sub);
    let pubv = cloudflare_public();
    let oauth = oauth_public(listen_port);
    let sync_en = if pubv.sync_local { " selected" } else { "" };
    let sync_dis = if pubv.sync_local { "" } else { " selected" };
    let tok_sel = if pubv.auth_type == "global_key" {
        ""
    } else {
        " selected"
    };
    let key_sel = if pubv.auth_type == "global_key" {
        " selected"
    } else {
        ""
    };
    let can_test = pubv.configured || oauth.linked;
    let configured = if pubv.configured && !oauth.linked {
        format!(
            r#"<p class="muted">Token on disk: <code>{}</code> (masked). Leave the token field blank to keep the current secret.</p>"#,
            html_escape(&pubv.token_masked)
        )
    } else if oauth.linked {
        r#"<p class="muted">OAuth is the active DNS auth method. Manual token changes apply only after you disconnect OAuth on the Connect tab.</p>"#.into()
    } else {
        r#"<p class="muted">No Cloudflare API token stored yet. Create a token with Zone DNS Edit permissions, or use OAuth on the Connect tab.</p>"#.into()
    };
    let status_banner = match (
        can_test,
        pubv.last_verify_ok,
        pubv.last_verify_at_unix,
        pubv.last_verify_message.as_deref(),
        pubv.last_zone_count,
    ) {
        (false, _, _, _, _) => {
            r#"<p class="panel-notice" role="status">Not linked yet. Complete Connect (OAuth) or add a manual token, then use <strong>Test connection</strong>.</p>"#.to_string()
        }
        (true, Some(true), Some(ts), msg, zones) => {
            let when = format_verify_time(ts);
            let zones_txt = zones
                .map(|n| format!("{n} zone(s)"))
                .unwrap_or_else(|| "zones checked".into());
            let detail = msg.unwrap_or("Connection valid");
            format!(
                r#"<p class="panel-notice success" role="status"><strong>Connection valid</strong> · {zones} · last verified {when}<br><span class="muted">{detail}</span></p>"#,
                zones = html_escape(&zones_txt),
                when = html_escape(&when),
                detail = html_escape(detail),
            )
        }
        (true, Some(false), Some(ts), msg, _) => {
            let when = format_verify_time(ts);
            let detail = msg.unwrap_or("Connection check failed");
            format!(
                r#"<p class="panel-notice error" role="status"><strong>Connection invalid</strong> · last checked {when}<br><span class="muted">{detail}</span></p>"#,
                when = html_escape(&when),
                detail = html_escape(detail),
            )
        }
        (true, _, _, _, _) => {
            if oauth.linked {
                r#"<p class="panel-notice" role="status">OAuth is linked. Click <strong>Test connection</strong> to verify access and list zones.</p>"#.to_string()
            } else {
                r#"<p class="panel-notice" role="status">Credentials are saved. Click <strong>Test connection</strong> to verify access and list zones.</p>"#.to_string()
            }
        }
    };
    let test_disabled = if can_test { "" } else { " disabled" };
    let connected_when = oauth
        .connected_at_unix
        .map(format_verify_time)
        .unwrap_or_default();
    let oauth_status = if oauth.linked {
        let linked_when = if connected_when.is_empty() {
            String::new()
        } else {
            format!(" · linked {connected_when}")
        };
        format!(
            r#"<p class="panel-notice success" role="status"><span class="plugin-badge installed" style="margin-right:8px;">Connected</span><strong>OAuth linked</strong>{linked_when} · scopes: <code>{scopes}</code></p>"#,
            linked_when = linked_when,
            scopes = html_escape(&oauth.scopes),
        )
    } else if oauth.client_configured {
        r#"<p class="panel-notice" role="status">OAuth client saved. Click <strong>Connect with Cloudflare</strong> to authorize DNS access (step 4).</p>"#.into()
    } else {
        r#"<p class="panel-notice" role="status">Start with step 1 below: register your own OAuth client in Cloudflare (one-time per panel hostname).</p>"#.into()
    };
    let oauth_secret_field = if oauth.client_configured {
        format!(
            r#"<p class="cf-field-hint muted">Client secret on disk: <code>{}</code> (masked). Leave blank to keep the current secret.</p>"#,
            html_escape(&oauth.client_secret_masked)
        )
    } else {
        String::new()
    };
    let oauth_actions = if oauth.linked {
        r#"<div class="cf-actions" style="margin-top:12px;">
<form method="post" action="/dns/cloudflare/oauth/disconnect" style="display:inline;" onsubmit="return confirm('Disconnect Cloudflare OAuth?');">
  <input type="hidden" name="api_sub" value="connect">
  <button type="submit" class="btn-primary">Disconnect OAuth</button>
</form>
<form method="post" action="/dns/cloudflare/oauth/connect" style="display:inline;">
  <input type="hidden" name="api_sub" value="connect">
  <button type="submit" class="btn-secondary">Re-authorize</button>
</form>
</div>"#
            .to_string()
    } else if oauth.client_configured {
        r#"<div class="cf-actions" style="margin-top:12px;">
<form method="post" action="/dns/cloudflare/oauth/connect" style="display:inline;">
  <input type="hidden" name="api_sub" value="connect">
  <button type="submit" class="btn-primary">Connect with Cloudflare</button>
</form>
</div>"#
            .to_string()
    } else {
        r#"<div class="cf-actions" style="margin-top:12px;">
<form method="post" action="/dns/cloudflare/oauth/connect" style="display:inline;">
  <input type="hidden" name="api_sub" value="connect">
  <button type="submit" class="btn-primary" disabled title="Save OAuth client id and secret first">Connect with Cloudflare</button>
</form>
</div>"#
            .to_string()
    };
    let scopes_list = html_escape(DEFAULT_SCOPES);
    let redirect_raw = oauth.redirect_uri.clone();
    let connect_panel = format!(
        r#"<div class="cf-api-panel" style="max-width:640px;">
<p class="muted">Link DNS like Discord OAuth: one click after you register a Cloudflare OAuth client for <em>this</em> panel hostname. CPN cannot ship a shared OAuth client (the client secret would be public in the installer). Each host needs its own client.</p>
<p class="muted"><strong>Verification status Failed (Private)?</strong> That is <em>Client URL</em> domain ownership (TXT record) for making the app <strong>Public</strong> in Cloudflare. It does <strong>not</strong> block Connect with Cloudflare while the client stays <strong>Private</strong>. Only members of your Cloudflare account can approve a private client anyway. You can ignore Failed unless you plan to publish the client to all Cloudflare users.</p>
<div class="cf-wizard" style="margin:16px 0;">
  <h4 style="margin:0 0 8px;">Setup wizard</h4>
  <ol class="muted">
    <li>Open <a href="https://dash.cloudflare.com/?to=/:account/oauth-clients" target="_blank" rel="noopener noreferrer">Cloudflare → Manage Account → OAuth clients</a> (Super Administrator, Administrator, or OAuth Client Write role).</li>
    <li>Click <strong>Create client</strong>. Set <strong>Response type</strong> to <strong>Code</strong>, <strong>Grant types</strong> to <strong>Authorization Code</strong> and <strong>Refresh Token</strong>, and token auth to <strong>client_secret_post</strong> or <strong>client_secret_basic</strong> (CPN sends your client secret at the token step).</li>
    <li>Add this exact <strong>Redirect URL</strong>: <code id="cf-redirect-uri-value" data-uri="{redirect_attr}">{redirect}</code> <button type="button" class="btn-secondary" id="cf-copy-redirect-uri" style="margin-left:6px;">Copy redirect URI</button></li>
    <li>On the scopes step, require at least <code>{scopes}</code> (Zone Read + DNS Write + offline refresh).</li>
    <li>Click <strong>Create client</strong>, copy the Client ID and Client Secret (secret shown once), paste below, and <strong>Save OAuth client</strong>.</li>
    <li>Click <strong>Connect with Cloudflare</strong>, sign in, and approve access.</li>
  </ol>
  <p class="muted" style="margin-top:10px;">Docs: <a href="https://developers.cloudflare.com/fundamentals/oauth/create-an-oauth-client/" target="_blank" rel="noopener noreferrer">Create your OAuth client</a> · <a href="https://developers.cloudflare.com/fundamentals/oauth/integrate-with-cloudflare/" target="_blank" rel="noopener noreferrer">OAuth endpoints</a></p>
</div>
{oauth_status}
<form method="post" action="/dns/cloudflare/oauth/client" class="stack-form" style="margin-top:12px;">
  <input type="hidden" name="api_sub" value="connect">
  <label for="oauth_client_id">OAuth Client ID</label>
  <p class="cf-field-hint muted">From your Cloudflare OAuth client. Public identifier, safe to store on the panel.</p>
  <input id="oauth_client_id" name="client_id" type="text" value="{oauth_client_id}" autocomplete="off">
  <label for="oauth_client_secret">OAuth Client Secret</label>
  <p class="cf-field-hint muted">Shown once when you create the client in Cloudflare. Stored mode 600 on the server only.</p>
  <input id="oauth_client_secret" name="client_secret" type="password" autocomplete="new-password" placeholder="Paste client secret">
  {oauth_secret_field}
  <button type="submit" class="btn-secondary">Save OAuth client</button>
</form>
{oauth_actions}
</div>"#,
        redirect_attr = html_escape(&redirect_raw),
        redirect = html_escape(&redirect_raw),
        scopes = scopes_list,
        oauth_status = oauth_status,
        oauth_client_id = html_escape(&oauth.client_id),
        oauth_secret_field = oauth_secret_field,
        oauth_actions = oauth_actions,
    );
    let token_disabled = if oauth.linked { " disabled" } else { "" };
    let token_panel = format!(
        r#"<div class="cf-api-panel" style="max-width:520px;">
<p class="muted">Fallback when you prefer API tokens or Global API Keys instead of OAuth. Permissions: Zone → DNS → Edit (or equivalent) for zones you manage here.</p>
<p class="muted">Create tokens in Cloudflare: <a href="https://dash.cloudflare.com/profile/api-tokens" target="_blank" rel="noopener noreferrer">My Profile → API Tokens</a>.</p>
{configured}
<form method="post" action="/dns/cloudflare/settings" class="stack-form">
  <input type="hidden" name="save_mode" value="token">
  <input type="hidden" name="api_sub" value="token">
  <label for="auth_type">Authentication type</label>
  <p class="cf-field-hint muted">API Token is recommended. Global API Key needs your account email.</p>
  <select id="auth_type" name="auth_type"{token_disabled}>
    <option value="api_token"{tok_sel}>API Token (recommended)</option>
    <option value="global_key"{key_sel}>Global API Key (email + key)</option>
  </select>
  <label for="email">Cloudflare account email</label>
  <p class="cf-field-hint muted">Required only for Global API Key auth.</p>
  <input id="email" name="email" type="email" placeholder="your@email.com" value="{email}"{token_disabled}>
  <label for="api_token">API Token or Global Key</label>
  <p class="cf-field-hint muted">Never share this value. Leave blank to keep the stored secret when OAuth is not active.</p>
  <input id="api_token" name="api_token" type="password" autocomplete="new-password" placeholder="Paste token or global key"{token_disabled}>
  <button type="submit" class="btn-primary"{token_disabled}>Save token configuration</button>
</form>
</div>"#,
        configured = configured,
        email = html_escape(&pubv.email),
        tok_sel = tok_sel,
        key_sel = key_sel,
        token_disabled = token_disabled,
    );
    let sync_panel = format!(
        r#"<div class="cf-api-panel" style="max-width:520px;">
<p class="muted">When enabled, CPN can push local zone data under the panel DNS data directory to Cloudflare on demand (Manage DNS → Sync to Cloudflare). Disable if you only edit records in Cloudflare or want manual control.</p>
<form method="post" action="/dns/cloudflare/settings" class="stack-form">
  <input type="hidden" name="save_mode" value="sync">
  <input type="hidden" name="api_sub" value="sync">
  <label for="sync_local">Sync local records to Cloudflare</label>
  <p class="cf-field-hint muted">Does not replace OAuth or token auth; only controls the sync feature.</p>
  <select id="sync_local" name="sync_local">
    <option value="1"{sync_en}>Enable</option>
    <option value="0"{sync_dis}>Disable</option>
  </select>
  <button type="submit" class="btn-primary">Save sync preference</button>
</form>
<h4 style="margin-top:24px;">Panel public URL</h4>
<p class="muted">OAuth redirect URI uses Settings → General panel public URL when set. If it does not match the URL you use in the browser, OAuth will fail until the public URL and Cloudflare redirect URL match.</p>
<h4 style="margin-top:16px;">Auth priority</h4>
<p class="muted">OAuth (when linked) is used for API calls. Manual tokens apply after OAuth is disconnected. Test connection works with either method.</p>
</div>"#,
        sync_en = sync_en,
        sync_dis = sync_dis,
    );
    let sub_panel = match api_sub {
        "token" => token_panel,
        "sync" => sync_panel,
        _ => connect_panel,
    };
    format!(
        r#"{tabs}
{style}
{subtabs}
<div class="cf-api-test-sticky">
  <form method="post" action="/dns/cloudflare/test">
    <input type="hidden" name="api_sub" value="{api_sub}">
    <button type="submit" class="btn-secondary"{test_disabled}>Test connection</button>
  </form>
  <p class="muted" style="margin-top:8px;margin-bottom:0;">Checks your Cloudflare link and lists zones you can manage. Stays visible on every API Settings sub-tab. Secrets stay masked.</p>
  {status_banner}
</div>
{sub_panel}"#,
        tabs = tabs,
        style = API_SETTINGS_STYLE,
        subtabs = api_sub_bar(api_sub),
        api_sub = api_sub,
        test_disabled = test_disabled,
        status_banner = status_banner,
        sub_panel = sub_panel,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_api_sub_values() {
        assert_eq!(normalize_api_sub("connect"), "connect");
        assert_eq!(normalize_api_sub("TOKEN"), "token");
        assert_eq!(normalize_api_sub("advanced"), "sync");
        assert_eq!(normalize_api_sub("unknown"), "connect");
    }

    #[test]
    fn api_settings_url_includes_sub() {
        let url = api_settings_url("token");
        assert!(url.contains("tab=api"));
        assert!(url.contains("api_sub=token"));
    }

    #[test]
    fn api_settings_back_after_sync_save() {
        let url = api_settings_back_after_save("sync", "sync");
        assert_eq!(url, "/dns/cloudflare?tab=api&api_sub=sync");
    }

    #[test]
    fn api_settings_back_sync_mode_without_api_sub() {
        let url = api_settings_back_after_save("sync", "");
        assert_eq!(url, "/dns/cloudflare?tab=api&api_sub=sync");
    }

    #[test]
    fn body_includes_subtab_labels() {
        let html = api_settings_body(2087, "", "connect");
        assert!(html.contains("Connect (OAuth)"));
        assert!(html.contains("cf-api-test-sticky"));
        assert!(html.contains("Test connection"));
    }
}
