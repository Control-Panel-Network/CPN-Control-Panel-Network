//! OLS/LSWS vhconf helpers: sensitive-path denies and soft-preserve of custom contexts.

/// Contexts CPN always (re)applies for defense-in-depth under the document root.
pub const SENSITIVE_URI_CONTEXTS: &[(&str, &str)] = &[
    ("/logs/", "logs"),
    ("/.git/", ".git"),
    ("/cgi-bin/", "cgi-bin"),
];

/// OLS deny context block for a URI under `docroot`.
pub fn ols_deny_context(uri: &str, docroot: &str, subdir: &str) -> String {
    format!(
        "context {uri} {{\n\
           type                    NULL\n\
           location                {docroot}/{subdir}/\n\
           allowBrowse             0\n\
           accessControl  {{\n\
             deny                  *\n\
           }}\n\
         }}\n"
    )
}

/// All sensitive deny contexts (inserted before `context /`).
pub fn ols_sensitive_denies(docroot: &str) -> String {
    let mut out = String::new();
    for (uri, sub) in SENSITIVE_URI_CONTEXTS {
        out.push_str(&ols_deny_context(uri, docroot, sub));
    }
    out
}

/// Rewrite rules that forbid `/logs`, `/.git`, and `/cgi-bin` even without a matching file.
pub fn ols_sensitive_rewrite_rules() -> &'static str {
    "rewrite  {\n\
       enable                  1\n\
       rules                   <<<END_rules\n\
RewriteRule ^/(logs|cgi-bin|\\.git)(/.*)?$ - [F,L]\n\
END_rules\n\
     }\n"
}

/// True when the vhconf has operator/custom contexts CPN must not wipe
/// (API proxies, SPA routes, extra extprocessors, TLS blocks, etc.).
pub fn vhconf_should_preserve(prev: &str) -> bool {
    let trimmed = prev.trim();
    if trimmed.is_empty() {
        return false;
    }
    // CPN-managed thin templates are safe to replace with a newer secure template.
    let cpn_thin = trimmed.contains("CPN-managed vhconf")
        || (trimmed.contains("cpn-lsphp.sock")
            && !has_non_default_context(trimmed)
            && trimmed.matches("extprocessor").count() <= 1);
    if cpn_thin && !has_non_default_context(trimmed) {
        return false;
    }
    if has_non_default_context(trimmed) {
        return true;
    }
    if trimmed.contains("vhssl") || trimmed.contains("type                    proxy") {
        return true;
    }
    if trimmed.matches("extprocessor").count() > 1 {
        return true;
    }
    // Large migrated configs (classic panel imports, hand-tuned vhosts).
    trimmed.len() > 2_500
}

fn has_non_default_context(conf: &str) -> bool {
    for line in conf.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("context ") else {
            continue;
        };
        let name = rest.trim().trim_end_matches('{').trim();
        let known = matches!(
            name,
            "/" | "/logs/" | "/.git/" | "/cgi-bin/" | "/cgi-bin" | "/*.php" | "/*.php/"
        );
        if !known {
            return true;
        }
    }
    false
}

