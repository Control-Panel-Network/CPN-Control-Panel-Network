//! Browser WebAuthn client script (register / login / MFA) and message helpers.

/// Map a browser WebAuthn error into a short, high-contrast operator message.
/// No raw W3C URLs. Used by unit tests and embedded in `passkey_client_script`.
pub fn passkey_user_message_logic_js() -> &'static str {
    r#"
function cpnStripUrls(text){
  return String(text||'').replace(/https?:\/\/\S+/gi,'').replace(/\s{2,}/g,' ').replace(/\s+([.,;:!?])/g,'$1').trim();
}
function cpnPasskeyUserMessage(err,kind){
  const name=String((err&&err.name)||'');
  const raw=String((err&&err.message)||err||'');
  const lower=raw.toLowerCase();
  if(/does not support passkeys/i.test(raw)){
    return 'This browser does not support passkeys.';
  }
  if(/open this page as http:\/\/localhost/i.test(raw) || /not 127\.0\.0\.1/i.test(raw)){
    return cpnStripUrls(raw) || 'Open this page as http://localhost with the same port for passkeys.';
  }
  if(/no passkey is registered/i.test(raw) || /no passkeys registered/i.test(raw)){
    return 'No passkey is registered for this account.';
  }
  if(/services are still starting|sign-in is disabled/i.test(raw)){
    return cpnStripUrls(raw) || 'Panel services are still starting. Sign-in is temporarily disabled.';
  }
  if(name==='SecurityError' || /relying party|rp id|securityerror/i.test(lower)){
    return 'Passkey could not run for this site address. Use http://localhost with the same port (127.0.0.1 is redirected automatically), or your panel hostname.';
  }
  if(name==='InvalidStateError' || /already registered|invalid state/i.test(lower)){
    if(/already pending|pending/i.test(lower)){
      return kind==='login'
        ? 'Passkey sign-in is already waiting. Approve or cancel the previous prompt, then try again.'
        : 'Passkey registration is already waiting. Approve or cancel the previous prompt, then try again.';
    }
    return kind==='login'
      ? 'This passkey cannot be used right now. Try another device or authenticator.'
      : 'This passkey is already registered.';
  }
  if(/already pending/i.test(lower)){
    return kind==='login'
      ? 'Passkey sign-in is already waiting. Approve or cancel the previous prompt, then try again.'
      : 'Passkey registration is already waiting. Approve or cancel the previous prompt, then try again.';
  }
  if(kind==='register' && /electron|cursor\//i.test(String((navigator&&navigator.userAgent)||''))
    && (name==='NotAllowedError' || name==='NotSupportedError' || name==='UnknownError')){
    return 'This embedded browser cannot save a Windows Hello passkey. Open the panel in Chrome or Edge and register the passkey there.';
  }
  if(name==='NotSupportedError' || /not supported|incongruent|inconsistent|protection policy/i.test(lower)){
    return kind==='login'
      ? 'This authenticator cannot sign in here. Try Windows Hello or a FIDO2 security key.'
      : 'This authenticator cannot register here. Try Windows Hello or a FIDO2 security key, or pick Save another way in the browser prompt.';
  }
  if(name==='NetworkError' || /network|failed to fetch/i.test(lower)){
    return 'Could not reach the panel to finish the passkey step. Check the connection and try again.';
  }
  if(name==='AbortError'){
    return kind==='login'
      ? 'Passkey sign-in was cancelled. Try again when ready.'
      : 'Passkey registration was cancelled. Try again when ready.';
  }
  if(name==='NotAllowedError'){
    // Chrome uses the same NotAllowedError for cancel, timeout, missing UV/PIN, and no authenticator.
    return kind==='login'
      ? 'Passkey sign-in did not complete. Touch your security key or approve Windows Hello when prompted. If you cancelled, try again.'
      : 'Passkey registration did not complete. Touch your security key or approve Windows Hello when prompted. A FIDO2 PIN helps on security keys. If you cancelled, try again.';
  }
  // Do not treat a W3C URL in the message as cancel; many WebAuthn errors include one.
  if(/challenge expired|ceremony expired|ceremony expired or missing/i.test(lower)){
    return cpnStripUrls(raw) || 'Passkey challenge expired. Try sign-in with passkey again.';
  }
  if(/windows hello|pin, or biometric|authenticator code/i.test(lower)){
    return cpnStripUrls(raw) || 'This passkey needs Windows Hello or a PIN. Unlock the device, or use an authenticator code.';
  }
  if(/incorrect passkey|not registered|different account|unknown credential/i.test(lower)){
    return cpnStripUrls(raw) || 'Incorrect passkey. Try again or use another sign-in method.';
  }
  if((err&&(err.status===408||err.status===504||err.status===502)) || name==='TimeoutError'){
    return kind==='login'
      ? 'Passkey sign-in timed out. Try again and complete the prompt sooner.'
      : 'Passkey registration timed out. Try again and complete the prompt sooner.';
  }
  if(/timed out|timeout/i.test(lower) && !/not allowed/i.test(lower)){
    return kind==='login'
      ? 'Passkey sign-in timed out. Try again and complete the prompt sooner.'
      : 'Passkey registration timed out. Try again and complete the prompt sooner.';
  }
  const cleaned=cpnStripUrls(raw);
  if(cleaned) return cleaned;
  return kind==='login' ? 'Passkey sign-in failed. Try again.' : 'Passkey registration failed. Try again.';
}
"#
}

