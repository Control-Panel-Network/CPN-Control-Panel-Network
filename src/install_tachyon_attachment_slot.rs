//! Ensure Tachyon `MailMessageView.html` exposes `messageView.attachment`.
//!
//! Upstream Tachyon 4.8.0 core templates may omit this Knockout plugin slot. VirusTotal
//! 1.0.2+ registers `rl.addToSlot('messageView.attachment', ...)`, so Check/Submit links
//! stay invisible until the slot markup exists. CPN re-applies the slot on Tachyon
//! install, webmail heal, tip-upgrade, and post-version activate so package upgrades that
//! replace the template cannot wipe a one-off host patch.
//!
//! Safe when VirusTotal is not installed: an empty plugin slot renders nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DOCROOT: &str = "/opt/cpn-webmail/tachyon";
const BACKUP_ROOT: &str = "/home/backup/cpn-tachyon-attachment-slot";
const SLOT_NEEDLE: &str = "pluginSlot('messageView.attachment')";
const SLOT_NEEDLE_DQ: &str = "pluginSlot(\"messageView.attachment\")";

/// Knockout slot markup (matches the live NewsTargeted / upstream-compatible shape).
const ATTACHMENT_SLOT: &str = "\
\t\t\t\t\t\t\t\t\t<!-- ko foreach: $root.pluginSlot('messageView.attachment') -->
\t\t\t\t\t\t\t\t\t<!-- ko template: { name: template, data: { attachment: $parent, model: data } } --><!-- /ko -->
\t\t\t\t\t\t\t\t\t<!-- /ko -->
";

/// Soft no-op when Tachyon is absent. Idempotent: skips templates that already expose the slot.
pub fn ensure_tachyon_messageview_attachment_slot() -> Result<String, String> {
    if !Path::new(DOCROOT).is_dir() {
        return Ok("skipped: Tachyon not installed".into());
    }
    let paths = find_mail_message_view_templates(Path::new(DOCROOT));
    if paths.is_empty() {
        return Ok("skipped: MailMessageView.html not found".into());
    }
    let mut patched = 0usize;
    let mut already = 0usize;
    let mut errors = Vec::new();
    for path in paths {
        match ensure_slot_in_file(&path) {
            Ok(SlotHeal::AlreadyPresent) => already += 1,
            Ok(SlotHeal::Patched) => patched += 1,
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }
    if !errors.is_empty() {
        return Err(format!(
            "Tachyon messageView.attachment heal failed ({patched} patched, {already} ok): {}",
            errors.join("; ")
        ));
    }
    Ok(format!(
        "Tachyon messageView.attachment: patched {patched}, already present {already}"
    ))
}

#[derive(Debug, PartialEq, Eq)]
enum SlotHeal {
    AlreadyPresent,
    Patched,
}

fn ensure_slot_in_file(path: &Path) -> Result<SlotHeal, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("read: {e}"))?;
    if html_has_attachment_slot(&raw) {
        return Ok(SlotHeal::AlreadyPresent);
    }
    let Some(updated) = insert_attachment_slots(&raw) else {
        return Err(
            "MailMessageView.html missing attachment markers; cannot insert messageView.attachment"
                .into(),
        );
    };
    if updated == raw {
        return Ok(SlotHeal::AlreadyPresent);
    }
    backup_template_before_edit(path, &raw)?;
    fs::write(path, updated).map_err(|e| format!("write: {e}"))?;
    Ok(SlotHeal::Patched)
}

/// True when the template already declares the attachment plugin slot.
pub fn html_has_attachment_slot(html: &str) -> bool {
    html.contains(SLOT_NEEDLE) || html.contains(SLOT_NEEDLE_DQ)
}