/// Byte range of a top-level `context {uri}` block (opening line through `}`).
fn find_context_block(conf: &str, uri: &str) -> Option<std::ops::Range<usize>> {
    let marker = format!("context {uri}");
    let mut search_from = 0usize;
    while let Some(rel) = conf[search_from..].find(&marker) {
        let start = search_from + rel;
        let line_start = conf[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        // Allow indentation; reject mid-token matches.
        if conf[line_start..start]
            .chars()
            .any(|c| !c.is_whitespace())
        {
            search_from = start + marker.len();
            continue;
        }
        let bytes = conf.as_bytes();
        let mut i = start;
        let mut depth = 0i32;
        let mut seen_open = false;
        while i < conf.len() {
            match bytes[i] {
                b'{' => {
                    depth += 1;
                    seen_open = true;
                }
                b'}' => {
                    depth -= 1;
                    if seen_open && depth == 0 {
                        let mut end = i + 1;
                        if conf[end..].starts_with('\n') {
                            end += 1;
                        }
                        return Some(start..end);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        return None;
    }
    None
}

fn context_block_denies_access(block: &str) -> bool {
    let deny_browse = block.lines().any(|line| {
        let t = line.trim();
        t.starts_with("allowBrowse") && t.split_whitespace().nth(1) == Some("0")
    });
    let deny_all = block.lines().any(|line| {
        let t = line.trim();
        t.starts_with("deny") && t.contains('*')
    });
    deny_browse || deny_all
}

/// Ensure sensitive deny contexts exist; insert before `context /` when missing.
///
/// If a matching context already exists but does not deny access, replace it
/// with the CPN deny block (defense in depth for weak `/logs/` contexts).
pub fn ensure_sensitive_denies_in_vhconf(conf: &str, docroot: &str) -> String {
    let mut out = conf.to_string();
    for (uri, sub) in SENSITIVE_URI_CONTEXTS {
        let block = ols_deny_context(uri, docroot, sub);
        if let Some(range) = find_context_block(&out, uri) {
            if context_block_denies_access(&out[range.clone()]) {
                continue;
            }
            out.replace_range(range, &block);
            continue;
        }
        if let Some(pos) = out.find("context / {").or_else(|| out.find("context /{")) {
            out.insert_str(pos, &block);
        } else {
            out.push_str(&block);
        }
    }
    out
}

/// Patch `errorlog` / `accessLog` path lines when present (preserve surrounding blocks).
pub fn patch_vhconf_log_paths(conf: &str, access_log: &str, error_log: &str) -> String {
    let mut out = String::with_capacity(conf.len() + 64);
    for line in conf.lines() {
        let trimmed = line.trim_start();
        let indent_len = line.len() - trimmed.len();
        let indent = &line[..indent_len];
        if (trimmed.starts_with("errorlog ") || trimmed.starts_with("errorLog "))
            && trimmed.contains('{')
        {
            out.push_str(indent);
            out.push_str("errorlog ");
            out.push_str(error_log);
            out.push_str(" {\n");
            continue;
        }
        if (trimmed.starts_with("accessLog ") || trimmed.starts_with("accesslog "))
            && trimmed.contains('{')
        {
            out.push_str(indent);
            out.push_str("accessLog ");
            out.push_str(access_log);
            out.push_str(" {\n");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    if conf.ends_with('\n') || conf.is_empty() {
        out
    } else {
        // Preserve no trailing newline if input lacked one.
        while out.ends_with('\n') {
            out.pop();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_include_logs_git_cgi() {
        let body = ols_sensitive_denies("/home/example.com/public_html");
        assert!(body.contains("context /logs/"));
        assert!(body.contains("context /.git/"));
        assert!(body.contains("context /cgi-bin/"));
        assert!(body.contains("allowBrowse             0"));
        assert!(body.contains("deny                  *"));
        assert!(ols_sensitive_rewrite_rules().contains("RewriteRule ^/(logs|cgi-bin"));
    }

    #[test]
    fn preserve_api_and_spa_contexts() {
        let custom = r#"
docRoot /home/example.com/app/
context /api/ {
  type                    proxy
  handler                 backend
}
context /beta {
  location                /home/example.com/app/beta/
  allowBrowse             1
}
context / {
  allowBrowse             1
  location                /home/example.com/app/
}
"#;
        assert!(vhconf_should_preserve(custom));
        assert!(!vhconf_should_preserve(""));
        let thin = "# CPN-managed vhconf\ncontext / {\n  allowBrowse 1\n}\n";
        assert!(!vhconf_should_preserve(thin));
    }

    #[test]
    fn inject_denies_without_wiping_custom() {
        let custom = "context /api/ {\n  type proxy\n}\ncontext / {\n  allowBrowse 1\n}\n";
        let out = ensure_sensitive_denies_in_vhconf(custom, "/home/ex/app");
        assert!(out.contains("context /api/"));
        assert!(out.contains("context /logs/"));
        let api = out.find("context /api/").unwrap();
        let logs = out.find("context /logs/").unwrap();
        let root = out.find("context / {").unwrap();
        assert!(logs < root);
        assert!(api < root || api > logs);
    }

    #[test]
    fn patch_log_paths_keeps_other_lines() {
        let conf = "errorlog /old/error.log {\n  logLevel ERROR\n}\naccessLog /old/access.log {\n  keepDays 7\n}\ncontext /api/ {\n}\n";
        let out = patch_vhconf_log_paths(conf, "/safe/access.log", "/safe/error.log");
        assert!(out.contains("errorlog /safe/error.log {"));
        assert!(out.contains("accessLog /safe/access.log {"));
        assert!(out.contains("context /api/"));
        assert!(out.contains("logLevel ERROR"));
    }

    #[test]
    fn replaces_weak_logs_context_with_deny() {
        let custom = r#"context /logs/ {
  type                    NULL
  location                /home/ex/app/logs/
  allowBrowse             1
}
context /api/ {
  type                    proxy
}
context / {
  allowBrowse             1
}
"#;
        let out = ensure_sensitive_denies_in_vhconf(custom, "/home/ex/app");
        assert!(out.contains("context /api/"));
        let logs = out.find("context /logs/").expect("logs context");
        let block_end = out[logs..].find('}').expect("logs block end");
        let logs_block = &out[logs..logs + block_end];
        assert!(logs_block.contains("allowBrowse             0"));
        assert!(logs_block.contains("deny                  *"));
        assert!(!logs_block.contains("allowBrowse             1"));
        // Existing deny is left alone.
        let already = r#"context /logs/ {
  type                    NULL
  location                /home/ex/app/logs/
  allowBrowse             0
  accessControl  {
    deny                  *
  }
}
context / {
  allowBrowse             1
}
"#;
        let kept = ensure_sensitive_denies_in_vhconf(already, "/home/ex/app");
        assert_eq!(kept.matches("context /logs/").count(), 1);
        assert!(kept.contains("allowBrowse             0"));
    }
}
