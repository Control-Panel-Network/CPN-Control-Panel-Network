#!/usr/bin/env bash
# Live/lab helper: verify or re-apply Tachyon messageView.attachment slot heal.
# Safe to run repeatedly. Does not print secrets.
set -euo pipefail

DOCROOT="${TACHYON_DOCROOT:-/opt/cpn-webmail/tachyon}"
BACKUP_ROOT="/home/backup/cpn-tachyon-attachment-slot"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

log() { printf '%s\n' "$*"; }
die() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

[[ -d "${DOCROOT}" ]] || die "Tachyon docroot missing: ${DOCROOT}"

mapfile -t FILES < <(find "${DOCROOT}" -type f -name 'MailMessageView.html' 2>/dev/null | sort)
[[ "${#FILES[@]}" -gt 0 ]] || die "No MailMessageView.html under ${DOCROOT}"

SLOT="pluginSlot('messageView.attachment')"
patched=0
present=0

for f in "${FILES[@]}"; do
  if grep -Fq "${SLOT}" "${f}"; then
    log "OK already: ${f}"
    present=$((present + 1))
    continue
  fi
  mkdir -p "${BACKUP_ROOT}/${STAMP}"
  base="$(basename "$(dirname "$(dirname "$(dirname "${f}")")")")"
  cp -a "${f}" "${BACKUP_ROOT}/${STAMP}/${base}-MailMessageView.html"
  python3 - "${f}" <<'PY'
import sys
from pathlib import Path
path = Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
slot = (
    "\t\t\t\t\t\t\t\t\t<!-- ko foreach: $root.pluginSlot('messageView.attachment') -->\n"
    "\t\t\t\t\t\t\t\t\t<!-- ko template: { name: template, data: { attachment: $parent, model: data } } --><!-- /ko -->\n"
    "\t\t\t\t\t\t\t\t\t<!-- /ko -->\n"
)
marker1 = (
    "\t\t\t\t\t\t\t\t\t</div>\n"
    "\t\t\t\t\t\t\t\t\t<div class=\"attachmentCalendar icon-calendar-arrow-down\""
)
repl1 = (
    "\t\t\t\t\t\t\t\t\t</div>\n"
    + slot
    + "\t\t\t\t\t\t\t\t\t<div class=\"attachmentCalendar icon-calendar-arrow-down\""
)
marker2 = (
    "\t\t\t\t\t\t\t\t\t<span class=\"attachmentName\" data-bind=\"text: fileName\"></span>\n"
    "\t\t\t\t\t\t\t\t\t<i class=\"attachmentCalendar icon-calendar-arrow-down\""
)
repl2 = (
    "\t\t\t\t\t\t\t\t\t<span class=\"attachmentName\" data-bind=\"text: fileName\"></span>\n"
    + slot
    + "\t\t\t\t\t\t\t\t\t<i class=\"attachmentCalendar icon-calendar-arrow-down\""
)
if marker1 not in text or marker2 not in text:
    sys.exit("markers_not_found")
text = text.replace(marker1, repl1, 1).replace(marker2, repl2, 1)
if "messageView.attachment" not in text:
    sys.exit("slot_missing_after_patch")
path.write_text(text, encoding="utf-8")
print("patched", path)
PY
  patched=$((patched + 1))
  log "PATCHED: ${f} (backup under ${BACKUP_ROOT}/${STAMP}/)"
done

log "summary: patched=${patched} already_present=${present}"
if ! grep -RFq "${SLOT}" "${DOCROOT}" --include='MailMessageView.html'; then
  die "slot still missing after heal"
fi
log "PASS: messageView.attachment present"
exit 0