/// Insert both detailed-list and simple-list `messageView.attachment` slots when missing.
///
/// Returns `None` when required markers are absent (do not write a partial template).
pub fn insert_attachment_slots(html: &str) -> Option<String> {
    if html_has_attachment_slot(html) {
        return Some(html.to_string());
    }

    // Detailed attachment row: after attachmentNameParent closes, before calendar control.
    let marker_detailed = "\
\t\t\t\t\t\t\t\t\t</div>
\t\t\t\t\t\t\t\t\t<div class=\"attachmentCalendar icon-calendar-arrow-down\"";
    let replace_detailed = format!(
        "\t\t\t\t\t\t\t\t\t</div>\n{ATTACHMENT_SLOT}\t\t\t\t\t\t\t\t\t<div class=\"attachmentCalendar icon-calendar-arrow-down\""
    );

    // Simple attachment row: after file name span, before calendar icon.
    let marker_simple = "\
\t\t\t\t\t\t\t\t\t<span class=\"attachmentName\" data-bind=\"text: fileName\"></span>
\t\t\t\t\t\t\t\t\t<i class=\"attachmentCalendar icon-calendar-arrow-down\"";
    let replace_simple = format!(
        "\t\t\t\t\t\t\t\t\t<span class=\"attachmentName\" data-bind=\"text: fileName\"></span>\n{ATTACHMENT_SLOT}\t\t\t\t\t\t\t\t\t<i class=\"attachmentCalendar icon-calendar-arrow-down\""
    );

    if !html.contains(marker_detailed) || !html.contains(marker_simple) {
        // Fall back to whitespace-tolerant markers used by some Tachyon builds.
        return insert_attachment_slots_relaxed(html);
    }

    let mut out = html.replacen(marker_detailed, &replace_detailed, 1);
    out = out.replacen(marker_simple, &replace_simple, 1);
    if !html_has_attachment_slot(&out) {
        return None;
    }
    // Both insertion sites should be present after a full patch.
    if out.matches(SLOT_NEEDLE).count() < 2 {
        return None;
    }
    Some(out)
}

/// Whitespace-tolerant insert: place the slot immediately before each attachment calendar
/// control that follows an attachment name block and still lacks a preceding slot.
fn insert_attachment_slots_relaxed(html: &str) -> Option<String> {
    let calendar_div = "<div class=\"attachmentCalendar icon-calendar-arrow-down\"";
    let calendar_i = "<i class=\"attachmentCalendar icon-calendar-arrow-down\"";
    let mut out = html.to_string();
    let mut inserted = 0usize;

    if let Some(pos) = find_insert_before_calendar(&out, calendar_div) {
        out.insert_str(pos, ATTACHMENT_SLOT);
        inserted += 1;
    }
    if let Some(pos) = find_insert_before_calendar(&out, calendar_i) {
        out.insert_str(pos, ATTACHMENT_SLOT);
        inserted += 1;
    }
    if inserted == 0 || !html_has_attachment_slot(&out) {
        return None;
    }
    Some(out)
}

fn find_insert_before_calendar(html: &str, calendar_tag: &str) -> Option<usize> {
    let mut search_from = 0usize;
    while let Some(rel) = html[search_from..].find(calendar_tag) {
        let pos = search_from + rel;
        let before = &html[..pos];
        // Prefer sites that sit after an attachment name marker and are not already slotted.
        let recent = if before.len() > 400 {
            &before[before.len() - 400..]
        } else {
            before
        };
        let has_name = recent.contains("attachmentName") || recent.contains("attachmentNameParent");
        let already_slotted = recent.contains(SLOT_NEEDLE) || recent.contains(SLOT_NEEDLE_DQ);
        if has_name && !already_slotted {
            // Align to start of the line (keep indentation of the calendar tag).
            let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
            return Some(line_start);
        }
        search_from = pos + calendar_tag.len();
    }
    None
}

fn find_mail_message_view_templates(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_for_mail_message_view(root, &mut out, 0);
    out.sort();
    out.dedup();
    out
}

fn walk_for_mail_message_view(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_for_mail_message_view(&path, out, depth + 1);
            continue;
        }
        if path.file_name().and_then(|n| n.to_str()) != Some("MailMessageView.html") {
            continue;
        }
        // Prefer the User views template used by the message pane.
        let s = path.to_string_lossy();
        if s.contains("Views/User") || s.contains("Views\\User") || s.contains("templates") {
            out.push(path);
        }
    }
}

