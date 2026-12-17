#!/bin/bash
set -u
echo "HOST_ROLE=$1"
echo "VERSION=$(cpn version 2>&1 | head -1)"
echo "BIN_MTIME=$(stat -c %y /usr/bin/cpn-installer 2>/dev/null)"
echo "MAIL_UI=$(strings /usr/bin/cpn-installer 2>/dev/null | grep -c 'name=\"mail_support\"' || true)"
echo "MAIL_DNS=$(strings /usr/bin/cpn-installer 2>/dev/null | grep -c 'name=\"mail_dns_mode\"' || true)"
echo "ROUTE=$(strings /usr/bin/cpn-installer 2>/dev/null | grep -c '/websites/mail-support' || true)"
echo "AUDIT=$(strings /usr/bin/cpn-installer 2>/dev/null | grep -c website.mail_support || true)"
UP=$(pgrep -c -f 'cpn-installer --upgrade' || true)
CG=$(pgrep -c -f 'cargo build --release' || true)
echo "UP=$UP CARGO=$CG"
if grep -l 'Updated to stable commit @ d1465bc' /home/backup/cpn-tip-logs*.log >/dev/null 2>&1; then
  echo "TIP_LOG=d1465bc"
  grep 'Updated to stable commit @ d1465bc' /home/backup/cpn-tip-logs*.log | tail -1
else
  echo "TIP_LOG=missing_d1465bc"
  grep 'Updated to stable commit' /home/backup/cpn-tip-logs*.log 2>/dev/null | tail -2 || true
fi
python3 - <<'PY'
import json, glob, os
files = glob.glob("/var/lib/cpn/sites/*")
print("SITE_FILES=%d" % len(files))
ms = md = off = on = 0
for f in files:
    try:
        d = json.load(open(f))
    except Exception:
        continue
    if not isinstance(d, dict):
        continue
    if "mail_support" in d:
        ms += 1
        if d.get("mail_support") is False:
            off += 1
        elif d.get("mail_support") is True:
            on += 1
    if "mail_dns_mode" in d:
        md += 1
print("MAIL_SUPPORT_FIELD=%d MAIL_DNS_MODE=%d MAIL_ON=%d MAIL_OFF=%d" % (ms, md, on, off))
PY
