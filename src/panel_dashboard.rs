//! Dashboard landing HTML for the authenticated CPN Panel.

/// Snapshot of dashboard CPU / RAM / disk gauges (also used by live metrics API).
#[derive(Debug, Clone)]
pub struct HostGaugesSnapshot {
    pub cpu_percent: Option<u8>,
    pub cpu_detail: String,
    pub ram_percent: Option<u8>,
    pub ram_detail: String,
    pub disk_percent: Option<u8>,
    pub disk_detail: String,
}

pub fn host_gauges_snapshot() -> HostGaugesSnapshot {
    if !crate::panel_perf_cache::caches_bypassed() {
        static CACHE: std::sync::OnceLock<
            std::sync::Mutex<Option<(std::time::Instant, HostGaugesSnapshot)>>,
        > = std::sync::OnceLock::new();
        let slot = CACHE.get_or_init(|| std::sync::Mutex::new(None));
        if let Ok(guard) = slot.lock()
            && let Some((at, snap)) = guard.as_ref()
            && at.elapsed() < std::time::Duration::from_secs(20)
        {
            return snap.clone();
        }
        let snap = host_gauges_snapshot_live();
        if let Ok(mut guard) = slot.lock() {
            *guard = Some((std::time::Instant::now(), snap.clone()));
        }
        return snap;
    }
    host_gauges_snapshot_live()
}

fn host_gauges_snapshot_live() -> HostGaugesSnapshot {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let cpu = std::fs::read_to_string("/proc/stat").ok().and_then(|raw| {
        let values: Vec<u64> = raw
            .lines()
            .next()?
            .split_whitespace()
            .skip(1)
            .take(8)
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        let total: u64 = values.iter().sum();
        let idle = values.get(3)? + values.get(4)?;
        (total > 0).then(|| (100 * total.saturating_sub(idle) / total) as u8)
    });
    let memory = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|raw| {
            let value = |key: &str| {
                raw.lines().find_map(|line| {
                    line.strip_prefix(key)?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                })
            };
            let total = value("MemTotal:")?;
            let used = total.saturating_sub(value("MemAvailable:")?);
            (total > 0).then(|| {
                (
                    (used * 100 / total) as u8,
                    format!(
                        "{:.1}/{:.1} GB",
                        used as f64 / 1048576.0,
                        total as f64 / 1048576.0
                    ),
                )
            })
        });
    let disk = std::process::Command::new("df")
        .args(["-Pk", "/"])
        .env("LC_ALL", "C")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|out| {
            let raw = String::from_utf8(out.stdout).ok()?;
            let fields: Vec<_> = raw.lines().nth(1)?.split_whitespace().collect();
            let total = fields.get(1)?.parse::<f64>().ok()?;
            let used = fields.get(2)?.parse::<f64>().ok()?;
            let percent = fields
                .get(4)?
                .trim_end_matches('%')
                .parse::<u8>()
                .ok()?
                .min(100);
            Some((
                percent,
                format!("{:.0}/{:.0} GB", used / 1048576.0, total / 1048576.0),
            ))
        });
    let (ram_percent, ram_detail) = memory
        .map(|(v, d)| (Some(v), d))
        .unwrap_or((None, "Unavailable".into()));
    let (disk_percent, disk_detail) = disk
        .map(|(v, d)| (Some(v), d))
        .unwrap_or((None, "Unavailable".into()));
    HostGaugesSnapshot {
        cpu_percent: cpu,
        cpu_detail: format!("{cores} cores"),
        ram_percent,
        ram_detail,
        disk_percent,
        disk_detail,
    }
}

