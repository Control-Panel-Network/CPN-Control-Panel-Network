use crate::account::load_bootstrap;
use crate::auth_i18n::PANEL_I18N_SCRIPT;
use crate::model::InstallerStatus;
use crate::panel_brand::brand_favicon_links;

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn normalize_panel_locale(raw: &str) -> &'static str {
    let value = raw.trim().to_lowercase();
    if value.starts_with("es") {
        "es"
    } else if value.starts_with("nb") || value == "no" || value.starts_with("nn") {
        "nb"
    } else {
        "en"
    }
}

fn resolve_initial_locale(status: &InstallerStatus) -> &'static str {
    if let Some(boot) = load_bootstrap() {
        return normalize_panel_locale(&boot.language);
    }
    normalize_panel_locale(&status.language)
}

fn shared_auth_styles() -> String {
    format!(
        "{}{}",
        r#"
    body { margin:0; font-family:"Segoe UI",system-ui,sans-serif; background:#f5f5f7; color:#1d1d1f; transition:opacity .28s ease; }
    body.cpn-login-fade-out { opacity:0; pointer-events:none; }
    @media (prefers-reduced-motion: reduce) {
      body { transition:none; }
      body.cpn-login-fade-out { opacity:0; }
    }
    main { min-height:100vh; display:grid; place-items:center; padding:48px 20px; }
    .card { width:min(100%,420px); background:#fff; border:1px solid #e0e0e0; border-radius:22px; padding:32px; position:relative; box-shadow:0 18px 50px rgba(16,24,40,.08); }
    h1 { margin:0 0 8px; font-size:1.7rem; }
    p { color:#6e6e73; line-height:1.5; }
    label { display:block; margin:14px 0 6px; font-weight:600; font-size:.92rem; }
    input { width:100%; box-sizing:border-box; border:1px solid #d0d5dd; border-radius:10px; padding:11px 12px; font:inherit; }
    input:focus { outline:3px solid rgba(0,102,204,.16); border-color:#0066cc; }
    button { margin-top:18px; width:100%; border:0; border-radius:999px; padding:12px 16px; background:#0066cc; color:#fff; font-weight:700; cursor:pointer; }
    button:disabled { opacity:.55; cursor:not-allowed; }
    .btn-secondary { margin-top:8px; width:100%; border:1px solid #d0d5dd; border-radius:999px; padding:12px 16px; background:#fff; color:#1d1d1f; font-weight:700; cursor:pointer; }
    .btn-secondary:disabled { opacity:.55; cursor:not-allowed; }
    .row { display:flex; justify-content:space-between; align-items:center; gap:12px; }
    .remember { display:flex; align-items:center; gap:8px; margin:14px 0 0; font-weight:600; font-size:.92rem; }
    .remember input { width:auto; margin:0; padding:0; border-radius:5px; }
    a { color:#0066cc; text-decoration:none; font-size:.92rem; }
    .hint { margin-top:14px; font-size:.9rem; }
    .error {
      margin:0 0 14px; padding:12px 14px; border-radius:10px; background:#fef2f2;
      border:2px solid #b91c1c; color:#7f1d1d; font-size:.98rem; font-weight:750; line-height:1.45;
    }
    .notice {
      margin:0 0 14px; padding:12px 14px; border-radius:10px; background:#fffbeb;
      border:1px solid #fde68a; color:#92400e; font-size:.92rem; font-weight:600; line-height:1.45;
    }
    .notice[data-ready="1"] {
      background:#ecfdf5; border-color:#a7f3d0; color:#065f46;
    }
    .passkey-status { margin-top:10px; font-size:.9rem; color:#475467; min-height:1.2em; }
    .lang-host { position:absolute; top:20px; right:20px; }
    .lang { display:flex; align-items:center; gap:7px; margin:0; border:1px solid #d0d5dd; border-radius:999px; padding:7px 10px; background:#fff; color:#344054; font-weight:650; font-size:.8rem; }
    .lang select { min-width:84px; border:0; padding:0; font:inherit; background:#fff; color:#1d1d1f; cursor:pointer; outline:0; }
    .lang-label { position:absolute; width:1px; height:1px; overflow:hidden; clip:rect(0 0 0 0); }
    .brand-logo { display:block; width:190px; height:72px; margin:-8px 0 10px; object-fit:contain; object-position:left center; }
    .password-wrap { position:relative; }
    .password-wrap input { padding-right:48px; }
    .password-toggle { position:absolute; top:50%; right:5px; width:38px; height:38px; margin:0; padding:0; border-radius:8px; background:transparent; color:#475467; transform:translateY(-50%); }
    .password-toggle:hover { background:#f2f4f7; }
    .command-box { margin:22px 0; border:1px solid #b8d8fa; border-radius:14px; padding:16px; background:#f4f9ff; }
    .command-box code { display:block; margin-top:8px; border-radius:9px; padding:12px; background:#101828; color:#f8fafc; font:600 .9rem ui-monospace,SFMono-Regular,Consolas,monospace; user-select:all; }
    @media (max-width:520px) { .card { padding:24px; } .lang-host { position:static; display:flex; justify-content:flex-end; margin-bottom:12px; } .brand-logo { width:160px; } }
"#,
        crate::panel_controls::control_styles(),
    )
}

pub fn panel_login_html(
    status: &InstallerStatus,
    error: Option<&str>,
    next: Option<&str>,
) -> String {
    let gate = crate::login_service_gate::evaluate_login_services();
    panel_login_html_with_gate(status, error, next, &gate)
}

pub fn panel_login_html_with_gate(
    status: &InstallerStatus,
    error: Option<&str>,
    next: Option<&str>,
    gate: &crate::login_service_gate::LoginServiceStatus,
) -> String {
    let initial_locale = resolve_initial_locale(status);
    let safe_next = next.and_then(crate::login_next::sanitize_login_next);
    let mut action_q = String::new();
    if let Some(token) = status
        .panel_login_url
        .as_ref()
        .and_then(|url| url.split("token=").nth(1))
    {
        action_q.push_str("?token=");
        action_q.push_str(&html_escape(token));
    }
    if let Some(ref n) = safe_next {
        action_q.push(if action_q.is_empty() { '?' } else { '&' });
        action_q.push_str("next=");
        action_q.push_str(&html_escape(n));
    }
    let next_hidden = match safe_next.as_deref() {
        Some(n) => format!(
            r#"<input type="hidden" name="next" value="{val}">"#,
            val = html_escape(n)
        ),
        None => String::new(),
    };
    let services_block = if !gate.ready {
        format!(
            r#"<p class="notice" id="cpn-login-services" role="status" data-ready="0">{msg}</p>"#,
            msg = html_escape(&gate.message)
        )
    } else if !gate.warnings.is_empty() {
        format!(
            r#"<p class="notice" id="cpn-login-services" role="status" data-ready="1">{msg}</p>"#,
            msg = html_escape(gate.warnings.first().map(String::as_str).unwrap_or(""))
        )
    } else {
        r#"<p class="notice" id="cpn-login-services" role="status" data-ready="1" hidden></p>"#
            .into()
    };
    let error_block = match error {
        Some(message) if !message.is_empty() => format!(
            r#"<p class="error" id="i18n-login-error" role="alert">{msg}</p>"#,
            msg = html_escape(message)
        ),
        _ => r#"<p class="error" id="i18n-login-error" role="alert" hidden></p>"#.into(),
    };
    let disabled = if gate.ready { "" } else { " disabled" };
    let poll_script = r#"
(function(){
  var notice=document.getElementById('cpn-login-services');
  var form=document.querySelector('form[action*="/login"]');
  var submit=document.getElementById('i18n-submit');
  var passkey=document.getElementById('i18n-passkey');
  var err=document.getElementById('i18n-login-error');
  function showErr(msg){
    if(!err) return;
    err.hidden=false;
    err.textContent=msg;
  }
  function applyReady(ready,message){
    if(notice){
      if(message){ notice.hidden=false; notice.textContent=message; }
      else { notice.hidden=true; notice.textContent=''; }
      notice.setAttribute('data-ready', ready ? '1' : '0');
    }
    if(submit) submit.disabled=!ready;
    if(passkey) passkey.disabled=!ready;
    if(form){
      Array.prototype.forEach.call(form.querySelectorAll('input'), function(el){
        if(el.type==='hidden') return;
        el.disabled=!ready;
      });
    }
  }
  var pollFails=0;
  var defaultTimeoutMsg='Could not confirm MariaDB/web health in time. Sign-in stays available; confirm panel services when you can.';
  function resetSignInButton(){
    if(!submit || !form) return;
    form.removeAttribute('data-cpn-submitting');
    // Do not re-enable while the health gate still blocks sign-in.
    if(notice && notice.getAttribute('data-ready')==='0'){
      submit.disabled=true;
      return;
    }
    submit.disabled=false;
    submit.textContent=submit.getAttribute('data-cpn-label')||'Sign in';
  }
  async function poll(){
    try{
      var ctrl=new AbortController();
      var t=setTimeout(function(){ctrl.abort();},6000);
      var res=await fetch('/api/login/services',{credentials:'same-origin',headers:{'Accept':'application/json'},signal:ctrl.signal});
      clearTimeout(t);
      if(!res.ok){ throw new Error('http '+res.status); }
      var data=await res.json().catch(function(){return {};});
      pollFails=0;
      var ready=!!data.ready;
      var warn0=(data.warnings&&data.warnings[0])||'';
      var msg=ready ? warn0 : (data.message||'');
      // Ready with no warnings: clear the notice (hide banner).
      if(ready && !msg){
        applyReady(true, '');
      } else {
        applyReady(ready, msg);
      }
      if(ready && notice && notice.getAttribute('data-was-blocked')==='1'){
        location.reload();
        return;
      }
      if(!ready && notice) notice.setAttribute('data-was-blocked','1');
    }catch(e){
      pollFails++;
      // Fail-closed: do not invite sign-in when health cannot be confirmed.
      applyReady(false, defaultTimeoutMsg);
      if(pollFails>=1 && notice){
        notice.setAttribute('data-was-blocked','1');
      }
    }
    setTimeout(poll, 4000);
  }
  if(notice && notice.getAttribute('data-ready')==='0'){
    notice.setAttribute('data-was-blocked','1');
  }
  setTimeout(poll, 4000);
  document.addEventListener('visibilitychange', function(){
    if(!document.hidden) resetSignInButton();
  });
  window.addEventListener('pageshow', function(){
    resetSignInButton();
  });
  if(form && submit){
    form.addEventListener('submit', function(ev){
      if(form.getAttribute('data-cpn-native')==='1') return;
      if(form.getAttribute('data-cpn-submitting')==='1'){
        ev.preventDefault();
        return;
      }
      ev.preventDefault();
      if(err){ err.hidden=true; err.textContent=''; }
      var label=submit.getAttribute('data-cpn-label')||submit.textContent||'Sign in';
      submit.setAttribute('data-cpn-label', label);
      form.setAttribute('data-cpn-submitting','1');
      submit.disabled=true;
      submit.textContent='Signing in...';
      function resetSubmit(){
        form.removeAttribute('data-cpn-submitting');
        submit.disabled=false;
        submit.textContent=submit.getAttribute('data-cpn-label')||label||'Sign in';
      }
      // Actix web::Form expects application/x-www-form-urlencoded.
      // FormData alone makes fetch send multipart/form-data (HTTP 415).
      var body=new URLSearchParams(new FormData(form));
      var ctrl=new AbortController();
      var settled=false;
      var timer=setTimeout(function(){ctrl.abort();},12000);
      var safety=setTimeout(function(){
        if(settled) return;
        try{ ctrl.abort(); }catch(_e){}
        showErr('Sign-in timed out. The panel may be busy with background work; wait a moment and try again.');
        resetSubmit();
      },13000);
      function preferReducedMotion(){
        return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      }
      function goAfterLogin(url, withFade){
        settled=true;
        clearTimeout(safety);
        try{
          if(withFade){ sessionStorage.setItem('cpn-login-fade','1'); }
          else { sessionStorage.removeItem('cpn-login-fade'); }
        }catch(_e){}
        var dest=url||'/dashboard';
        if(withFade && !preferReducedMotion()){
          document.body.classList.add('cpn-login-fade-out');
          setTimeout(function(){ location.assign(dest); }, 280);
        }else{
          location.assign(dest);
        }
        setTimeout(function(){ if(document.getElementById('i18n-submit')===submit) resetSubmit(); }, 2500);
      }
      fetch(form.getAttribute('action')||'/login',{
        method:'POST',
        headers:{
          'Content-Type':'application/x-www-form-urlencoded',
          'Accept':'application/json, text/html;q=0.8'
        },
        body:body,
        credentials:'same-origin',
        redirect:'follow',
        signal:ctrl.signal
      }).then(function(res){
        clearTimeout(timer);
        if(res.status===408 || res.status===504 || res.status===502){
          showErr('Sign-in timed out because the panel was busy. Wait a few seconds and try again.');
          return null;
        }
        var ctype=(res.headers.get('Content-Type')||'');
        if(ctype.indexOf('application/json')>=0){
          return res.json().then(function(data){
            if(data && data.ok && data.redirect){
              goAfterLogin(data.redirect, !!data.fade);
              return null;
            }
            showErr((data && data.error) || 'Sign-in failed. Try again.');
            try{ document.getElementById('password').focus(); }catch(_e){}
            return null;
          });
        }
        if(res.status>=300 && res.status<400){
          goAfterLogin(res.headers.get('Location')||'/dashboard', true);
          return null;
        }
        if(res.type==='opaqueredirect'){
          goAfterLogin('/login/2fa', false);
          return null;
        }
        try{
          var finalPath=new URL(res.url, location.origin).pathname;
          if(finalPath!=='/login'){
            goAfterLogin(res.url, finalPath.indexOf('/login')!==0);
            return null;
          }
        }catch(_e){}
        return res.text().then(function(html){
          if(res.status===401 || res.status===503 || res.ok){
            // Prefer in-page error when the HTML still looks like the login form.
            try{
              var doc=new DOMParser().parseFromString(html,'text/html');
              var nextErr=doc.getElementById('i18n-login-error');
              if(nextErr && nextErr.textContent && res.status===401){
                settled=true;
                clearTimeout(safety);
                showErr(nextErr.textContent);
                try{ document.getElementById('password').focus(); }catch(_e){}
                return;
              }
            }catch(_e){}
            settled=true;
            clearTimeout(safety);
            document.open();
            document.write(html);
            document.close();
            return;
          }
          showErr('Sign-in failed (HTTP '+res.status+'). Try again.');
        });
      }).catch(function(e){
        clearTimeout(timer);
        if(e && e.name==='AbortError'){
          showErr('Sign-in timed out. The panel may be overloaded; retry in a moment.');
        }else{
          showErr('Could not reach the panel. Confirm the service is running, then retry.');
        }
      }).finally(function(){
        if(settled) return;
        clearTimeout(safety);
        resetSubmit();
      });
    });
  }
})();
"#;

    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Sign in · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="login"{error_attr}{next_attr}{gate_attr}>
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <img class="brand-logo" src="/cpn-logo.png" alt="CPN Control Panel Network">
      <h1 id="i18n-title">Sign in</h1>
      {services_block}
      {error_block}
      <form method="post" action="/login{action_q}" autocomplete="on">
        {next_hidden}
        <label for="username" id="i18n-username">Username</label>
        <input id="username" name="username" value="" autocomplete="username" required{disabled}>
        <label for="password" id="i18n-password">Password</label>
        <div class="password-wrap">
          <input id="password" name="password" type="password" value="" autocomplete="current-password" required{disabled}>
          <button class="password-toggle" type="button" aria-label="Show password" onclick="cpnTogglePassword(this)">👁</button>
        </div>
        <label class="remember" for="remember_me">
          <input id="remember_me" name="remember_me" type="checkbox" value="1"{disabled}>
          <span id="i18n-remember">Remember me</span>
        </label>
        <div class="row">
          <span></span>
          <a id="i18n-forgot" href="/forgot-password">Reset password</a>
        </div>
        <button id="i18n-submit" type="submit"{disabled}>Sign in</button>
      </form>
      <p id="i18n-or" class="hint" style="margin-top:18px;text-align:center;">or</p>
      <button id="i18n-passkey" class="btn-secondary" type="button" onclick="cpnLoginPasskey()"{disabled}>Sign in with passkey</button>
      <p id="cpn-passkey-login-status" class="passkey-status" role="status"></p>
    </section>
  </main>
  <script>{passkey_script}</script>
  <script>{poll_script}</script>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        action_q = action_q,
        next_hidden = next_hidden,
        services_block = services_block,
        error_block = error_block,
        disabled = disabled,
        error_attr = if error.is_some() {
            r#" data-login-error="1""#
        } else {
            ""
        },
        next_attr = match safe_next.as_deref() {
            Some(n) => format!(r#" data-login-next="{}""#, html_escape(n)),
            None => String::new(),
        },
        gate_attr = if gate.ready {
            r#" data-services-ready="1""#
        } else {
            r#" data-services-ready="0""#
        },
        passkey_script = crate::panel_webauthn::passkey_client_script(),
        poll_script = poll_script,
        script = PANEL_I18N_SCRIPT,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct MfaPageOptions {
    pub totp_available: bool,
    pub passkey_available: bool,
}

/// Leaves /login/2fa for /login when the MFA pending session is gone (expired cookie,
/// restarted panel, finished in another tab) instead of trapping on a dead page.
const MFA_SESSION_WATCH_JS: &str = r#"
(function(){
  var back=(document.getElementById('cpn-mfa-back')||{}).href||'/login';
  var probe='/login/2fa/session';
  var next=document.body.getAttribute('data-login-next');
  if(next) probe+='?next='+encodeURIComponent(next);
  var leaving=false;
  var passkeyAutoStarted=false;
  function maybeAutoPasskey(){
    if(passkeyAutoStarted||leaving||!document.getElementById('i18n-passkey')) return;
    passkeyAutoStarted=true;
    setTimeout(function(){
      if(leaving) return;
      if(typeof cpnMfaPasskey==='function') cpnMfaPasskey({auto:true});
    },180);
  }
  window.cpnMfaDone=function(dest){
    if(window.__cpnMfaDone) return;
    window.__cpnMfaDone=true; leaving=true; window.__cpnMfaLeaving=true;
    var status=document.getElementById('cpn-passkey-login-status');
    if(status){ status.textContent=''; status.style.color=''; status.style.fontWeight=''; }
    var b=document.getElementById('i18n-login-error');
    if(b){ b.hidden=true; b.setAttribute('hidden',''); b.textContent=''; }
    var go=dest||'/dashboard';
    try{
      var next=document.body.getAttribute('data-login-next');
      if(!dest&&next&&next.charAt(0)==='/'&&next.charAt(1)!=='/') go=next;
    }catch(e){}
    location.replace(go);
  };
  function showExpired(msg){
    if(leaving||window.__cpnMfaDone) return; leaving=true;
    window.__cpnMfaLeaving=true;
    try{ if(window.__cpnPasskeyAbort) window.__cpnPasskeyAbort.abort(); }catch(e){}
    var status=document.getElementById('cpn-passkey-login-status');
    if(status){ status.textContent=''; status.style.color=''; status.style.fontWeight=''; }
    var btn=document.getElementById('i18n-passkey');
    if(btn) btn.disabled=true;
    var b=document.getElementById('i18n-login-error');
    if(b){ b.hidden=false; b.removeAttribute('hidden'); b.textContent=msg||'Your sign-in session expired. Returning to sign in...'; }
    var dest='/login?error=mfa_session_expired';
    try{
      var u=new URL(back, location.origin);
      if(u.pathname.indexOf('/login')===0){
        u.searchParams.set('error','mfa_session_expired');
        dest=u.pathname+u.search;
      }
    }catch(e){}
    setTimeout(function(){
      // Last look: a session may have been created while the notice was showing.
      fetch(probe,{credentials:'same-origin',cache:'no-store',headers:{'Accept':'application/json'}})
        .then(function(r){ return r.json(); })
        .then(function(d){
          if(d&&d.signed_in){ window.__cpnMfaDone=false; window.cpnMfaDone(d.redirect); }
          else location.replace(dest);
        })
        .catch(function(){ location.replace(dest); });
    },1200);
  }
  // Pending MFA cookie missing: confirm with the server first. When sign-in already
  // succeeded (duplicate request, slow navigation) go to the dashboard, never show the error.
  window.cpnMfaExpired=function(msg){
    if(leaving||window.__cpnMfaDone) return;
    fetch(probe,{credentials:'same-origin',cache:'no-store',headers:{'Accept':'application/json'}})
      .then(function(r){ return r.json(); })
      .then(function(d){
        if(d&&d.signed_in) window.cpnMfaDone(d.redirect);
        else showExpired(msg);
      })
      .catch(function(){ showExpired(msg); });
  };
  function check(){
    if(leaving||window.__cpnMfaDone) return;
    fetch(probe,{credentials:'same-origin',cache:'no-store',headers:{'Accept':'application/json'}})
      .then(function(r){ return r.json(); })
      .then(function(d){
        if(leaving||window.__cpnMfaDone) return;
        if(d && d.signed_in) window.cpnMfaDone(d.redirect);
        else if(d && d.valid===false) showExpired();
        else maybeAutoPasskey();
      })
      .catch(function(){});
  }
  document.addEventListener('submit',function(){ window.__cpnMfaDone=true; leaving=true; },true);
  setInterval(check,15000);
  check();
  document.addEventListener('visibilitychange',function(){ if(!document.hidden) check(); });
  window.addEventListener('pageshow',function(e){ if(e.persisted) check(); });
})();
"#;

pub fn panel_mfa_html(
    status: &InstallerStatus,
    error: Option<&str>,
    next: Option<&str>,
    options: MfaPageOptions,
) -> String {
    let initial_locale = resolve_initial_locale(status);
    let safe_next = next.and_then(crate::login_next::sanitize_login_next);
    let next_hidden = match safe_next.as_deref() {
        Some(n) => format!(
            r#"<input type="hidden" name="next" value="{val}">"#,
            val = html_escape(n)
        ),
        None => String::new(),
    };
    let back_href = crate::login_next::login_location(safe_next.as_deref());
    let error_block = match error {
        Some(message) if !message.is_empty() => format!(
            r#"<p class="error" id="i18n-login-error" role="alert">{msg}</p>"#,
            msg = html_escape(message)
        ),
        _ => r#"<p class="error" id="i18n-login-error" role="alert" hidden></p>"#.into(),
    };
    let intro = if options.totp_available && options.passkey_available {
        "Enter a 6-digit authenticator or backup code, or use a passkey (Windows Hello, a security key, or another WebAuthn authenticator)."
    } else if options.passkey_available {
        "Confirm sign-in with a passkey (Windows Hello, a security key, or another WebAuthn authenticator registered for this account)."
    } else {
        "Enter the 6-digit code from your authenticator app, or a one-time backup code."
    };
    let passkey_only_recovery = if options.passkey_available && !options.totp_available {
        r#"<p class="hint" style="margin-top:14px;">If you no longer have this passkey, a server operator can clear MFA with <code>sudo cpn mfa clear --username YOURUSER --yes</code>, then sign in again to enroll TOTP or a new passkey.</p>"#
    } else {
        ""
    };
    let totp_form = if options.totp_available {
        format!(
            r#"<form method="post" action="/login/2fa" autocomplete="off">
        {next_hidden}
        <label for="code">Authenticator code</label>
        <input id="code" name="code" type="text" inputmode="numeric" autocomplete="one-time-code" required maxlength="32" autofocus>
        <button type="submit">Verify</button>
      </form>"#,
            next_hidden = next_hidden
        )
    } else {
        String::new()
    };
    let passkey_block = if options.passkey_available {
        let or_line = if options.totp_available {
            r#"<p id="i18n-or" class="hint" style="margin-top:18px;text-align:center;">or</p>"#
        } else {
            ""
        };
        format!(
            r#"{or_line}
      <button id="i18n-passkey" class="btn-secondary" type="button" onclick="cpnMfaPasskey()">Sign in with passkey</button>
      <p id="cpn-passkey-login-status" class="passkey-status" role="status"></p>"#,
            or_line = or_line
        )
    } else {
        String::new()
    };
    let passkey_script = if options.passkey_available {
        crate::panel_webauthn::passkey_client_script()
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Two-factor · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="login-mfa"{next_attr}>
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <p id="i18n-brand" style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1>Two-factor authentication</h1>
      <p class="hint">{intro}</p>
      {error_block}
      {totp_form}
      {passkey_block}
      {passkey_only_recovery}
      <p class="hint"><a id="cpn-mfa-back" href="{back_href}">Back to sign in</a></p>
    </section>
  </main>
  <script>{passkey_script}</script>
  <script>{watch_script}</script>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        watch_script = MFA_SESSION_WATCH_JS,
        intro = html_escape(intro),
        error_block = error_block,
        totp_form = totp_form,
        passkey_block = passkey_block,
        passkey_only_recovery = passkey_only_recovery,
        back_href = html_escape(&back_href),
        next_attr = match safe_next.as_deref() {
            Some(n) => format!(r#" data-login-next="{}""#, html_escape(n)),
            None => String::new(),
        },
        passkey_script = passkey_script,
        script = PANEL_I18N_SCRIPT,
    )
}

pub fn forgot_password_html() -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Forgot password · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="forgot">
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <img class="brand-logo" src="/cpn-logo.png" alt="CPN Control Panel Network">
      <h1 id="i18n-title">Forgot password</h1>
      <p class="hint" id="i18n-forgot-intro">Enter your username or email. If a matching account exists, we email a one-time reset link when SMTP or local Postfix is available.</p>
      <form method="post" action="/forgot-password" autocomplete="on">
        <label for="account" id="i18n-forgot-account">Username/Email</label>
        <input id="account" name="account" type="text" autocomplete="username" required>
        <button id="i18n-forgot-submit" type="submit">Request reset</button>
      </form>
      <p class="hint" id="i18n-forgot-smtp">Reset emails use configured SMTP when present, otherwise local Postfix if it is running. The message includes a time-limited link to set a new password.</p>
      <div class="command-box">
        <strong id="i18n-forgot-cli">If email cannot be delivered, a server operator can run:</strong>
        <code>sudo cpn password</code>
      </div>
      <p><a id="i18n-forgot-back" href="/login">Back to sign in</a></p>
    </section>
  </main>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        script = PANEL_I18N_SCRIPT,
    )
}

pub fn forgot_password_ack_html() -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Forgot password · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="forgot-ack">
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <p id="i18n-brand" style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1 id="i18n-title">Check your inbox</h1>
      <p class="hint" id="i18n-forgot-ack"></p>
      <p class="hint" id="i18n-forgot-smtp"></p>
      <p><a id="i18n-forgot-back" href="/login">Back to sign in</a></p>
    </section>
  </main>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        script = PANEL_I18N_SCRIPT,
    )
}

pub fn reset_password_html(token: &str, error: Option<&str>) -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    let error_block = match error {
        Some(message) if !message.is_empty() => format!(
            r#"<p class="error" id="i18n-reset-error" role="alert">{msg}</p>"#,
            msg = html_escape(message)
        ),
        _ => r#"<p class="error" id="i18n-reset-error" role="alert" hidden></p>"#.into(),
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Reset password · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="reset-password"{error_attr}>
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <p id="i18n-brand" style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1 id="i18n-title">Choose a new password</h1>
      <p class="hint" id="i18n-reset-intro"></p>
      {error_block}
      <form method="post" action="/reset-password" autocomplete="on">
        <input type="hidden" name="token" value="{token}">
        <label for="password" id="i18n-reset-password">New password</label>
        <input id="password" name="password" type="password" autocomplete="new-password" required>
        <label for="password_confirm" id="i18n-reset-confirm">Confirm password</label>
        <input id="password_confirm" name="password_confirm" type="password" autocomplete="new-password" required>
        <button id="i18n-reset-submit" type="submit">Save new password</button>
      </form>
      <p><a id="i18n-forgot-back" href="/login">Back to sign in</a></p>
    </section>
  </main>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        token = html_escape(token),
        error_block = error_block,
        error_attr = if error.is_some() {
            r#" data-reset-error="1""#
        } else {
            ""
        },
        script = PANEL_I18N_SCRIPT,
    )
}

pub fn mfa_enroll_cli_confirm_html(token: &str, username: &str) -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex,nofollow">
  <title>Continue MFA enroll · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="mfa-enroll-confirm">
  <main>
    <section class="card">
      <p style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1>Continue MFA enrollment</h1>
      <p class="hint">Operator link for account <strong>{user}</strong>. Click continue in a desktop browser to open the Security page (passkeys / Windows Hello). Chat or email link previews do not use this step.</p>
      <form method="post" action="/account/security/enroll-cli" autocomplete="off">
        <input type="hidden" name="token" value="{token}">
        <button type="submit">Continue to Security</button>
      </form>
      <p class="hint">This confirmation is single-use and expires with the enroll link (15 minutes).</p>
      <p><a href="/login">Back to login</a></p>
    </section>
  </main>
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        user = html_escape(username),
        token = html_escape(token),
    )
}

pub fn mfa_enroll_cli_invalid_html(message: &str) -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex,nofollow">
  <title>MFA enroll link · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="mfa-enroll-invalid">
  <main>
    <section class="card">
      <p style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1>MFA enroll link unavailable</h1>
      <p class="error" role="alert">{msg}</p>
      <p class="hint">Ask a server operator to run <code>sudo cpn mfa enroll-url --username YOURUSER</code> and open the new HTTPS link in a desktop browser.</p>
      <p><a href="/login">Back to login</a></p>
    </section>
  </main>
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        msg = html_escape(message),
    )
}

pub fn reset_password_invalid_html(message: &str) -> String {
    let boot = load_bootstrap();
    let initial_locale = boot
        .as_ref()
        .map(|value| normalize_panel_locale(&value.language))
        .unwrap_or("en");
    format!(
        r#"<!DOCTYPE html>
<html lang="{locale}" data-initial-locale="{locale}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Reset password · CPN Panel</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="reset-invalid">
  <main>
    <section class="card">
      <div id="cpn-lang-host" class="lang-host"></div>
      <p id="i18n-brand" style="color:#0066cc;font-size:12px;font-weight:700;letter-spacing:.08em;margin:0 0 8px;">CPN PANEL</p>
      <h1 id="i18n-title">Reset link unavailable</h1>
      <p class="error" role="alert">{msg}</p>
      <p class="hint" id="i18n-reset-invalid-hint"></p>
      <p><a id="i18n-forgot-back" href="/forgot-password">Request a new reset</a></p>
    </section>
  </main>
  {script}
</body>
</html>"#,
        locale = initial_locale,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        msg = html_escape(message),
        script = PANEL_I18N_SCRIPT,
    )
}

pub fn installer_token_required_html() -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en" data-initial-locale="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>CPN Installer</title>
  {favicons}
  <style>{styles}</style>
</head>
<body data-page="token">
  <main>
    <section class="card" style="width:min(100%,480px)">
      <div id="cpn-lang-host" class="lang-host"></div>
      <h1 id="i18n-auth-title">Open the installer URL with its token</h1>
      <p id="i18n-auth-body">Installation is not finished yet. Use the full URL printed in the installer console, including the ?token=... query parameter.</p>
      <p id="i18n-auth-recovery-title" class="muted" style="margin-top:1.25rem;font-weight:650;">Recovery on the server</p>
      <ul class="muted" style="margin:0.35rem 0 0;padding-left:1.2rem;line-height:1.45;">
        <li id="i18n-auth-recovery-file"><code>sudo cat /var/lib/cpn/installer-bootstrap.token</code></li>
        <li id="i18n-auth-recovery-cli"><code>sudo cpn-installer --show-bootstrap-token</code></li>
        <li id="i18n-auth-recovery-resume"><code>sudo cpn-installer --cli</code></li>
      </ul>
      <p><a id="i18n-auth-login" href="/login">If installation already finished, open panel login.</a></p>
    </section>
  </main>
  {script}
</body>
</html>"#,
        favicons = brand_favicon_links(),
        styles = shared_auth_styles(),
        script = PANEL_I18N_SCRIPT,
    )
}

#[cfg(test)]
mod tests {
    use super::{MfaPageOptions, forgot_password_html, panel_login_html, panel_mfa_html};
    use crate::model::InstallerStatus;

    #[test]
    fn login_has_logo_and_password_visibility_control() {
        let html = panel_login_html(&InstallerStatus::default(), None, None);
        assert!(html.contains("/cpn-logo.png"));
        assert!(html.contains("/favicon.ico"));
        assert!(html.contains("cpnTogglePassword"));
        assert!(html.contains("cpn-login-services"));
        assert!(html.contains("/api/login/services"));
        assert!(html.contains("Signing in..."));
        assert!(html.contains("data-cpn-submitting"));
        assert!(html.contains("redirect:'follow'"));
        assert!(html.contains("MariaDB/web health"));
        assert!(html.contains("12000"));
    }

    #[test]
    fn mfa_page_shows_passkey_when_available() {
        let html = panel_mfa_html(
            &InstallerStatus::default(),
            None,
            None,
            MfaPageOptions {
                totp_available: true,
                passkey_available: true,
            },
        );
        assert!(html.contains("cpnMfaPasskey"));
        assert!(html.contains("Sign in with passkey"));
        assert!(html.contains("Windows Hello"));
        assert!(html.contains("Authenticator code"));
        assert!(html.contains("maybeAutoPasskey"));
        assert!(html.contains("auto:true"));
        assert!(html.contains("id=\"i18n-login-error\""));
        assert!(!html.contains("sudo cpn mfa clear"));
    }

    #[test]
    fn mfa_page_leaves_for_login_when_session_is_gone() {
        let html = panel_mfa_html(
            &InstallerStatus::default(),
            None,
            None,
            MfaPageOptions {
                totp_available: true,
                passkey_available: true,
            },
        );
        assert!(html.contains("/login/2fa/session"));
        assert!(html.contains("cpnMfaExpired"));
        assert!(
            html.contains("check();"),
            "session watch must run immediately so a stale /login/2fa does not trap"
        );
        assert!(html.contains("id=\"cpn-mfa-back\""));
        assert!(
            html.contains("error=mfa_session_expired") || html.contains("'mfa_session_expired'"),
            "expiry redirect must carry a visible login error code"
        );
        assert!(
            html.contains("__cpnPasskeyAbort") || html.contains("Waiting for authenticator"),
            "passkey wait state must be clearable on expiry"
        );
    }
    #[test]
    fn mfa_page_never_shows_expired_error_after_successful_sign_in() {
        let html = panel_mfa_html(
            &InstallerStatus::default(),
            None,
            Some("/dashboard"),
            MfaPageOptions {
                totp_available: true,
                passkey_available: true,
            },
        );
        assert!(
            html.contains("cpnMfaDone"),
            "watcher must expose a success path"
        );
        assert!(
            html.contains("d.signed_in") || html.contains("d&&d.signed_in"),
            "session probe must treat a live panel session as success"
        );
        assert!(
            html.contains("window.__cpnMfaDone"),
            "success flag must suppress the expired-session error"
        );
        let expired = html.find("function showExpired").expect("showExpired");
        let tail = &html[expired..];
        assert!(tail.contains("fetch(probe,"));
        assert!(tail.contains("signed_in"));
        let entry = html
            .find("window.cpnMfaExpired=function")
            .expect("cpnMfaExpired");
        let entry_tail = &html[entry..entry + 700];
        assert!(entry_tail.contains("fetch(probe,"));
    }
    #[test]
    fn mfa_page_passkey_only_shows_operator_recovery_hint() {
        let html = panel_mfa_html(
            &InstallerStatus::default(),
            None,
            None,
            MfaPageOptions {
                totp_available: false,
                passkey_available: true,
            },
        );
        assert!(html.contains("Sign in with passkey"));
        assert!(!html.contains("Authenticator code"));
        assert!(html.contains("sudo cpn mfa clear"));
    }

    #[test]
    fn recovery_offers_email_form_and_cli_fallback() {
        let html = forgot_password_html();
        assert!(html.contains("action=\"/forgot-password\""));
        assert!(html.contains("name=\"account\""));
        assert!(html.contains("sudo cpn password"));
        assert!(
            !html.contains("For security, password recovery is performed directly on the server.")
        );
    }
}
