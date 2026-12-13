//! Pure config snippets and OLS httpd helpers for panel HTTPS front proxy.

pub const OLS_VH_NAME: &str = "CPNPanel";
pub const ACME_WEBROOT: &str = "/var/lib/cpn/acme-webroot";
pub const HTTPD_CONF: &str = "/usr/local/lsws/conf/httpd_config.conf";
pub const NGINX_CONF: &str = "/etc/nginx/conf.d/cpn-panel-https.conf";
pub const CADDY_SNIPPET: &str = "/etc/caddy/Caddyfile.d/cpn-panel-https.caddy";

/// True when an OLS listener config maps `hostname` onto `vh_name`.
pub fn conf_maps_host_to_vhost(conf: &str, hostname: &str, vh_name: &str) -> bool {
    let host = hostname.trim();
    let vh = vh_name.trim();
    if host.is_empty() || vh.is_empty() {
        return false;
    }
    let variants = [
        format!("map {vh} {host}"),
        format!("  map {vh} {host}"),
        format!("map                      {vh} {host}"),
        format!("  map                      {vh} {host}"),
    ];
    variants.iter().any(|line| conf.contains(line))
}

/// True when `httpd_config.conf` maps HTTP(S) for `hostname` onto the given virtual host name.
pub fn ols_listener_maps_host_to_vhost(hostname: &str, vh_name: &str) -> bool {
    let Ok(conf) = std::fs::read_to_string(HTTPD_CONF) else {
        return false;
    };
    conf_maps_host_to_vhost(&conf, hostname, vh_name)
}

/// Certbot HTTP-01 webroot for renewals: panel listener maps use the shared ACME webroot.
pub fn certbot_webroot_for_site(hostname: &str, site_docroot: &str) -> String {
    if ols_listener_maps_host_to_vhost(hostname, OLS_VH_NAME) {
        return ACME_WEBROOT.to_string();
    }
    site_docroot.trim_end_matches('/').to_string()
}

/// Pure OLS vhconf body for panel reverse proxy (+ ACME webroot, optional vhssl).
pub fn ols_panel_proxy_vhconf(
    listen_port: u16,
    acme_webroot: &str,
    tls: Option<(&str, &str)>,
) -> String {
    let mut body = format!(
        "docRoot                   {acme_webroot}/\n\
         enableGzip                1\n\
         extprocessor cpnpanel {{\n\
           type                    proxy\n\
           address                 http://127.0.0.1:{listen_port}\n\
           maxConns                200\n\
           pcKeepAliveTimeout      60\n\
           initTimeout             60\n\
           retryTimeout            0\n\
           respBuffer              0\n\
         }}\n\
         context /.well-known/acme-challenge/ {{\n\
           location                {acme_webroot}/.well-known/acme-challenge/\n\
           allowBrowse             1\n\
           addDefaultCharset       off\n\
           accessControl  {{\n\
             allow                 *\n\
           }}\n\
         }}\n\
         context /.well-known/ {{\n\
           location                {acme_webroot}/.well-known/\n\
           allowBrowse             1\n\
           addDefaultCharset       off\n\
           accessControl  {{\n\
             allow                 *\n\
           }}\n\
         }}\n\
         context / {{\n\
           type                    proxy\n\
           handler                 cpnpanel\n\
           addDefaultCharset       off\n\
         }}\n"
    );
    if let Some((fullchain, privkey)) = tls {
        body.push_str(&format!(
            "vhssl  {{\n\
               keyFile                 {privkey}\n\
               certFile                {fullchain}\n\
               certChain               1\n\
             }}\n"
        ));
    }
    body
}

