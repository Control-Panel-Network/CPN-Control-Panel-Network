//! Per-user dashboard overview widget order, hide/show, and edit-mode chrome.

use crate::panel_user_prefs::{UserUiPrefs, load_user_ui_prefs, save_user_ui_prefs};

pub const DEFAULT_DASH_WIDGETS: [&str; 6] =
    ["stats", "sites", "gauges", "tools", "health", "activity"];

pub fn is_known_widget(id: &str) -> bool {
    DEFAULT_DASH_WIDGETS.contains(&id)
}

pub fn widget_label(id: &str) -> &'static str {
    match id {
        "stats" => "Statistics",
        "sites" => "Sites",
        "gauges" => "Usage gauges",
        "tools" => "Tools",
        "health" => "System health",
        "activity" => "Activity Board",
        _ => "Widget",
    }
}

/// Dedupe known widget ids; does not auto-insert missing stock widgets.
pub fn normalize_widget_ids(ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in ids {
        let key = id.trim().to_ascii_lowercase();
        if is_known_widget(&key) && !out.iter().any(|x| x == &key) {
            out.push(key);
        }
    }
    out
}

/// Legacy helper: empty input expands to the full stock order (used by older callers/tests).
pub fn normalize_dash_widgets(ids: &[String]) -> Vec<String> {
    let out = normalize_widget_ids(ids);
    if out.is_empty() {
        return DEFAULT_DASH_WIDGETS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
    }
    out
}

fn layout_is_customized(prefs: &UserUiPrefs) -> bool {
    !prefs.dashboard_widgets.is_empty() || !prefs.dashboard_hidden_widgets.is_empty()
}

/// Visible widget ids in display order for this user.
pub fn load_dashboard_widgets(username: &str) -> Vec<String> {
    let prefs = load_user_ui_prefs(username);
    let hidden = normalize_widget_ids(&prefs.dashboard_hidden_widgets);
    if !layout_is_customized(&prefs) {
        return DEFAULT_DASH_WIDGETS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
    }
    let mut visible = normalize_widget_ids(&prefs.dashboard_widgets);
    visible.retain(|id| !hidden.iter().any(|h| h == id));
    // If the operator only stored hidden ids, keep remaining stock widgets visible.
    if visible.is_empty() && !hidden.is_empty() && prefs.dashboard_widgets.is_empty() {
        for def in DEFAULT_DASH_WIDGETS {
            if !hidden.iter().any(|h| h == def) {
                visible.push((*def).to_string());
            }
        }
    }
    visible
}

/// Hidden widget ids (stock widgets not currently visible), stable default order.
pub fn load_dashboard_hidden_widgets(username: &str) -> Vec<String> {
    let visible = load_dashboard_widgets(username);
    DEFAULT_DASH_WIDGETS
        .iter()
        .filter(|id| !visible.iter().any(|v| v == *id))
        .map(|id| (*id).to_string())
        .collect()
}

pub fn save_dashboard_layout(
    username: &str,
    widgets: &[String],
    activity_board_open: Option<bool>,
) -> Result<UserUiPrefs, String> {
    // Activity Board toggle posts `{ activity_board_open }` with an empty widgets list.
    // Do not treat that as "hide every section".
    if widgets.is_empty() {
        let mut prefs = load_user_ui_prefs(username);
        if let Some(open) = activity_board_open {
            prefs.activity_board_open = open;
            save_user_ui_prefs(username, &prefs)?;
        }
        return Ok(prefs);
    }
    save_dashboard_layout_with_hidden(username, widgets, None, activity_board_open)
}

pub fn save_dashboard_layout_with_hidden(
    username: &str,
    widgets: &[String],
    hidden: Option<&[String]>,
    activity_board_open: Option<bool>,
) -> Result<UserUiPrefs, String> {
    let mut prefs = load_user_ui_prefs(username);
    let visible = normalize_widget_ids(widgets);
    let hidden_ids = match hidden {
        Some(list) => {
            let mut h = normalize_widget_ids(list);
            h.retain(|id| !visible.iter().any(|v| v == id));
            h
        }
        None => DEFAULT_DASH_WIDGETS
            .iter()
            .filter(|id| !visible.iter().any(|v| v == *id))
            .map(|id| (*id).to_string())
            .collect(),
    };
    // Persist customization even when every section is hidden (visible empty + hidden full).
    prefs.dashboard_widgets = visible;
    prefs.dashboard_hidden_widgets = hidden_ids;
    if let Some(open) = activity_board_open {
        prefs.activity_board_open = open;
    }
    save_user_ui_prefs(username, &prefs)?;
    Ok(prefs)
}