fn host_gauges() -> [(Option<u8>, String); 3] {
    let s = host_gauges_snapshot();
    [
        (s.cpu_percent, s.cpu_detail),
        (s.ram_percent, s.ram_detail),
        (s.disk_percent, s.disk_detail),
    ]
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Traffic-light stroke: green under 60%, orange 60-84%, red 85% and above.
pub(crate) fn gauge_stroke_for_usage(percent: u8) -> &'static str {
    if percent >= 85 {
        "#d92d20"
    } else if percent >= 60 {
        "#f79009"
    } else {
        "#12b76a"
    }
}

fn gauge_svg(value: u8) -> String {
    let radius = 42.0_f64;
    let circumference = 2.0 * std::f64::consts::PI * radius;
    let offset = circumference * (1.0 - f64::from(value) / 100.0);
    let stroke = gauge_stroke_for_usage(value);
    format!(
        r#"<svg viewBox="0 0 100 100" aria-hidden="true">
          <circle class="gauge-track" cx="50" cy="50" r="{radius}"></circle>
          <circle class="gauge-value" cx="50" cy="50" r="{radius}"
            stroke="{stroke}"
            stroke-dasharray="{circumference}" stroke-dashoffset="{offset}"></circle>
        </svg>"#
    )
}

pub fn panel_dashboard_html(username: &str, session_exp_unix: Option<u64>) -> String {
    let user = html_escape(username);
    let [
        (cpu_value, cpu_detail),
        (ram_value, ram_detail),
        (disk_value, disk_detail),
    ] = host_gauges();
    let label = |v: Option<u8>| v.map(|n| n.to_string()).unwrap_or_else(|| "n/a".into());
    let cpu_pct = label(cpu_value);
    let ram_pct = label(ram_value);
    let disk_pct = label(disk_value);
    let cpu = gauge_svg(cpu_value.unwrap_or(0));
    let ram = gauge_svg(ram_value.unwrap_or(0));
    let disk = gauge_svg(disk_value.unwrap_or(0));
    let cpu_tone = gauge_stroke_for_usage(cpu_value.unwrap_or(0));
    let ram_tone = gauge_stroke_for_usage(ram_value.unwrap_or(0));
    let disk_tone = gauge_stroke_for_usage(disk_value.unwrap_or(0));

    let db = crate::service_detect::detect_database();
    let db_label = crate::service_detect::database_health_label(&db);
    let web_label = crate::service_detect::detect_web_server_label();
    let mail_label = crate::service_detect::detect_mail_service_label();
    let health_heading =
        if db_label == "Running" && web_label == "Running" && mail_label == "Running" {
            "All services operational"
        } else if db_label == "Not detected"
            && web_label == "Not detected"
            && mail_label == "Not detected"
        {
            "No managed services detected yet"
        } else {
            "Service status (live detection)"
        };
    let status_class =
        |label: &str| -> &'static str { if label == "Running" { "ok" } else { "warn" } };

    let visible = crate::panel_dashboard_layout::load_dashboard_widgets(username);
    let hidden_ids = crate::panel_dashboard_layout::load_dashboard_hidden_widgets(username);
    let is_hidden = |id: &str| hidden_ids.iter().any(|h| h == id);

    let wrap = |id: &str, label: &str, inner: String| {
        crate::panel_dashboard_layout::wrap_dash_widget_visibility(
            id,
            label,
            &inner,
            is_hidden(id),
        )
    };

    let sites = wrap(
        "sites",
        "Sites",
        crate::panel_dashboard_tools::dashboard_sites_panel(),
    );
    let stats = wrap(
        "stats",
        "Statistics",
        crate::panel_dashboard_stats::dashboard_stats_html(username),
    );
    let minimalist = crate::panel_user_prefs::load_user_minimalist_mode(username);
    let poll_ms: u64 = if minimalist { 0 } else { 5000 };
    let gauges = wrap(
        "gauges",
        "Usage gauges",
        format!(
            r#"<p id="dash-metrics-status" class="muted" role="status" data-state="ok" style="margin:0 0 10px;font-size:13px;">Loading gauges…</p>
      <div class="resource-grid" data-live-metrics="1" data-metrics-poll="{poll_ms}">
        <article class="resource-card">
          <h2 title="Average CPU usage since boot">CPU Usage</h2>
          <div class="gauge" role="img" aria-label="CPU Usage: {cpu_pct}%">
            {cpu}
            <div class="gauge-copy"><strong style="color:{cpu_tone}">{cpu_pct}%</strong><span>{cpu_detail}</span></div>
          </div>
        </article>
        <article class="resource-card">
          <h2>RAM Usage</h2>
          <div class="gauge" role="img" aria-label="RAM Usage: {ram_pct}%">
            {ram}
            <div class="gauge-copy"><strong style="color:{ram_tone}">{ram_pct}%</strong><span>{ram_detail}</span></div>
          </div>
        </article>
        <article class="resource-card">
          <h2>Disk Usage</h2>
          <div class="gauge" role="img" aria-label="Disk Usage: {disk_pct}%">
            {disk}
            <div class="gauge-copy"><strong style="color:{disk_tone}">{disk_pct}%</strong><span>{disk_detail}</span></div>
          </div>
        </article>
      </div>
      {metrics_js}"#,
            poll_ms = poll_ms,
            cpu_pct = cpu_pct,
            ram_pct = ram_pct,
            disk_pct = disk_pct,
            cpu = cpu,
            ram = ram,
            disk = disk,
            cpu_tone = cpu_tone,
            ram_tone = ram_tone,
            disk_tone = disk_tone,
            metrics_js = crate::panel_dashboard_metrics::dashboard_metrics_script(poll_ms),
        ),
    );
    let tools = wrap(
        "tools",
        "Tools",
        crate::panel_dashboard_tools::dashboard_tool_groups(),
    );
    let health = wrap(
        "health",
        "System health",
        format!(
            r#"<div class="dashboard-lower-grid">
        <article class="status-card">
          <div class="status-card-heading">
            <div>
              <p class="eyebrow">SYSTEM HEALTH</p>
              <h2>{health_heading}</h2>
            </div>
          </div>
          <ul>
            <li><span>Web server</span><strong class="{web_cls}">{web}</strong></li>
            <li><span>MariaDB</span><strong class="{db_cls}">{db}</strong></li>
            <li><span>Mail service</span><strong class="{mail_cls}">{mail}</strong></li>
          </ul>
          <p class="muted" style="margin-top:14px;">Health uses the same live detection as the Databases and Email pages (no placeholder Running states).</p>
        </article>
      </div>"#,
            health_heading = html_escape(health_heading),
            web = html_escape(&web_label),
            db = html_escape(&db_label),
            mail = html_escape(&mail_label),
            web_cls = status_class(&web_label),
            db_cls = status_class(&db_label),
            mail_cls = status_class(&mail_label),
        ),
    );
    let activity = wrap(
        "activity",
        "Activity Board",
        crate::panel_dashboard_activity::activity_board_html(username),
    );
    let mut by_id = std::collections::HashMap::new();
    by_id.insert("sites", sites);
    by_id.insert("stats", stats);
    by_id.insert("gauges", gauges);
    by_id.insert("tools", tools);
    by_id.insert("health", health);
    by_id.insert("activity", activity);
    let mut stack_parts = Vec::new();
    for id in &visible {
        if let Some(html) = by_id.remove(id.as_str()) {
            stack_parts.push(html);
        }
    }
    // Hidden widgets stay in the DOM (tray) so Edit overview can Show them without a reload.
    for id in &hidden_ids {
        if let Some(html) = by_id.remove(id.as_str()) {
            stack_parts.push(html);
        }
    }
    let stack = stack_parts.join("\n");

    let main = format!(
        r#"
      <div class="dashboard-heading">
        <div>
          <h1>Dashboard</h1>
          <p>Signed in as {user}.</p>
        </div>
      </div>
      <div class="dash-layout" id="dash-layout">
      {toolbar}
      <div class="dash-layout-stack">
      {stack}
      </div>
      </div>
      <script>{layout_js}</script>"#,
        user = user,
        toolbar = crate::panel_dashboard_layout::dashboard_layout_toolbar(),
        stack = stack,
        layout_js = crate::panel_dashboard_layout::dashboard_layout_script(),
    );
    crate::panel_pages::panel_shell_exp(username, "dashboard", "Dashboard", &main, session_exp_unix)
}

