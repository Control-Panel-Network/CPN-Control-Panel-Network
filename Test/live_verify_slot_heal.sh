#!/usr/bin/env bash
# Live verify: wipe messageView.attachment, re-apply heal helper, confirm restore.
set -euo pipefail
TPL=/opt/cpn-webmail/tachyon/tachyon/v/4.8.0/app/templates/Views/User/MailMessageView.html
BAK=/home/backup/MailMessageView.html.pre-vt-slot-20261210
STAMP=$(date -u +%Y%m%dT%H%M%SZ)
SAFE=/home/backup/cpn-tachyon-attachment-slot/live-verify-$STAMP

[[ -f "$TPL" ]] || { echo "missing template"; exit 1; }
[[ -f "$BAK" ]] || { echo "missing pre-slot backup"; exit 1; }
[[ -f /tmp/tachyon_attachment_slot_heal.sh ]] || { echo "missing heal helper"; exit 1; }

mkdir -p "$SAFE"
cp -a "$TPL" "$SAFE/MailMessageView.html.before-sim"
echo "before sim slot count: $(grep -c "messageView.attachment" "$TPL" || true)"

# Simulate package/tip wipe of the one-off patch
cp -a "$BAK" "$TPL"
echo "after wipe slot count: $(grep -c "messageView.attachment" "$TPL" || true)"

chmod +x /tmp/tachyon_attachment_slot_heal.sh
bash /tmp/tachyon_attachment_slot_heal.sh
echo "after heal slot count: $(grep -c "messageView.attachment" "$TPL" || true)"

# Idempotent second run
bash /tmp/tachyon_attachment_slot_heal.sh

test -f /var/lib/cpn-webmail/tachyon/_data_/_default_/plugins/virustotal/templates/VirusTotalAttachment.html
grep -n "messageView.attachment" "$TPL" | head -10
echo "safety backup: $SAFE"
echo LIVE_VERIFY_PASS