/// Pure nginx server blocks for panel hostname (HTTP ACME + optional HTTPS proxy).
pub fn nginx_panel_proxy_conf(
    hostname: &str,
    listen_port: u16,
    acme_webroot: &str,
    cert: Option<(&str, &str)>,
) -> String {
    let mut out = String::new();
    out.push_str("# Managed by CPN panel HTTPS front (do not edit by hand)\n");
    out.push_str(&format!(
        "server {{\n\
           listen 80;\n\
           listen [::]:80;\n\
           server_name {hostname};\n\
           location /.well-known/acme-challenge/ {{\n\
             root {acme_webroot};\n\
           }}\n"
    ));
    if let Some((fullchain, privkey)) = cert {
        out.push_str(&format!(
            "  location / {{\n\
               proxy_http_version 1.1;\n\
               proxy_set_header Host $host;\n\
               proxy_set_header X-Real-IP $remote_addr;\n\
               proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\
               proxy_set_header X-Forwarded-Proto $scheme;\n\
               proxy_set_header Upgrade $http_upgrade;\n\
               proxy_set_header Connection \"upgrade\";\n\
               proxy_pass http://127.0.0.1:{listen_port};\n\
             }}\n\
           }}\n"
        ));
        out.push_str(&format!(
            "server {{\n\
               listen 443 ssl http2;\n\
               listen [::]:443 ssl http2;\n\
               server_name {hostname};\n\
               ssl_certificate {fullchain};\n\
               ssl_certificate_key {privkey};\n\
               location / {{\n\
                 proxy_http_version 1.1;\n\
                 proxy_set_header Host $host;\n\
                 proxy_set_header X-Real-IP $remote_addr;\n\
                 proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\
                 proxy_set_header X-Forwarded-Proto $scheme;\n\
                 proxy_set_header Upgrade $http_upgrade;\n\
                 proxy_set_header Connection \"upgrade\";\n\
                 proxy_pass http://127.0.0.1:{listen_port};\n\
               }}\n\
             }}\n"
        ));
    } else {
        out.push_str(&format!(
            "  location / {{\n\
               proxy_http_version 1.1;\n\
               proxy_set_header Host $host;\n\
               proxy_set_header X-Real-IP $remote_addr;\n\
               proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\
               proxy_set_header X-Forwarded-Proto $scheme;\n\
               proxy_set_header Upgrade $http_upgrade;\n\
               proxy_set_header Connection \"upgrade\";\n\
               proxy_pass http://127.0.0.1:{listen_port};\n\
             }}\n\
           }}\n"
        ));
    }
    out
}

/// Pure Caddyfile snippet for panel hostname (Caddy manages TLS when public DNS works).
pub fn caddy_panel_proxy_snippet(hostname: &str, listen_port: u16) -> String {
    format!(
        "# Managed by CPN panel HTTPS front\n\
         {hostname} {{\n\
           reverse_proxy 127.0.0.1:{listen_port}\n\
         }}\n"
    )
}

/// Canonical `virtualHost CPNPanel` block (docRoot on ACME webroot, unrestrained for HTTP-01).
pub fn ols_panel_virtual_host_block(vh_name: &str, acme_webroot: &str) -> String {
    format!(
        "\nvirtualHost {vh_name} {{\n\
           vhRoot                  {acme_webroot}/\n\
           configFile              $SERVER_ROOT/conf/vhosts/{vh_name}/vhconf.conf\n\
           allowSymbolLink         1\n\
           enableScript            1\n\
           restrained              0\n\
         }}\n"
    )
}

/// Insert or repair the panel virtual host stanza in `httpd_config.conf`.
pub fn ensure_ols_panel_virtual_host(conf: &str, vh_name: &str, acme_webroot: &str) -> String {
    let marker = format!("virtualHost {vh_name}");
    let block = ols_panel_virtual_host_block(vh_name, acme_webroot);
    let Some(start) = conf.find(&marker) else {
        let mut out = conf.to_string();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&block);
        return out;
    };
    let rest = &conf[start..];
    let Some(end_rel) = rest.find("\n}") else {
        return conf.to_string();
    };
    let block_end = start + end_rel + 2;
    let mut out = String::with_capacity(conf.len() + block.len());
    out.push_str(&conf[..start]);
    out.push_str(block.trim_start());
    if !block.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&conf[block_end..]);
    out
}

