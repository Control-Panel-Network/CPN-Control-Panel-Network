//! Nginx / Caddy / OpenLiteSpeed reverse-proxy snippets for webmail.

pub fn nginx_webmail_conf(docroot: &str, port: u16) -> String {
    format!(
        "# Managed by CPN (issue #6)\n\
         server {{\n\
           listen 127.0.0.1:{port};\n\
           server_name localhost;\n\
           root {docroot};\n\
           index index.php index.html;\n\
           # Deny sensitive paths before try_files / PHP (bare /data and /data/).\n\
           location ~ ^/(\\.|config|temp|logs|data)(/|$) {{\n\
             deny all;\n\
             return 403;\n\
           }}\n\
           location / {{\n\
             try_files $uri $uri/ /index.php?$query_string;\n\
           }}\n\
           # SnappyMail SPA uses PATH_INFO under index.php/ (not only bare .php).\n\
           location ~ ^(.+\\.php)(/.*)?$ {{\n\
             include fastcgi_params;\n\
             fastcgi_split_path_info ^(.+\\.php)(/.*)$;\n\
             fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n\
             fastcgi_param PATH_INFO $fastcgi_path_info;\n\
             fastcgi_pass unix:/run/php-fpm/cpn-webmail.sock;\n\
           }}\n\
         }}\n"
    )
}

pub fn caddy_webmail_snippet(docroot: &str, port: u16) -> String {
    format!(
        "# Managed by CPN (issue #6)\n\
         http://127.0.0.1:{port} {{\n\
           @denied path /data /data/* /temp /temp/* /logs /logs/* /config /config/* /.*\n\
           handle @denied {{\n\
             respond 403\n\
           }}\n\
           root * {docroot}\n\
           php_fastcgi unix//run/php-fpm/cpn-webmail.sock\n\
           file_server\n\
         }}\n"
    )
}

pub fn ols_webmail_vhconf(docroot: &str) -> String {
    // LiteSpeed may 301 /data -> /data/ before context match. Rewrite denies bare
    // and slashed paths with 403 so health checks and browsers never follow a redirect.
    format!(
        "docRoot                   {docroot}/\n\
         enableGzip                1\n\
         index  {{\n\
           useServer               0\n\
           indexFiles              index.php, index.html\n\
         }}\n\
         extprocessor cpnphp {{\n\
           type                    fcgi\n\
           address                 uds:///run/php-fpm/cpn-webmail.sock\n\
           maxConns                24\n\
           initTimeout             60\n\
           retryTimeout            0\n\
           persistConn             1\n\
           respBuffer              0\n\
           autoStart               0\n\
         }}\n\
         scriptHandler  {{\n\
           add                     fcgi:cpnphp php\n\
         }}\n\
         context /data/ {{\n\
           type                    NULL\n\
           location                {docroot}/data/\n\
           allowBrowse             0\n\
           accessControl  {{\n\
             deny                  *\n\
           }}\n\
         }}\n\
         context /temp/ {{\n\
           type                    NULL\n\
           location                {docroot}/temp/\n\
           allowBrowse             0\n\
           accessControl  {{\n\
             deny                  *\n\
           }}\n\
         }}\n\
         context /logs/ {{\n\
           type                    NULL\n\
           location                {docroot}/logs/\n\
           allowBrowse             0\n\
           accessControl  {{\n\
             deny                  *\n\
           }}\n\
         }}\n\
         context / {{\n\
           type                    NULL\n\
           location                {docroot}/\n\
           allowBrowse             1\n\
           rewrite  {{\n\
             enable                1\n\
           }}\n\
           addDefaultCharset       off\n\
         }}\n\
         rewrite  {{\n\
           enable                  1\n\
           rules                   <<<END_rules\n\
RewriteRule ^/(data|temp|logs|config)(/.*)?$ - [F,L]\n\
RewriteRule ^(.*)$ - [E=HTTP_AUTHORIZATION:%{{HTTP:Authorization}}]\n\
END_rules\n\
         }}\n"
    )
}

/// OLS listener + virtualHost block for the CPN webmail loopback.
pub fn ols_webmail_listener_block(port: u16) -> String {
    format!(
        "\nvirtualHost CPNWebmail {{\n  vhRoot                  /opt/cpn-webmail/\n  configFile              $SERVER_ROOT/conf/vhosts/CPNWebmail/vhconf.conf\n  allowSymbolLink         1\n  enableScript            1\n  restrained              1\n}}\n\nlistener CPNWebmailHttp {{\n  address                 127.0.0.1:{port}\n  secure                  0\n  map                     CPNWebmail *\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install_webmail_runtime::SNAPPYMAIL_DATA_DIR;

    #[test]
    fn frontend_configs_deny_sensitive_paths() {
        let nginx = nginx_webmail_conf("/opt/cpn-webmail/snappymail", 8080);
        assert!(nginx.contains("listen 127.0.0.1:8080"));
        assert!(nginx.contains("return 403") && nginx.contains("temp|logs|data"));
        assert!(
            nginx.contains("PATH_INFO") && nginx.contains("fastcgi_split_path_info"),
            "nginx must accept index.php/ PATH_INFO for SnappyMail SPA"
        );
        let caddy = caddy_webmail_snippet("/opt/cpn-webmail/snappymail", 18081);
        assert!(caddy.contains("http://127.0.0.1:18081"));
        assert!(caddy.contains("respond 403") && caddy.contains("/data /data/*"));
        let vh = ols_webmail_vhconf("/opt/cpn-webmail/snappymail");
        assert!(vh.contains("context /data/") && vh.contains("deny                  *"));
        assert!(vh.contains("RewriteRule ^/(data|temp|logs|config)(/.*)?$ - [F,L]"));
        assert!(
            vh.contains("maxConns                24"),
            "OLS webmail must allow the same concurrency as php-fpm max_children"
        );
        assert!(!vh.contains("maxConns                8"));
        let listener = ols_webmail_listener_block(8088);
        assert!(listener.contains("127.0.0.1:8088"));
        assert!(SNAPPYMAIL_DATA_DIR.starts_with("/var/lib/"));
    }
}