/// Minimal dashboard when the blocking render exceeds the hub time budget (must stay fast:
/// the previous fallback re-ran the full render synchronously and could exceed proxy timeouts → blank page).
pub fn panel_dashboard_html_degraded(username: &str, session_exp_unix: Option<u64>) -> String {
    panel_dashboard_html_fast(username, session_exp_unix)
}

/// Auto-upgrade script for the quick dashboard: SPA-fetch `/dashboard` once host checks finish.
fn dashboard_degraded_upgrade_script() -> &'static str {
    r#"
(function(){
  var root=document.querySelector('[data-cpn-dash-degraded="1"]');
  if(!root) return;
  var tries=0;
  var maxTries=4;
  function runScripts(el){
    var scripts=[].slice.call(el.querySelectorAll('script'));
    scripts.forEach(function(old){
      var s=document.createElement('script');
      [].slice.call(old.attributes||[]).forEach(function(attr){ s.setAttribute(attr.name, attr.value); });
      s.text=old.textContent||'';
      if(old.parentNode) old.parentNode.replaceChild(s, old);
    });
  }
  function applyFull(html){
    var doc=new DOMParser().parseFromString(html,'text/html');
    if((html||'').indexOf('data-cpn-dash-degraded')>=0) return false;
    var nextMain=doc.querySelector('.panel-main');
    var main=document.querySelector('.panel-main');
    if(!nextMain||!main) return false;
    main.innerHTML=nextMain.innerHTML;
    runScripts(main);
    var nextNav=doc.querySelector('aside.sidebar nav');
    var curNav=document.querySelector('aside.sidebar nav');
    if(nextNav&&curNav) curNav.innerHTML=nextNav.innerHTML;
    if(doc.title) document.title=doc.title;
    try{ window.dispatchEvent(new CustomEvent('cpn:spa-navigated',{detail:{url:'/dashboard'}})); }catch(_e){}
    return true;
  }
  function tryUpgrade(){
    tries+=1;
    fetch('/dashboard',{
      credentials:'same-origin',
      headers:{'Accept':'text/html','X-CPN-SPA':'1'}
    }).then(function(res){
      if(res.status===401||(res.redirected&&String(res.url||'').indexOf('/login')>=0)){
        location.assign(res.url||'/login');
        return null;
      }
      if(!res.ok) throw new Error('HTTP '+res.status);
      return res.text();
    }).then(function(html){
      if(html==null) return;
      if(applyFull(html)) return;
      if(tries<maxTries) setTimeout(tryUpgrade, 1200 + tries*400);
    }).catch(function(){
      if(tries<maxTries) setTimeout(tryUpgrade, 1600 + tries*400);
    });
  }
  setTimeout(tryUpgrade, 900);
})();
"#
}