pub fn insert_map_before_catchall(conf: &str, listener: &str, map_line: &str) -> Option<String> {
    if conf.contains(map_line.trim()) {
        return None;
    }
    let marker = format!("listener {listener}");
    let start = conf.find(&marker)?;
    let rest = &conf[start..];
    let end_rel = rest.find("\n}")?;
    let block_end = start + end_rel;
    let before = &conf[..block_end];
    let after = &conf[block_end..];
    if let Some(catch) = before.rfind("map ") {
        let catch_slice = &before[catch..];
        if catch_slice.contains('*') {
            let mut out = String::with_capacity(conf.len() + map_line.len() + 2);
            out.push_str(&before[..catch]);
            out.push_str(map_line);
            if !map_line.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&before[catch..]);
            out.push_str(after);
            return Some(out);
        }
    }
    let mut out = String::with_capacity(conf.len() + map_line.len() + 2);
    out.push_str(before);
    out.push('\n');
    out.push_str(map_line.trim_end());
    out.push('\n');
    out.push_str(after);
    Some(out)
}

/// Remap a panel host alias from `CPNPanel` back to its named vhost for correct SNI.
///
/// Aliases often keep an existing site vhost with a dedicated certificate. Sharing the
/// primary `CPNPanel` vhssl breaks Cloudflare Full/Strict (HTTP 526) because OLS serves
/// only the primary hostname cert on that vhost.
pub fn remap_panel_alias_to_named_vhost(conf: &str, alias: &str) -> String {
    let host = alias.trim();
    if host.is_empty() {
        return conf.to_string();
    }
    let replacement = format!("  map                      {host} {host}");
    let stale_variants = [
        format!("map                     {OLS_VH_NAME} {host}"),
        format!("  map                     {OLS_VH_NAME} {host}"),
        format!("map                      {OLS_VH_NAME} {host}"),
        format!("  map                      {OLS_VH_NAME} {host}"),
    ];
    let mut out = conf.to_string();
    for stale in stale_variants {
        if out.contains(&stale) {
            out = out.replace(&stale, &replacement);
        }
    }
    out
}

/// Replace stale `map <panel-host> <panel-host>` rows (website vhost) with `CPNPanel`.
///
/// Leftover site maps break panel HTTPS: missing docroot fails vhost load, Cloudflare
/// sees wrong or default certs (526), and `/account/security/enroll-cli` never reaches CPN.
pub fn retarget_panel_hostname_listener_maps(conf: &str, hostname: &str, vh_name: &str) -> String {
    let host = hostname.trim();
    if host.is_empty() {
        return conf.to_string();
    }
    let replacement = format!("  map                      {vh_name} {host}");
    let stale_variants = [
        format!("map                     {host} {host}"),
        format!("  map                     {host} {host}"),
        format!("map                      {host} {host}"),
        format!("  map                      {host} {host}"),
    ];
    let mut out = conf.to_string();
    for stale in stale_variants {
        if out.contains(&stale) {
            out = out.replace(&stale, &replacement);
        }
    }
    out
}