/// Client JS for register (profile) and login ceremonies.
pub fn passkey_client_script() -> String {
    let messages = passkey_user_message_logic_js();
    format!(
        r#"
function cpnB64urlToBuf(b64url){{
  const s=String(b64url).replace(/-/g,'+').replace(/_/g,'/');
  const pad='='.repeat((4-(s.length%4))%4);
  const bin=atob(s+pad);
  const out=new Uint8Array(bin.length);
  for(let i=0;i<bin.length;i++) out[i]=bin.charCodeAt(i);
  return out.buffer;
}}
function cpnBufToB64url(buf){{
  const bytes=new Uint8Array(buf);
  let s='';
  for(const b of bytes) s+=String.fromCharCode(b);
  return btoa(s).replace(/\+/g,'-').replace(/\//g,'_').replace(/=+$/,'');
}}
async function cpnDecodeCreateOptions(pk){{
  pk.challenge=cpnB64urlToBuf(pk.challenge);
  pk.user.id=cpnB64urlToBuf(pk.user.id);
  if(pk.excludeCredentials){{
    for(const c of pk.excludeCredentials){{ c.id=cpnB64urlToBuf(c.id); }}
  }}
  return pk;
}}
async function cpnDecodeGetOptions(pk){{
  pk.challenge=cpnB64urlToBuf(pk.challenge);
  // Never force USB security-key UX when Windows Hello (platform) is enrolled.
  try{{ delete pk.hints; }}catch(e){{}}
  if(pk.allowCredentials){{
    for(const c of pk.allowCredentials){{ c.id=cpnB64urlToBuf(c.id); }}
  }}
  return pk;
}}
function cpnCredToJson(cred){{
  const r={{
    id:cred.id,
    rawId:cpnBufToB64url(cred.rawId),
    type:cred.type,
    response:{{}}
  }};
  const resp=cred.response;
  if(resp.clientDataJSON) r.response.clientDataJSON=cpnBufToB64url(resp.clientDataJSON);
  if(resp.attestationObject) r.response.attestationObject=cpnBufToB64url(resp.attestationObject);
  if(resp.authenticatorData) r.response.authenticatorData=cpnBufToB64url(resp.authenticatorData);
  if(resp.signature) r.response.signature=cpnBufToB64url(resp.signature);
  if(resp.userHandle) r.response.userHandle=cpnBufToB64url(resp.userHandle);
  try{{
    if(typeof resp.getTransports==='function'){{
      const t=resp.getTransports();
      if(Array.isArray(t)&&t.length) r.response.transports=t;
    }}
  }}catch(e){{}}
  try{{
    if(typeof cred.getClientExtensionResults==='function'){{
      r.clientExtensionResults=cred.getClientExtensionResults()||{{}};
    }}
  }}catch(e){{}}
  return r;
}}
function cpnAuthenticatorMeta(cred,kind){{
  const meta={{registration_path:kind||''}};
  try{{
    const attachment=cred&&cred.authenticatorAttachment;
    if(attachment) meta.authenticator_attachment=String(attachment);
  }}catch(e){{}}
  try{{
    const resp=cred&&cred.response;
    if(resp&&typeof resp.getTransports==='function'){{
      const t=resp.getTransports();
      if(Array.isArray(t)&&t.length) meta.transports=t.map(String);
    }}
  }}catch(e){{}}
  try{{
    if(cred&&typeof cred.getClientExtensionResults==='function'){{
      const ext=cred.getClientExtensionResults()||{{}};
      if(ext.credProps&&typeof ext.credProps.rk==='boolean'){{
        meta.cred_props_rk=ext.credProps.rk;
      }}
    }}
  }}catch(e){{}}
  return meta;
}}
async function cpnJson(url,body){{
  const res=await fetch(url,{{
    method:'POST',
    headers:{{'Content-Type':'application/json','Accept':'application/json'}},
    credentials:'same-origin',
    body:JSON.stringify(body||{{}})
  }});
  const data=await res.json().catch(()=>({{}}));
  if(!res.ok){{
    if(res.status===408||res.status===504||res.status===502){{
      const te=new Error(cpnStripUrls(data.error||'Passkey request timed out. Try again.'));
      te.status=res.status; te.name='TimeoutError'; te.code=data.code||''; te.redirect=data.redirect||'';
      throw te;
    }}
    const e=new Error(cpnStripUrls(data.error||('Request failed ('+res.status+')')));
    e.status=res.status; e.code=data.code||''; e.redirect=data.redirect||'';
    throw e;
  }}
  return data;
}}
function cpnShowPasskeyError(message){{
  const msg=cpnStripUrls(message)||'Passkey sign-in failed.';
  const banner=document.getElementById('i18n-login-error');
  if(banner){{
    banner.hidden=false;
    banner.removeAttribute('hidden');
    banner.setAttribute('role','alert');
    banner.textContent=msg;
    try{{ banner.scrollIntoView({{behavior:'smooth',block:'nearest'}}); }}catch(e){{}}
  }}
  const status=document.getElementById('cpn-passkey-login-status')
    ||document.getElementById('cpn-passkey-status');
  if(status){{
    if(banner){{
      status.textContent='';
      status.style.color='';
      status.style.fontWeight='';
    }}else{{
      status.textContent=msg;
      status.style.color='#fecaca';
      status.style.fontWeight='650';
    }}
  }}
  if(!banner && !status){{
    try{{ window.alert(msg); }}catch(e){{}}
  }}
}}
function cpnClearPasskeyError(){{
  const banner=document.getElementById('i18n-login-error');
  if(banner && !document.body.getAttribute('data-login-error')){{
    banner.hidden=true;
    banner.textContent='';
  }}
  const status=document.getElementById('cpn-passkey-login-status')
    ||document.getElementById('cpn-passkey-status');
  if(status){{
    status.textContent='';
    status.style.color='';
    status.style.fontWeight='';
  }}
}}
function cpnPreferLocalhostForPasskeys(){{
  const h=String((location&&location.hostname)||'');
  if(h==='127.0.0.1'||h==='[::1]'||h==='::1'){{
    const port=location.port?(':'+location.port):'';
    const dest='http://localhost'+port+location.pathname+location.search+location.hash;
    try{{ location.replace(dest); }}catch(e){{ location.href=dest; }}
    return true;
  }}
  return false;
}}
function cpnBeginPasskeyCeremony(){{
  window.__cpnPasskeySeq=(window.__cpnPasskeySeq||0)+1;
  const seq=window.__cpnPasskeySeq;
  try{{ if(window.__cpnPasskeyAbort) window.__cpnPasskeyAbort.abort(); }}catch(e){{}}
  let abort=null;
  try{{ abort=new AbortController(); window.__cpnPasskeyAbort=abort; }}catch(e){{}}
  return {{seq:seq, abort:abort}};
}}
function cpnPasskeyStillCurrent(seq){{
  return seq===window.__cpnPasskeySeq;
}}
function cpnFinishPasskeyCeremony(abort){{
  if(window.__cpnPasskeyAbort===abort) window.__cpnPasskeyAbort=null;
}}
{messages}
function cpnNormalizeCreateOptions(pk, kind){{
  // Strip security-key-only hints so Edge does not force Microsoft Password Manager
  // or security-key-only UX on the first attempt.
  try{{ delete pk.hints; }}catch(e){{}}
  if(!pk.authenticatorSelection) pk.authenticatorSelection={{}};
  if(kind==='platform'){{
    // Prefer local Windows Hello over hybrid cloud save prompts.
    pk.authenticatorSelection.authenticatorAttachment='platform';
    // Windows Hello saves a discoverable passkey; discouraged resident keys and
    // CredProtect/uvm extensions can make Windows report it cannot save the key.
    pk.authenticatorSelection.residentKey='required';
    pk.authenticatorSelection.requireResidentKey=true;
    pk.authenticatorSelection.userVerification='required';
    if(pk.extensions){{
      try{{ delete pk.extensions.credentialProtectionPolicy; }}catch(e){{}}
      try{{ delete pk.extensions.enforceCredentialProtectionPolicy; }}catch(e){{}}
      try{{ delete pk.extensions.credProtect; }}catch(e){{}}
      try{{ delete pk.extensions.uvm; }}catch(e){{}}
    }}
    // Local-device hint (not the USB-only security-key hint).
    pk.hints=['client-device'];
  }}else if(kind==='security-key'){{
    pk.authenticatorSelection.authenticatorAttachment='cross-platform';
  }}
  return pk;
}}
async function cpnRegisterPasskey(){{
  const status=document.getElementById('cpn-passkey-status');
  // One button: Hello-friendly platform first, then presence-only security-key.
  const attempts=['platform','security-key'];
  try{{
    cpnClearPasskeyError();
    if(!window.PublicKeyCredential) throw new Error('This browser does not support passkeys');
    // Browsers bind RP ID to the page host; use localhost (not 127.0.0.1) for create().
    if(cpnPreferLocalhostForPasskeys()) return;
    const label=(document.getElementById('cpn-passkey-label')||{{}}).value||'';
    const next=cpnPasskeyRegisterNext();
    let lastErr=null;
    for(let i=0;i<attempts.length;i++){{
      const kind=attempts[i];
      try{{
        if(status){{
          status.style.color='';
          status.style.fontWeight='';
          status.textContent='Waiting for authenticator...';
        }}
        const start=await cpnJson('/account/users/profile/passkey/register/start',{{kind:kind}});
        const pk=cpnNormalizeCreateOptions(await cpnDecodeCreateOptions(start.publicKey), kind);
        const cer=cpnBeginPasskeyCeremony();
        try{{
          const createOpts={{publicKey:pk}};
          if(cer.abort) createOpts.signal=cer.abort.signal;
          const cred=await navigator.credentials.create(createOpts);
          if(!cpnPasskeyStillCurrent(cer.seq)) return;
          if(!cred) throw new Error('Passkey registration did not complete.');
          const finish=await cpnJson('/account/users/profile/passkey/register/finish',{{
            ceremony_id:start.ceremony_id,
            label:label,
            next:next,
            authenticator:cpnAuthenticatorMeta(cred,kind),
            credential:cpnCredToJson(cred)
          }});
          if(status) status.textContent='Passkey registered.';
          const go=finish.redirect||next||'';
          if(go){{ location.href=go; return; }}
          location.reload();
          return;
        }}finally{{
          cpnFinishPasskeyCeremony(cer.abort);
        }}
      }}catch(err){{
        lastErr=err;
        const name=String((err&&err.name)||'');
        const msg=String((err&&err.message)||'');
        // Retry security-key when Hello options fail or the user dismisses Hello /
        // picks a path that cannot complete with platform UV-required options.
        const canFallback=i===0
          && (name==='NotSupportedError'
            || name==='NotAllowedError'
            || name==='UnknownError'
            || /incongruent|inconsistent|not supported|protection policy/i.test(msg));
        if(!canFallback) throw err;
      }}
    }}
    if(lastErr) throw lastErr;
  }}catch(err){{
    const msg=cpnPasskeyUserMessage(err,'register');
    cpnShowPasskeyError(msg);
    if(status) status.textContent=msg;
  }}
}}
function cpnPasskeyRegisterNext(){{
  const path=String((location&&location.pathname)||'');
  const enroll=document.getElementById('cpn-passkey-enroll');
  if(enroll){{
    // MFA gate may overlay Edit/View profile; return there so another passkey can be added.
    if(path==='/account/users/modify'||path.indexOf('/account/users/modify/')===0
      ||path==='/account/users/profile'||path.indexOf('/account/users/profile/')===0){{
      return '/account/users/modify?tab=security&notice=Passkey+registered';
    }}
    const fromEnroll=enroll.getAttribute('data-redirect');
    if(fromEnroll) return fromEnroll;
    return '/account/users/modify?tab=security&notice=Passkey+registered';
  }}
  const box=document.getElementById('cpn-passkey-register');
  if(box){{
    const fromBox=box.getAttribute('data-redirect');
    if(fromBox) return fromBox;
  }}
  if(path.indexOf('/account/users/')===0){{
    return '/account/users/modify?tab=security&notice=Passkey+registered';
  }}
  return '';
}}
async function cpnLoginPasskey(){{
  const status=document.getElementById('cpn-passkey-login-status');
  const cer=cpnBeginPasskeyCeremony();
  try{{
    cpnClearPasskeyError();
    if(document.body && document.body.getAttribute('data-services-ready')==='0'){{
      throw new Error('Panel services are still starting. Sign-in is disabled until Web server and MariaDB are running.');
    }}
    if(!window.PublicKeyCredential) throw new Error('This browser does not support passkeys');
    if(cpnPreferLocalhostForPasskeys()) return;
    if(status){{ status.textContent='Waiting for authenticator...'; status.style.color=''; status.style.fontWeight=''; }}
    const start=await cpnJson('/login/passkey/start',{{}});
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    const pk=await cpnDecodeGetOptions(start.publicKey);
    const getOpts={{publicKey:pk}};
    if(cer.abort) getOpts.signal=cer.abort.signal;
    const cred=await navigator.credentials.get(getOpts);
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    if(!cred) throw new Error('Passkey sign-in did not complete.');
    const finish=await cpnJson('/login/passkey/finish',{{
      ceremony_id:start.ceremony_id,
      credential:cpnCredToJson(cred),
      next:(document.body&&document.body.getAttribute('data-login-next'))||new URLSearchParams(location.search).get('next')||''
    }});
    location.href=finish.redirect||'/dashboard';
  }}catch(err){{
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    cpnShowPasskeyError(cpnPasskeyUserMessage(err,'login'));
  }}finally{{
    cpnFinishPasskeyCeremony(cer.abort);
  }}
}}
async function cpnMfaPasskey(opts){{
  opts=opts||{{}};
  const auto=!!opts.auto;
  const status=document.getElementById('cpn-passkey-login-status');
  const cer=cpnBeginPasskeyCeremony();
  try{{
    cpnClearPasskeyError();
    if(!window.PublicKeyCredential) throw new Error('This browser does not support passkeys');
    if(cpnPreferLocalhostForPasskeys()) return;
    if(status){{ status.textContent='Waiting for authenticator...'; status.style.color=''; status.style.fontWeight=''; }}
    const start=await cpnJson('/login/2fa/passkey/start',{{}});
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    const pk=await cpnDecodeGetOptions(start.publicKey);
    const getOpts={{publicKey:pk}};
    if(cer.abort) getOpts.signal=cer.abort.signal;
    const cred=await navigator.credentials.get(getOpts);
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    if(!cred) throw new Error('Passkey sign-in did not complete.');
    const finish=await cpnJson('/login/2fa/passkey/finish',{{
      ceremony_id:start.ceremony_id,
      credential:cpnCredToJson(cred),
      next:(document.body&&document.body.getAttribute('data-login-next'))||new URLSearchParams(location.search).get('next')||''
    }});
    // Sign-in succeeded: stop the 2FA page watcher so it can never flash the expired-session error.
    window.__cpnMfaDone=true; window.__cpnMfaLeaving=true;
    location.href=finish.redirect||'/dashboard';
  }}catch(err){{
    if(!cpnPasskeyStillCurrent(cer.seq)) return;
    if(window.__cpnMfaDone) return;
    if(err&&err.name==='AbortError'&&window.__cpnMfaLeaving){{
      return;
    }}
    if(err&&err.code==='mfa_session_expired'&&typeof window.cpnMfaExpired==='function'){{
      window.cpnMfaExpired(err.message);
      return;
    }}
    const name=String((err&&err.name)||'');
    if(auto&&(name==='AbortError'||name==='NotAllowedError')){{
      if(status){{
        status.textContent='Click Sign in with passkey when you are ready (Windows Hello or your security key).';
        status.style.color='';
        status.style.fontWeight='';
      }}
      return;
    }}
    cpnShowPasskeyError(cpnPasskeyUserMessage(err,'login'));
  }}finally{{
    cpnFinishPasskeyCeremony(cer.abort);
  }}
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::{passkey_client_script, passkey_user_message_logic_js};

    #[test]
    fn mfa_passkey_marks_success_before_navigating() {
        let script = passkey_client_script();
        let mfa = script
            .find("async function cpnMfaPasskey")
            .expect("cpnMfaPasskey");
        let body = &script[mfa..];
        let done = body.find("window.__cpnMfaDone=true").expect("done flag");
        let nav = body
            .find("location.href=finish.redirect")
            .expect("redirect");
        assert!(
            done < nav,
            "success flag must be set before navigation starts"
        );
        assert!(
            body.contains("if(window.__cpnMfaDone) return;"),
            "late errors after success must not surface"
        );
    }
    #[test]
    fn register_script_sends_next_and_prefers_profile_return() {
        let script = passkey_client_script();
        assert!(
            script.contains("function cpnPasskeyRegisterNext"),
            "client must compute context-aware return path"
        );
        assert!(
            script.contains("next:next"),
            "register finish must send next for server allowlist"
        );
        assert!(
            script.contains("/account/users/modify?tab=security&notice=Passkey+registered"),
            "profile/edit overlay must return to Modify User Security tab"
        );
        assert!(
            script.contains("finish.redirect||next"),
            "client must honor server redirect"
        );
        assert!(
            script.contains("function cpnShowPasskeyError"),
            "login/2FA must surface high-contrast passkey errors"
        );
        assert!(
            script.contains("function cpnMfaPasskey"),
            "2FA page must offer passkey assertion"
        );
        assert!(
            script.contains("const auto=!!opts.auto"),
            "2FA passkey must support silent auto-start failures"
        );
        assert!(
            script.contains("Click Sign in with passkey when you are ready"),
            "auto passkey denial must not use the red failure banner"
        );
        assert!(
            script.contains("function cpnPreferLocalhostForPasskeys"),
            "passkey ceremonies must redirect 127.0.0.1 to localhost"
        );
        assert!(
            script.contains("location.replace(dest)"),
            "localhost redirect must replace the current page"
        );
    }

    #[test]
    fn error_mapper_does_not_treat_w3c_url_as_cancel() {
        let logic = passkey_user_message_logic_js();
        assert!(
            !logic.contains("/w3\\.org\\/TR\\/webauthn/i.test"),
            "W3C URL alone must not map to cancelled/timed out"
        );
        assert!(
            logic.contains("name==='NotAllowedError'"),
            "NotAllowedError must have its own friendly branch"
        );
        assert!(
            logic.contains("name==='AbortError'"),
            "AbortError must map to cancelled, not a generic timeout"
        );
        assert!(
            logic.contains("name==='SecurityError'"),
            "SecurityError/RP ID must stay distinct"
        );
        assert!(
            logic.contains("name==='NotSupportedError'"),
            "NotSupportedError must stay distinct from cancel"
        );
        assert!(
            !logic.contains("cancelled or timed out"),
            "avoid the old ambiguous cancelled-or-timed-out copy"
        );
        assert!(
            logic.contains("Touch your security key") || logic.contains("approve Windows Hello"),
            "NotAllowedError copy should guide YubiKey / Hello"
        );
        assert!(
            logic.contains("already pending") || logic.contains("already waiting"),
            "Chrome pending-request errors need a friendly mapper"
        );
        assert!(
            logic.contains("err.status===408") || logic.contains("TimeoutError"),
            "HTTP 408/abort timeout must map to a visible timeout message"
        );
        assert!(
            !logic.contains("Use Register with Windows Hello"),
            "register errors must not point at dual Hello/security-key buttons"
        );
    }

    #[test]
    fn register_script_uses_single_button_flow() {
        let script = passkey_client_script();
        assert!(
            script.contains("Waiting for authenticator..."),
            "single-button status must say Waiting for authenticator"
        );
        assert!(
            script.contains("function cpnBeginPasskeyCeremony"),
            "must abort a stale credentials.get before starting another"
        );
        assert!(
            script.contains("cpnPasskeyStillCurrent"),
            "must ignore results from a superseded WebAuthn request"
        );
        assert!(
            script.contains("already pending"),
            "must map Chrome pending-request errors to friendly copy"
        );
        assert!(
            script.contains("status===408"),
            "must surface 408/timeout instead of silent fail"
        );
        assert!(
            script.contains("if(banner)"),
            "2FA errors belong on the high-contrast banner, not a duplicate faint footer"
        );
        assert!(
            !script.contains("Waiting for Windows Hello"),
            "must not show Windows Hello-specific waiting copy"
        );
        assert!(
            script.contains("function cpnNormalizeCreateOptions"),
            "client must normalize create options for a unified picker"
        );
        assert!(
            script.contains("delete pk.hints"),
            "client must strip security-key-only hints"
        );
        assert!(
            script.matches("delete pk.hints").count() >= 2,
            "create and get options must both strip security-key-only hints so Windows Hello can appear"
        );
        assert!(
            script.contains("'platform','security-key'")
                || script.contains("\"platform\",\"security-key\"")
                || script.contains("attempts=['platform','security-key']"),
            "single button must try platform then security-key"
        );
        assert!(
            script.contains("authenticatorAttachment='platform'"),
            "platform attempt must prefer local Hello attachment"
        );
        assert!(
            script.contains("name==='NotAllowedError'"),
            "Hello NotAllowed must fall back to security-key"
        );
        assert!(
            script.contains("residentKey='required'") && script.contains("hints=['client-device']"),
            "platform register must request a discoverable local passkey"
        );
        assert!(
            script.contains("delete pk.extensions.credentialProtectionPolicy"),
            "platform register must drop CredProtect so Windows can save the passkey"
        );
        assert!(
            script.contains("function cpnAuthenticatorMeta"),
            "register finish must send authenticator metadata"
        );
        assert!(
            script.contains("authenticator:cpnAuthenticatorMeta(cred,kind)"),
            "finish body must include authenticator meta from the credential"
        );
        assert!(
            script.contains("getTransports"),
            "client must collect transports when the browser exposes them"
        );
    }

    #[test]
    fn status_color_is_high_contrast_on_dark() {
        let script = passkey_client_script();
        assert!(
            script.contains("#fecaca"),
            "passkey status errors need a light red on dark theme"
        );
    }
}