/// Fast dashboard shell: gauges from local `/proc` only, no service probes or Activity Board.
pub fn panel_dashboard_html_fast(username: &str, session_exp_unix: Option<u64>) -> String {
    let user = html_escape(username);
    let [
        (cpu_value, cpu_detail),
        (ram_value, ram_detail),
        (disk_value, disk_detail),
    ] = host_gauges();
    let label = |v: Option<u8>| v.map(|n| n.to_string()).unwrap_or_else(|| "n/a".into());
    let cpu_pct = label(cpu_value);
    let ram_pct = label(ram_value);
    let disk_pct = label(disk_value);
    let cpu = gauge_svg(cpu_value.unwrap_or(0));
    let ram = gauge_svg(ram_value.unwrap_or(0));
    let disk = gauge_svg(disk_value.unwrap_or(0));
    let main = format!(
        r#"
      <div data-cpn-dash-degraded="1">
      <p class="panel-notice warn" role="status" style="margin:0 0 16px;">Host checks were still running when this page was requested. This is a quick dashboard. Loading the full dashboard automatically… <a href="/dashboard" data-cpn-full-nav="1">Reload now</a> if it does not appear.</p>
      <div class="dashboard-heading">
        <div>
          <h1>Dashboard</h1>
          <p>Signed in as {user}.</p>
        </div>
      </div>
      <div class="resource-grid" data-live-metrics="0">
        <article class="resource-card">
          <h2>CPU Usage</h2>
          <div class="gauge" role="img" aria-label="CPU Usage: {cpu_pct}%">
            {cpu}
            <div class="gauge-copy"><strong>{cpu_pct}%</strong><span>{cpu_detail}</span></div>
          </div>
        </article>
        <article class="resource-card">
          <h2>RAM Usage</h2>
          <div class="gauge" role="img" aria-label="RAM Usage: {ram_pct}%">
            {ram}
            <div class="gauge-copy"><strong>{ram_pct}%</strong><span>{ram_detail}</span></div>
          </div>
        </article>
        <article class="resource-card">
          <h2>Disk Usage</h2>
          <div class="gauge" role="img" aria-label="Disk Usage: {disk_pct}%">
            {disk}
            <div class="gauge-copy"><strong>{disk_pct}%</strong><span>{disk_detail}</span></div>
          </div>
        </article>
      </div>
      <article class="section-card" style="margin-top:20px;">
        <p class="muted" style="margin:0;">Use the sidebar to open Server, Docker, or Websites while the full overview loads. You can also reload manually.</p>
      </article>
      </div>
      <script>{upgrade_js}</script>"#,
        user = user,
        cpu_pct = cpu_pct,
        ram_pct = ram_pct,
        disk_pct = disk_pct,
        cpu = cpu,
        ram = ram,
        disk = disk,
        cpu_detail = html_escape(&cpu_detail),
        ram_detail = html_escape(&ram_detail),
        disk_detail = html_escape(&disk_detail),
        upgrade_js = dashboard_degraded_upgrade_script(),
    );
    crate::panel_pages::panel_shell_exp(username, "dashboard", "Dashboard", &main, session_exp_unix)
}