/// Ensure the panel hostname is reachable over HTTPS without stealing site SNI.
///
/// Prefer mapping `CPNPanel` onto an existing public `SSL` / `Default` listener.
/// Only create a dedicated `CPNHttps` listener when no `*:443` SSL listener exists.
/// Never bind a second competing `*:443` listener beside an existing site SSL listener
/// (that caused post-migration subdomain HTTPS 404s: panel cert won SNI).
pub fn ensure_ols_https_listener(
    conf: &str,
    hostname: &str,
    fullchain: &str,
    privkey: &str,
) -> String {
    let map_line = format!("  map                      {OLS_VH_NAME} {hostname}\n");
    let mut updated = retarget_panel_hostname_listener_maps(conf, hostname, OLS_VH_NAME);

    // Always wire panel onto the primary public listeners when present.
    for listener in ["SSL", "SSL IPv6", "Default", "CPNHttp"] {
        if updated.contains(&format!("listener {listener}"))
            && let Some(next) = insert_map_before_catchall(&updated, listener, &map_line)
        {
            updated = next;
        }
    }

    let has_public_ssl = listener_binds_public_443(&updated, "SSL")
        || listener_binds_public_443(&updated, "Default");

    if updated.contains("listener CPNHttps") {
        // If a public SSL listener already owns *:443, keep CPNHttps off that port.
        if has_public_ssl {
            updated = relocate_cpn_https_off_public_443(&updated, fullchain, privkey, hostname);
        } else if !updated.contains(fullchain) || !updated.contains(privkey) {
            updated = rewrite_ols_listener_certs(&updated, fullchain, privkey);
        }
        if let Some(next) = insert_map_before_catchall(&updated, "CPNHttps", &map_line) {
            updated = next;
        }
        return updated;
    }

    if has_public_ssl {
        // Panel is already mapped onto SSL/Default above; optional loopback listener
        // remains available for local tooling without competing for public SNI.
        updated.push_str(&format!(
            "\nlistener CPNHttps {{\n\
               address                 127.0.0.1:20443\n\
               secure                  1\n\
               keyFile                 {privkey}\n\
               certFile                {fullchain}\n\
               map                     {OLS_VH_NAME} {hostname}\n\
             }}\n"
        ));
        return updated;
    }

    // Fresh OLS install with no site SSL listener yet: CPN may own *:443.
    updated.push_str(&format!(
        "\nlistener CPNHttps {{\n\
           address                 *:443\n\
           secure                  1\n\
           keyFile                 {privkey}\n\
           certFile                {fullchain}\n\
           map                     {OLS_VH_NAME} {hostname}\n\
         }}\n"
    ));
    updated
}

fn listener_binds_public_443(conf: &str, listener: &str) -> bool {
    let marker = format!("listener {listener}");
    let Some(start) = conf.find(&marker) else {
        return false;
    };
    let rest = &conf[start..];
    let Some(end_rel) = rest.find("\n}") else {
        return false;
    };
    let block = &rest[..end_rel];
    let secure = block.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("secure") && t.contains('1')
    });
    let addr_443 = block.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("address") && (t.contains("*:443") || t.contains("0.0.0.0:443"))
    });
    secure && addr_443
}

fn relocate_cpn_https_off_public_443(
    conf: &str,
    fullchain: &str,
    privkey: &str,
    hostname: &str,
) -> String {
    let marker = "listener CPNHttps";
    let Some(start) = conf.find(marker) else {
        return conf.to_string();
    };
    let rest = &conf[start..];
    let Some(end_rel) = rest.find("\n}") else {
        return conf.to_string();
    };
    let block_end = start + end_rel + 2;
    let block = &conf[start..block_end];
    if !block.contains("*:443") && !block.contains("0.0.0.0:443") {
        return conf.to_string();
    }
    let replacement = format!(
        "listener CPNHttps {{\n\
           address                 127.0.0.1:20443\n\
           secure                  1\n\
           keyFile                 {privkey}\n\
           certFile                {fullchain}\n\
           map                     {OLS_VH_NAME} {hostname}\n\
         }}\n"
    );
    let mut out = String::new();
    out.push_str(&conf[..start]);
    out.push_str(&replacement);
    out.push_str(&conf[block_end..]);
    out
}

