#!/usr/bin/env bash
# PR #878 lab verification: renewal webroot heal (run as root on lab Contabo).
set -euo pipefail

REPORT="${1:-/var/tmp/pr878-lab-verify.txt}"
DOMAIN="${PR878_DOMAIN:-vmi2387806.contaboserver.net}"
CERT_NAME="${PR878_CERT_NAME:-${DOMAIN}}"
RENEWAL="/etc/letsencrypt/renewal/${CERT_NAME}.conf"
if [[ -n "${PR878_DOCROOT:-}" ]]; then
  DOCROOT="${PR878_DOCROOT}"
elif grep -qE "[[:space:]]map[[:space:]]+CPNPanel[[:space:]]+${DOMAIN}" /usr/local/lsws/conf/httpd_config.conf 2>/dev/null; then
  DOCROOT="/var/lib/cpn/acme-webroot"
else
  DOCROOT="/home/${DOMAIN}/public_html"
fi

log() {
  echo "[$(date -Is)] $*" | tee -a "${REPORT}"
}

: >"${REPORT}"
log "=== PR878 renewal webroot heal verify domain=${DOMAIN} ==="
log "cpn: $(cpn --version 2>/dev/null | head -1)"

if [[ ! -f "${RENEWAL}" ]]; then
  log "FAIL missing renewal conf ${RENEWAL}"
  exit 2
fi

STAMP="$(date +%Y%m%d-%H%M%S)"
cp -a "${RENEWAL}" "${RENEWAL}.pr878-pre-${STAMP}"
log "seed legacy Example/html webroot in renewal conf (backup ${RENEWAL}.pr878-pre-${STAMP})"
perl -0777 -i -pe '
  s{webroot_path\s*=\s*[^,\n]+}{webroot_path = /usr/local/lsws/Example/html}g;
  s{(\[\[webroot_map\]\]\n(?:[^\[][^\n]*\n)*)}{
    my $b=$1;
    $b =~ s{=\s*[^\n]+}{\= /usr/local/lsws/Example/html}g;
    $b
  }ge;
' "${RENEWAL}"

BEFORE=$(grep -E 'webroot_path|webroot_map|Example/html|public_html' "${RENEWAL}" || true)
log "renewal conf before site ready:"
printf '%s\n' "${BEFORE}" >>"${REPORT}"
if ! grep -q 'Example/html' "${RENEWAL}"; then
  log "FAIL could not seed Example/html in renewal conf"
  exit 3
fi

set +e
READY_OUT=$(cpn site ready --domain "${DOMAIN}" 2>&1)
READY_RC=$?
set -e
log "cpn site ready --domain ${DOMAIN} rc=${READY_RC}"
printf '%s\n' "${READY_OUT}" | head -50 >>"${REPORT}"
if [[ ${READY_RC} -ne 0 ]]; then
  log "FAIL cpn site ready"
  exit 4
fi

AFTER=$(grep -E 'webroot_path|webroot_map|Example/html|public_html' "${RENEWAL}" || true)
log "renewal conf after site ready:"
printf '%s\n' "${AFTER}" >>"${REPORT}"
if grep -q 'Example/html' "${RENEWAL}"; then
  log "FAIL Example/html still in renewal conf"
  exit 5
fi
if ! grep -q "${DOCROOT}" "${RENEWAL}"; then
  log "FAIL docroot ${DOCROOT} not in renewal conf"
  exit 6
fi
log "PASS renewal webroot healed to docroot"

set +e
DRY=$(certbot renew --cert-name "${CERT_NAME}" --dry-run 2>&1)
DRY_RC=$?
set -e
log "certbot renew --dry-run --cert-name ${CERT_NAME} rc=${DRY_RC}"
printf '%s\n' "${DRY}" | tail -30 >>"${REPORT}"
if [[ ${DRY_RC} -ne 0 ]]; then
  log "FAIL certbot renew dry-run"
  exit 7
fi
log "PASS certbot renew dry-run"
log "=== PR878 lab checks passed ==="