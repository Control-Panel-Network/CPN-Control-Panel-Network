#!/usr/bin/env bash
# Experimental .deb packaging for supported apt-family guests.
# End users should install release assets; this script is for maintainers/development.
set -euo pipefail

project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ui_dir="$project_dir/installer-ui"
out_dir="$project_dir/target/deb"
cleanup_script="$project_dir/scripts/cleanup-old-build-trees.sh"

# Free disk before compile: drop abandoned cpn-build-* trees (see cleanup script).
if [[ -f "$cleanup_script" ]]; then
  bash "$cleanup_script" --keep "$project_dir" --keep-count 0 || true
fi

if [[ ! -f /etc/os-release ]]; then
  echo "Missing /etc/os-release." >&2
  exit 1
fi

# shellcheck disable=SC1091
source /etc/os-release
major="${VERSION_ID%%.*}"
if [[ "${ID:-}" != "ubuntu" && "${ID:-}" != "debian" ]]; then
  echo "build-deb.sh expects Ubuntu or Debian (detected: ID=${ID:-unknown} VERSION_ID=${VERSION_ID:-unknown})." >&2
  echo "For RHEL-family development builds use ./scripts/build-rpm.sh or ./scripts/docker-build-rpm.sh." >&2
  exit 1
fi

if [[ "${ID}" == "ubuntu" ]] && [[ "$major" != "22" && "$major" != "24" && "$major" != "26" ]]; then
  echo "Unsupported Ubuntu major ${major}. Maintainer .deb builds target Ubuntu 22.04, 24.04, and 26.04." >&2
  exit 1
fi
if [[ "${ID}" == "debian" ]] && [[ "$major" != "12" && "$major" != "13" ]]; then
  echo "Unsupported Debian major ${major}. Maintainer .deb builds target Debian 12/13." >&2
  exit 1
fi

cd "$ui_dir"
npm ci
npm run bundle

cd "$project_dir"
bash "$project_dir/scripts/sync-version.sh"

write_build_git_sha() {
  local sha=""
  if [[ -d "$project_dir/.git" ]]; then
    sha="$(git -C "$project_dir" rev-parse HEAD 2>/dev/null || true)"
  fi
  if [[ -z "$sha" && -n "${GITHUB_SHA:-}" ]]; then
    sha="$GITHUB_SHA"
  fi
  if [[ -z "$sha" ]]; then
    if [[ -n "${CPN_REQUIRE_BUILD_SHA:-}" ]]; then
      echo "Refusing DEB build: could not resolve git SHA (checkout or GITHUB_SHA required)." >&2
      exit 1
    fi
    echo "warning: building without embedded git SHA; release CI must set GITHUB_SHA." >&2
    return 0
  fi
  export CPN_GIT_SHA="$sha"
  export CPN_BUILD_SHA="$sha"
  printf '%s\n' "$sha" > "$project_dir/.cpn-git-sha"
}
write_build_git_sha

cargo build --release --locked

cargo_version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
# Debian's '~' sorts before the empty string, so 0.2.2~alpha.7 upgrades cleanly
# to 0.2.2. A raw Cargo hyphen would be interpreted as a Debian revision and can
# produce surprising ordering against the final release.
# Escape `~`: unquoted Bash parameter-expansion replacements perform tilde
# expansion, which would turn 0.2.2-alpha.9 into 0.2.2/rootalpha.9.
deb_version="${cargo_version/-/\~}"
arch="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
pkg_root="$out_dir/cpn-installer_${deb_version}_$arch"
rm -rf "$pkg_root"
mkdir -p "$pkg_root/DEBIAN" "$pkg_root/usr/bin" "$pkg_root/lib/systemd/system" \
  "$pkg_root/usr/lib/cpn" "$pkg_root/etc/profile.d"

install -m 0755 target/release/cpn-installer "$pkg_root/usr/bin/cpn-installer"
install -m 0755 target/release/cpn "$pkg_root/usr/bin/cpn"
install -m 0644 packaging/cpn-installer.service "$pkg_root/lib/systemd/system/cpn-installer.service"
install -m 0755 packaging/cpn-motd.sh "$pkg_root/usr/lib/cpn/cpn-motd.sh"
install -m 0755 packaging/cpn-motd.sh "$pkg_root/etc/profile.d/cpn-motd.sh"

cat >"$pkg_root/DEBIAN/control" <<EOF
Package: cpn-installer
Version: ${deb_version}
Section: admin
Priority: optional
Architecture: ${arch}
Maintainer: CPN contributors <noreply@github.com>
Depends: systemd, curl, ca-certificates
Homepage: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network
Description: CPN Control Panel Network web installer
 Experimental CPN installer package for supported Ubuntu and Debian guests.
 Includes the installer, operator CLI, systemd unit, and SSH login MOTD.
EOF

cat >"$pkg_root/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 0755 "$pkg_root/DEBIAN/postinst"

cat >"$pkg_root/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if command -v systemctl >/dev/null 2>&1; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
exit 0
EOF
chmod 0755 "$pkg_root/DEBIAN/postrm"

# xz keeps the package readable by every supported apt/dpkg (22.04 through 26.04, Debian 12/13).
dpkg-deb -Zxz --root-owner-group --build "$pkg_root" "$out_dir/cpn-installer_${deb_version}_${arch}.deb"

if [[ -f "$cleanup_script" ]]; then
  bash "$cleanup_script" --keep "$project_dir" --keep-count 0 || true
fi

find "$out_dir" -type f -name '*.deb' -print