fn rewrite_ols_listener_certs(conf: &str, fullchain: &str, privkey: &str) -> String {
    let marker = "listener CPNHttps";
    let Some(start) = conf.find(marker) else {
        return conf.to_string();
    };
    let rest = &conf[start..];
    let Some(end_rel) = rest.find("\n}") else {
        return conf.to_string();
    };
    let block_end = start + end_rel + 2;
    let block = &conf[start..block_end];
    let mut rewritten = String::new();
    for line in block.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("keyFile") {
            rewritten.push_str(&format!("  keyFile                 {privkey}\n"));
        } else if trimmed.starts_with("certFile") {
            rewritten.push_str(&format!("  certFile                {fullchain}\n"));
        } else {
            rewritten.push_str(line);
            rewritten.push('\n');
        }
    }
    let mut out = String::new();
    out.push_str(&conf[..start]);
    out.push_str(rewritten.trim_end());
    out.push('\n');
    out.push_str(&conf[block_end..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_panel_vhost_repairs_restrained_and_vhroot() {
        let base = "virtualHost CPNPanel {\n  vhRoot                  /var/www/cpn/\n  configFile              $SERVER_ROOT/conf/vhosts/CPNPanel/vhconf.conf\n  allowSymbolLink         1\n  enableScript            1\n  restrained              1\n}\n";
        let out = ensure_ols_panel_virtual_host(base, "CPNPanel", "/var/lib/cpn/acme-webroot");
        assert!(out.contains("restrained              0"));
        assert!(out.contains("vhRoot                  /var/lib/cpn/acme-webroot/"));
        assert!(!out.contains("restrained              1"));
    }

    #[test]
    fn ensure_panel_vhost_appends_when_missing() {
        let base = "listener Default {\n  address *:80\n}\n";
        let out = ensure_ols_panel_virtual_host(base, "CPNPanel", "/var/lib/cpn/acme-webroot");
        assert!(out.contains("virtualHost CPNPanel"));
        assert!(out.contains("restrained              0"));
    }

    #[test]
    fn ols_vhconf_proxies_listen_port_and_acme() {
        let body = ols_panel_proxy_vhconf(2087, "/var/lib/cpn/acme-webroot", None);
        assert!(body.contains("http://127.0.0.1:2087"));
        assert!(body.contains("type                    proxy"));
        assert!(body.contains("context /.well-known/acme-challenge/"));
        assert!(body.contains("context /.well-known/"));
        assert!(!body.contains("https://127.0.0.1:2087"));
    }

    #[test]
    fn ols_vhconf_includes_vhssl_when_tls_paths_given() {
        let body = ols_panel_proxy_vhconf(
            2087,
            "/var/lib/cpn/acme-webroot",
            Some((
                "/etc/letsencrypt/live/panel.example.com/fullchain.pem",
                "/etc/letsencrypt/live/panel.example.com/privkey.pem",
            )),
        );
        assert!(body.contains("vhssl  {"));
        assert!(body.contains("fullchain.pem"));
        assert!(body.contains("privkey.pem"));
    }

    #[test]
    fn nginx_conf_http_only_without_cert() {
        let body =
            nginx_panel_proxy_conf("panel.example.com", 2087, "/var/lib/cpn/acme-webroot", None);
        assert!(body.contains("server_name panel.example.com"));
        assert!(body.contains("proxy_pass http://127.0.0.1:2087"));
        assert!(body.contains("acme-challenge"));
        assert!(!body.contains("listen 443"));
    }

    #[test]
    fn nginx_conf_https_when_cert_paths_given() {
        let body = nginx_panel_proxy_conf(
            "panel.example.com",
            2087,
            "/var/lib/cpn/acme-webroot",
            Some((
                "/etc/letsencrypt/live/panel.example.com/fullchain.pem",
                "/etc/letsencrypt/live/panel.example.com/privkey.pem",
            )),
        );
        assert!(body.contains("listen 443 ssl"));
        assert!(body.contains("ssl_certificate "));
        assert!(body.contains("listen 80;"));
        assert!(body.contains("proxy_pass http://127.0.0.1:2087"));
        assert!(!body.contains("return 301"));
    }

    #[test]
    fn caddy_snippet_uses_hostname_without_port() {
        let body = caddy_panel_proxy_snippet("panel.example.com", 2087);
        assert!(body.contains("panel.example.com {"));
        assert!(body.contains("reverse_proxy 127.0.0.1:2087"));
        assert!(!body.contains(":2087 {"));
    }

    #[test]
    fn never_builds_https_on_listen_port_in_snippets() {
        let ols = ols_panel_proxy_vhconf(2087, "/tmp/acme", None);
        let nginx = nginx_panel_proxy_conf("a.example.com", 2087, "/tmp/acme", None);
        let caddy = caddy_panel_proxy_snippet("a.example.com", 2087);
        for body in [ols, nginx, caddy] {
            assert!(!body.contains("https://127.0.0.1:2087"));
            assert!(!body.contains("https://0.0.0.0:2087"));
        }
    }

    #[test]
    fn retarget_replaces_stale_panel_hostname_site_map() {
        let base = "listener SSL {\n  map                     panel.example.com panel.example.com\n  address *:443\n}\n";
        let out = retarget_panel_hostname_listener_maps(base, "panel.example.com", "CPNPanel");
        assert!(out.contains("map                      CPNPanel panel.example.com"));
        assert!(!out.contains("panel.example.com panel.example.com"));
    }

    #[test]
    fn certbot_webroot_uses_acme_store_when_host_maps_to_cpn_panel() {
        let conf =
            "listener Default {\n  address *:80\n  map                      CPNPanel lab-panel.example.com\n}\n";
        assert!(conf_maps_host_to_vhost(conf, "lab-panel.example.com", OLS_VH_NAME));
        assert!(!conf_maps_host_to_vhost(conf, "other.example.com", OLS_VH_NAME));
    }

    #[test]
    fn ols_https_listener_appends_once_when_no_public_ssl() {
        let base = "listener CPNHttp {\n  address *:80\n  secure 0\n  map CPN *\n}\n";
        let once = ensure_ols_https_listener(
            base,
            "panel.example.com",
            "/c/fullchain.pem",
            "/c/privkey.pem",
        );
        assert!(once.contains("listener CPNHttps"));
        assert!(once.contains("address                 *:443"));
        assert!(once.contains("map                     CPNPanel panel.example.com"));
        let twice = ensure_ols_https_listener(
            &once,
            "panel.example.com",
            "/c/fullchain.pem",
            "/c/privkey.pem",
        );
        assert_eq!(twice.matches("listener CPNHttps").count(), 1);
    }

    #[test]
    fn ols_https_does_not_steal_existing_site_ssl_443() {
        let base = "listener SSL {\n  address *:443\n  secure 1\n  keyFile /k\n  certFile /c\n  map site.example.com site.example.com\n}\n";
        let out = ensure_ols_https_listener(
            base,
            "panel.example.com",
            "/c/fullchain.pem",
            "/c/privkey.pem",
        );
        assert!(out.contains("map                      CPNPanel panel.example.com"));
        assert!(out.contains("listener SSL"));
        // Dedicated CPNHttps must not compete on public *:443 beside site SSL.
        let cpn = out
            .split("listener CPNHttps")
            .nth(1)
            .expect("CPNHttps present");
        let cpn_block = cpn.split("\n}").next().unwrap_or("");
        assert!(cpn_block.contains("127.0.0.1:20443"));
        assert!(!cpn_block.contains("*:443"));
    }

    #[test]
    #[test]
    fn remap_alias_off_cpn_panel_vhost_for_sni() {
        let base = "listener SSL {\n  map                      CPNPanel alias.example.com\n  map site.example.com site.example.com\n}\n";
        let out = remap_panel_alias_to_named_vhost(base, "alias.example.com");
        assert!(out.contains("map                      alias.example.com alias.example.com"));
        assert!(!out.contains("CPNPanel alias.example.com"));
    }

    #[test]
    fn relocates_existing_cpn_https_off_public_443() {
        let base = "listener SSL {\n  address *:443\n  secure 1\n  map site.example.com site.example.com\n}\n\
listener CPNHttps {\n  address *:443\n  secure 1\n  keyFile /old.key\n  certFile /old.crt\n  map CPNPanel panel.example.com\n}\n";
        let out = ensure_ols_https_listener(
            base,
            "panel.example.com",
            "/c/fullchain.pem",
            "/c/privkey.pem",
        );
        let cpn = out
            .split("listener CPNHttps")
            .nth(1)
            .expect("CPNHttps present");
        let cpn_block = cpn.split("\n}").next().unwrap_or("");
        assert!(cpn_block.contains("127.0.0.1:20443"));
        assert!(!cpn_block.contains("*:443"));
    }
}