#[cfg(test)]
mod tests {
    use super::{gauge_stroke_for_usage, panel_dashboard_html_degraded, panel_dashboard_html_fast};

    #[test]
    fn degraded_dashboard_is_fast_path() {
        let html = panel_dashboard_html_degraded("tester", None);
        assert!(html.contains("quick dashboard"));
        assert!(html.contains(r#"data-cpn-dash-degraded="1""#));
        assert!(html.contains("Loading the full dashboard automatically"));
        assert!(html.contains("X-CPN-SPA"));
        assert!(!html.contains("Activity Board"));
    }

    #[test]
    fn fast_dashboard_includes_shell() {
        let html = panel_dashboard_html_fast("tester", None);
        assert!(html.contains("panel-layout"));
        assert!(html.contains("CPU Usage"));
        assert!(html.contains("tryUpgrade"));
    }

    #[test]
    fn gauge_thresholds_green_orange_red() {
        assert_eq!(gauge_stroke_for_usage(0), "#12b76a");
        assert_eq!(gauge_stroke_for_usage(59), "#12b76a");
        assert_eq!(gauge_stroke_for_usage(60), "#f79009");
        assert_eq!(gauge_stroke_for_usage(84), "#f79009");
        assert_eq!(gauge_stroke_for_usage(85), "#d92d20");
        assert_eq!(gauge_stroke_for_usage(100), "#d92d20");
    }
}
