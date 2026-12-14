#!/usr/bin/env bash
# Deploy CPN PR #878 tip binary on a lab Contabo host (run as root via SSH).
set -euo pipefail

COMMIT="${1:-d6a2a132c4b89cc0662a0e09401a8802112a5334}"
STAMP="$(date +%Y%m%d-%H%M%S)"
LOG="/var/tmp/cpn878-build-${STAMP}.log"
WORKDIR="/var/tmp/cpn878-${STAMP}"
BACKUP="/home/backup/cpn-installer-pr878-${STAMP}"

mkdir -p /home/backup
cp -a /usr/bin/cpn-installer "${BACKUP}"
mkdir -p "${WORKDIR}"
cd "${WORKDIR}"

{
  echo "[$(date -Is)] fetch ${COMMIT}"
  curl -fsSL -o src.tar.gz \
    "https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/archive/${COMMIT}.tar.gz"
  tar xzf src.tar.gz
  shopt -s nullglob
  dirs=(CPN-Control-Panel-Network-*)
  if ((${#dirs[@]} != 1)); then
    echo "expected one extracted dir, got: ${dirs[*]}"
    exit 1
  fi
  cd "${dirs[0]}"
  if [[ -d installer-ui ]]; then
    echo "[$(date -Is)] npm ci + build (installer-ui embed)"
    (
      cd installer-ui
      npm ci
      npm run build
    )
  fi
  echo "[$(date -Is)] cargo build --release --locked"
  cargo build --release --locked
  echo "[$(date -Is)] install binary"
  install -m 755 target/release/cpn-installer /usr/bin/cpn-installer
  if [[ -f target/release/cpn ]]; then
    install -m 755 target/release/cpn /usr/bin/cpn
  fi
  systemctl restart cpn-installer
  /usr/bin/cpn-installer --version || true
  /usr/bin/cpn --version 2>/dev/null | head -1 || true
  echo "[$(date -Is)] done"
} >>"${LOG}" 2>&1

echo "OK log=${LOG}"