pub fn restore_dashboard_layout(username: &str) -> Result<UserUiPrefs, String> {
    let mut prefs = load_user_ui_prefs(username);
    prefs.dashboard_widgets.clear();
    prefs.dashboard_hidden_widgets.clear();
    prefs.activity_board_open = false;
    save_user_ui_prefs(username, &prefs)?;
    Ok(prefs)
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn wrap_dash_widget(id: &str, label: &str, inner: &str) -> String {
    wrap_dash_widget_visibility(id, label, inner, false)
}

pub fn wrap_dash_widget_visibility(id: &str, label: &str, inner: &str, hidden: bool) -> String {
    let hidden_attr = if hidden {
        r#" data-dash-hidden="1" hidden"#
    } else {
        ""
    };
    format!(
        r#"<article class="dash-widget" data-dash-widget="{id}" aria-label="{label}"{hidden_attr}>
  <div class="dash-widget-chrome" hidden>
    <span class="dash-widget-handle" draggable="false" title="Drag to reorder">{label}</span>
    <button type="button" class="btn-secondary dash-widget-hide" data-dash-hide="{id}">Hide</button>
    <button type="button" class="btn-secondary dash-widget-show" data-dash-show="{id}">Show</button>
  </div>
  {inner}
</article>"#,
        id = html_escape(id),
        label = html_escape(label),
        inner = inner,
        hidden_attr = hidden_attr,
    )
}

pub fn dashboard_layout_toolbar() -> String {
    r#"<div class="dash-layout-toolbar" id="dash-layout-toolbar">
  <button type="button" class="btn-secondary" id="dash-layout-edit">Edit overview</button>
  <button type="button" class="btn-primary" id="dash-layout-save" disabled hidden>Save</button>
  <button type="button" class="btn-secondary" id="dash-layout-restore">Restore default</button>
  <p class="muted" id="dash-layout-status" aria-live="polite">Drag widgets on a wide screen, hide sections you do not need, then Save. Restore default resets order and visibility.</p>
</div>
<div class="dash-hidden-tray" id="dash-hidden-tray" hidden>
  <p class="muted" style="margin:0 0 8px;">Hidden sections (Show to put them back on the overview):</p>
  <div class="dash-hidden-stack" id="dash-hidden-stack"></div>
</div>"#
        .into()
}

pub fn dashboard_layout_styles() -> &'static str {
    r#"
.dash-layout { min-width:0; }
.dash-layout-toolbar {
  display:flex; flex-wrap:wrap; gap:8px; align-items:center;
  margin:0 0 14px;
}
.dash-layout-toolbar .muted { margin:0; flex:1 1 220px; font-size:12px; }
#dash-layout-save[hidden] { display:none !important; }
.dash-layout-stack { display:flex; flex-direction:column; gap:18px; min-width:0; }
.dash-widget { min-width:0; position:relative; }
.dash-widget[hidden] { display:none !important; }
.dash-layout[data-editing="1"] .dash-widget[data-dash-hidden="1"] {
  display:block !important;
  opacity:.72;
}
.dash-hidden-tray {
  margin:0 0 16px; padding:12px 14px; border:1px dashed var(--hairline);
  border-radius:12px; background:var(--surface-soft,#f8fafc);
}
.dash-hidden-tray[hidden] { display:none !important; }
.dash-layout[data-editing="1"] .dash-hidden-tray:not([data-empty="1"]) { display:block; }
.dash-hidden-stack { display:flex; flex-direction:column; gap:14px; min-width:0; }
.dash-widget-chrome {
  display:none; align-items:center; gap:8px; margin:0 0 8px; flex-wrap:wrap;
}
.dash-widget-chrome[hidden] { display:none !important; }
.dash-widget-handle {
  display:inline-flex; align-items:center; min-height:32px; padding:0 10px;
  border-radius:999px; border:1px dashed var(--hairline); font-size:12px; font-weight:700;
  cursor:grab; user-select:none; background:var(--surface-soft,#f8fafc); color:var(--ink);
}
.dash-widget-handle:active { cursor:grabbing; }
.dash-widget-hide, .dash-widget-show { min-height:32px; font-size:12px; }
.dash-widget[data-dash-hidden="1"] .dash-widget-hide { display:none !important; }
.dash-widget:not([data-dash-hidden="1"]) .dash-widget-show { display:none !important; }
.dash-layout[data-editing="1"] .dash-widget {
  outline:1px dashed var(--hairline); outline-offset:6px; border-radius:12px;
}
.dash-layout[data-editing="1"] .dash-widget-chrome { display:flex; }
.dash-widget.is-dragging { opacity:.55; }
.dash-widget.is-drop { outline-color:var(--blue,#2563eb); }
@media (max-width:719.98px) {
  .dash-widget-handle { cursor:default; }
}
"#
}

pub fn dashboard_layout_script() -> &'static str {
    r#"
(function(){
  var root=document.getElementById('dash-layout');
  if(!root) return;
  var stack=root.querySelector('.dash-layout-stack');
  var hiddenTray=document.getElementById('dash-hidden-tray');
  var hiddenStack=document.getElementById('dash-hidden-stack');
  var editBtn=document.getElementById('dash-layout-edit');
  var saveBtn=document.getElementById('dash-layout-save');
  var restoreBtn=document.getElementById('dash-layout-restore');
  var status=document.getElementById('dash-layout-status');
  var editing=false;
  var dirty=false;
  var dragEl=null;
  function allWidgets(){
    var list=[];
    if(stack) list=list.concat([].slice.call(stack.querySelectorAll('[data-dash-widget]')));
    if(hiddenStack) list=list.concat([].slice.call(hiddenStack.querySelectorAll('[data-dash-widget]')));
    return list;
  }
  function visibleWidgets(){
    if(!stack) return [];
    return [].slice.call(stack.querySelectorAll('[data-dash-widget]:not([data-dash-hidden="1"])'));
  }
  function order(){ return visibleWidgets().map(function(el){ return el.getAttribute('data-dash-widget'); }); }
  function hiddenOrder(){
    if(!hiddenStack) return [];
    return [].slice.call(hiddenStack.querySelectorAll('[data-dash-widget]')).map(function(el){
      return el.getAttribute('data-dash-widget');
    });
  }
  function setStatus(msg){ if(status) status.textContent=msg; }
  function syncHiddenTray(){
    if(!hiddenTray || !hiddenStack) return;
    var count=hiddenStack.querySelectorAll('[data-dash-widget]').length;
    hiddenTray.setAttribute('data-empty', count? '0':'1');
    hiddenTray.hidden=!editing || count===0;
  }
  function setEditing(on){
    editing=!!on;
    root.setAttribute('data-editing', editing?'1':'0');
    if(editBtn) editBtn.textContent=editing?'Done editing':'Edit overview';
    if(saveBtn){
      saveBtn.hidden=!editing;
      if(!editing) setDirty(false);
    }
    allWidgets().forEach(function(el){
      var chrome=el.querySelector('.dash-widget-chrome');
      if(chrome) chrome.hidden=!editing;
      var handle=el.querySelector('.dash-widget-handle');
      if(handle){
        var can=editing && el.getAttribute('data-dash-hidden')!=='1';
        handle.setAttribute('draggable', can?'true':'false');
        handle.draggable=!!can;
      }
    });
    syncHiddenTray();
  }
  function setDirty(on){
    dirty=!!on;
    if(saveBtn) saveBtn.disabled=!dirty;
  }
  function canDrag(){
    return editing && window.matchMedia && window.matchMedia('(pointer:fine)').matches && window.innerWidth>=720;
  }
  function post(url, body){
    return fetch(url,{
      method:'POST',
      credentials:'same-origin',
      headers:{'Content-Type':'application/json','Accept':'application/json'},
      body: JSON.stringify(body||{})
    }).then(function(res){
      return res.text().then(function(text){
        var data={};
        try{ data=text?JSON.parse(text):{}; }catch(e){ throw new Error('HTTP '+res.status); }
        if(!res.ok) throw new Error(data.error||('HTTP '+res.status));
        return data;
      });
    });
  }
  function hideWidget(el){
    if(!el || !hiddenStack || !stack) return;
    el.setAttribute('data-dash-hidden','1');
    el.hidden=true;
    hiddenStack.appendChild(el);
    var handle=el.querySelector('.dash-widget-handle');
    if(handle){ handle.setAttribute('draggable','false'); handle.draggable=false; }
    setDirty(true);
    setStatus('Section hidden. Click Save to keep this overview.');
    syncHiddenTray();
  }
  function showWidget(el){
    if(!el || !stack) return;
    el.removeAttribute('data-dash-hidden');
    el.hidden=false;
    stack.appendChild(el);
    var handle=el.querySelector('.dash-widget-handle');
    if(handle && editing){ handle.setAttribute('draggable','true'); handle.draggable=true; }
    setDirty(true);
    setStatus('Section restored to the overview. Click Save to keep this layout.');
    syncHiddenTray();
  }
  function bindWidget(el){
    var handle=el.querySelector('.dash-widget-handle');
    if(handle){
      handle.addEventListener('click', function(ev){
        if(!editing){ ev.preventDefault(); ev.stopPropagation(); }
      });
      handle.addEventListener('dragstart', function(ev){
        if(!canDrag() || el.getAttribute('data-dash-hidden')==='1'){ ev.preventDefault(); return; }
        dragEl=el;
        el.classList.add('is-dragging');
        try{ ev.dataTransfer.setData('text/plain', el.getAttribute('data-dash-widget')||''); ev.dataTransfer.effectAllowed='move'; }catch(e){}
      });
      handle.addEventListener('dragend', function(){
        if(dragEl) dragEl.classList.remove('is-dragging');
        visibleWidgets().forEach(function(w){ w.classList.remove('is-drop'); });
        dragEl=null;
      });
    }
    el.addEventListener('dragover', function(ev){
      if(!dragEl||dragEl===el || el.getAttribute('data-dash-hidden')==='1') return;
      ev.preventDefault();
      el.classList.add('is-drop');
    });
    el.addEventListener('dragleave', function(){ el.classList.remove('is-drop'); });
    el.addEventListener('drop', function(ev){
      ev.preventDefault();
      el.classList.remove('is-drop');
      if(!dragEl||dragEl===el || el.getAttribute('data-dash-hidden')==='1') return;
      var list=visibleWidgets();
      var from=list.indexOf(dragEl);
      var to=list.indexOf(el);
      if(from<0||to<0) return;
      if(from<to) stack.insertBefore(dragEl, el.nextSibling);
      else stack.insertBefore(dragEl, el);
      setDirty(true);
      setStatus('Layout changed. Click Save to keep this order.');
    });
    var hideBtn=el.querySelector('[data-dash-hide]');
    if(hideBtn){
      hideBtn.addEventListener('click', function(ev){
        ev.preventDefault();
        if(!editing) return;
        hideWidget(el);
      });
    }
    var showBtn=el.querySelector('[data-dash-show]');
    if(showBtn){
      showBtn.addEventListener('click', function(ev){
        ev.preventDefault();
        if(!editing) return;
        showWidget(el);
      });
    }
  }
  allWidgets().forEach(bindWidget);
  // Move server-rendered hidden widgets into the tray.
  if(stack && hiddenStack){
    [].slice.call(stack.querySelectorAll('[data-dash-widget][data-dash-hidden="1"]')).forEach(function(el){
      hiddenStack.appendChild(el);
    });
  }
  if(editBtn){
    editBtn.addEventListener('click', function(){ setEditing(!editing); });
  }
  if(saveBtn){
    saveBtn.addEventListener('click', function(){
      setStatus('Saving...');
      post('/api/panel/dashboard-layout', { widgets: order(), hidden: hiddenOrder() }).then(function(){
        setDirty(false);
        setStatus('Overview layout saved.');
      }).catch(function(err){
        setStatus(err.message||String(err));
      });
    });
  }
  if(restoreBtn){
    restoreBtn.addEventListener('click', function(){
      if(!window.confirm('Restore the default dashboard overview layout? This resets widget order, shows every section, and collapses the Activity Board.')) return;
      setStatus('Restoring...');
      post('/api/panel/dashboard-layout/restore', {}).then(function(){
        window.location.reload();
      }).catch(function(err){
        setStatus(err.message||String(err));
      });
    });
  }
  setEditing(false);
  setDirty(false);
  syncHiddenTray();
})();
"#
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::with_test_data_dir;

    #[test]
    fn normalize_fills_empty_and_drops_unknown() {
        let got = normalize_dash_widgets(&[
            "activity".into(),
            "nope".into(),
            "Activity".into(),
            "gauges".into(),
        ]);
        assert_eq!(got.iter().filter(|id| *id == "activity").count(), 1);
        assert_eq!(got.iter().filter(|id| *id == "gauges").count(), 1);
        assert!(!got.iter().any(|id| id == "nope"));
        assert_eq!(got[0], "activity");
        let stock = normalize_dash_widgets(&[]);
        assert_eq!(stock.len(), DEFAULT_DASH_WIDGETS.len());
        assert_eq!(stock[0], "stats");
    }

    #[test]
    fn layout_persists_hides_and_restores() {
        with_test_data_dir(|| {
            save_dashboard_layout_with_hidden(
                "Admin",
                &["health".into(), "activity".into()],
                Some(&["stats".into(), "sites".into(), "gauges".into(), "tools".into()]),
                Some(true),
            )
            .unwrap();
            let prefs = load_user_ui_prefs("Admin");
            assert!(prefs.dashboard_widgets.contains(&"health".to_string()));
            assert!(!prefs.dashboard_widgets.contains(&"stats".to_string()));
            assert!(prefs.dashboard_hidden_widgets.contains(&"stats".to_string()));
            assert!(prefs.activity_board_open);
            let visible = load_dashboard_widgets("Admin");
            assert_eq!(visible, vec!["health".to_string(), "activity".to_string()]);
            let hidden = load_dashboard_hidden_widgets("Admin");
            assert!(hidden.contains(&"stats".to_string()));
            assert!(!hidden.contains(&"health".to_string()));
            restore_dashboard_layout("Admin").unwrap();
            let prefs = load_user_ui_prefs("Admin");
            assert!(prefs.dashboard_widgets.is_empty());
            assert!(prefs.dashboard_hidden_widgets.is_empty());
            assert!(!prefs.activity_board_open);
            assert_eq!(load_dashboard_widgets("Admin")[0], "stats");
            assert!(load_dashboard_hidden_widgets("Admin").is_empty());
        });
    }

    #[test]
    fn hide_only_prefs_keep_remaining_visible() {
        with_test_data_dir(|| {
            save_dashboard_layout_with_hidden(
                "Admin",
                &[],
                Some(&["activity".into()]),
                None,
            )
            .unwrap();
            let visible = load_dashboard_widgets("Admin");
            assert!(!visible.iter().any(|id| id == "activity"));
            assert!(visible.contains(&"stats".to_string()));
            assert_eq!(load_dashboard_hidden_widgets("Admin"), vec!["activity".to_string()]);
        });
    }

    #[test]
    fn widget_chrome_hidden_until_edit_overview() {
        let toolbar = dashboard_layout_toolbar();
        assert!(
            toolbar.contains(r#"id="dash-layout-save" disabled hidden"#),
            "Save must stay hidden until Edit overview: {toolbar}"
        );
        assert!(
            toolbar.contains("dash-hidden-tray"),
            "Edit overview needs a hidden-sections tray: {toolbar}"
        );
        let html = wrap_dash_widget("stats", "Statistics", "<p>inner</p>");
        assert!(
            html.contains(r#"class="dash-widget-chrome" hidden"#),
            "chrome must start hidden: {html}"
        );
        assert!(
            html.contains(r#"draggable="false""#),
            "handles must not be draggable until Edit overview: {html}"
        );
        assert!(
            html.contains(r#"data-dash-hide="stats""#),
            "Hide control required: {html}"
        );
        assert!(
            html.contains(r#"data-dash-show="stats""#),
            "Show control required: {html}"
        );
        let hidden = wrap_dash_widget_visibility("tools", "Tools", "<p>x</p>", true);
        assert!(
            hidden.contains(r#"data-dash-hidden="1""#),
            "hidden widgets must be marked: {hidden}"
        );
        let css = dashboard_layout_styles();
        assert!(
            css.contains(".dash-widget-chrome[hidden]"),
            "CSS must honor the hidden attribute: {css}"
        );
        assert!(
            css.contains("display:none !important"),
            "hidden chrome must win over display:flex: {css}"
        );
        let js = dashboard_layout_script();
        assert!(
            js.contains("handle.draggable=!!can") || js.contains("handle.draggable=!!editing"),
            "Edit overview must toggle handle.draggable: {js}"
        );
        assert!(
            js.contains("saveBtn.hidden=!editing"),
            "Edit overview must toggle Save visibility: {js}"
        );
        assert!(js.contains("Edit overview"));
        assert!(js.contains("dash-layout-save"));
        assert!(js.contains("dash-layout-restore"));
        assert!(js.contains("hidden: hiddenOrder()"));
        assert!(js.contains("hideWidget"));
        assert!(js.contains("showWidget"));
        assert!(!html.to_ascii_lowercase().contains("cyberpanel"));
        assert!(!css.to_ascii_lowercase().contains("cyberpanel"));
        assert!(!js.to_ascii_lowercase().contains("cyberpanel"));
    }
}