fn backup_template_before_edit(path: &Path, raw: &str) -> Result<(), String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest_dir = Path::new(BACKUP_ROOT).join(stamp.to_string());
    fs::create_dir_all(&dest_dir).map_err(|e| format!("backup dir: {e}"))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("MailMessageView.html");
    // Disambiguate multiple version trees with a short path hash suffix.
    let tag = path
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("tachyon");
    let dest = dest_dir.join(format!("{tag}-{name}"));
    if dest.is_file() {
        return Ok(());
    }
    fs::write(&dest, raw).map_err(|e| format!("backup write: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_DETAILED: &str = r#"							<ul class="attachmentList" data-bind="foreach: listAttachments">
								<li class="attachmentItem">
									<div class="attachmentNameParent">
										<div class="attachmentName" data-bind="text: fileName"></div>
										<div class="attachmentSize">
											<span data-bind="text: friendlySize()"></span>
										</div>
									</div>
									<div class="attachmentCalendar icon-calendar-arrow-down"
										data-bind="visible: $parent.capaCalendar"></div>
									<div class="checkboxAttachment"></div>
								</li>
							</ul>
"#;

    const FIXTURE_SIMPLE: &str = r#"							<ul class="attachmentListSimple" data-bind="foreach: listAttachments">
								<li class="attachmentItem">
									<span class="attachmentName" data-bind="text: fileName"></span>
									<i class="attachmentCalendar icon-calendar-arrow-down"
										data-bind="visible: $parent.capaCalendar"></i>
									<i class="checkboxAttachment"></i>
								</li>
							</ul>
"#;

    fn tabbed_detailed() -> String {
        // Exact indentation used by Tachyon 4.8.0 MailMessageView.html
        "\t\t\t\t\t\t\t\t\t</div>\n\
\t\t\t\t\t\t\t\t\t<div class=\"attachmentCalendar icon-calendar-arrow-down\"\n\
\t\t\t\t\t\t\t\t\t\tdata-i18n=\"[title]CALENDAR/BUTTON_ADD_TO_CALENDAR\"\n\
\t\t\t\t\t\t\t\t\t\tdata-bind=\"visible: $parent.capaCalendar && isCalendar() && download,\n\
\t\t\t\t\t\t\t\t\t\t\tclick: () => $parent.addToCalendar($data)\"></div>\n\
\t\t\t\t\t\t\t\t\t<div class=\"checkboxAttachment\"\n"
            .to_string()
    }

    fn tabbed_simple() -> String {
        "\t\t\t\t\t\t\t\t\t<span class=\"attachmentName\" data-bind=\"text: fileName\"></span>\n\
\t\t\t\t\t\t\t\t\t<i class=\"attachmentCalendar icon-calendar-arrow-down\"\n\
\t\t\t\t\t\t\t\t\t\tdata-i18n=\"[title]CALENDAR/BUTTON_ADD_TO_CALENDAR\"\n\
\t\t\t\t\t\t\t\t\t\tdata-bind=\"visible: $parent.capaCalendar && isCalendar() && download,\n\
\t\t\t\t\t\t\t\t\t\t\tclick: () => $parent.addToCalendar($data)\"></i>\n"
            .to_string()
    }

    #[test]
    fn detects_existing_slot() {
        assert!(html_has_attachment_slot(
            "<!-- ko foreach: $root.pluginSlot('messageView.attachment') -->"
        ));
        assert!(!html_has_attachment_slot("pluginSlot('messageView.beforeBody')"));
    }

    #[test]
    fn patches_exact_tachyon_markers() {
        let html = format!(
            "header\n{}{}footer\n",
            tabbed_detailed(),
            tabbed_simple()
        );
        let out = insert_attachment_slots(&html).expect("patch");
        assert_eq!(out.matches(SLOT_NEEDLE).count(), 2);
        assert!(out.contains("attachment: $parent"));
        // Idempotent.
        let again = insert_attachment_slots(&out).expect("idempotent");
        assert_eq!(again, out);
    }

    #[test]
    fn patches_relaxed_whitespace_fixture() {
        let html = format!("{FIXTURE_DETAILED}{FIXTURE_SIMPLE}");
        assert!(!html_has_attachment_slot(&html));
        let out = insert_attachment_slots(&html).expect("relaxed patch");
        assert!(html_has_attachment_slot(&out));
        assert!(out.contains("VirusTotal") == false);
        assert!(out.contains("pluginSlot('messageView.attachment')"));
    }

    #[test]
    fn returns_none_when_markers_missing() {
        let html = "<div>no attachments here</div>";
        assert!(insert_attachment_slots(html).is_none());
    }

    #[test]
    fn already_present_returns_same() {
        let with =
            "x\n<!-- ko foreach: $root.pluginSlot('messageView.attachment') -->\ny\n".to_string();
        let out = insert_attachment_slots(&with).expect("present");
        assert_eq!(out, with);
    }
}
