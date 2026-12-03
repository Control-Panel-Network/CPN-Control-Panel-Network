#!/usr/bin/env bash
# Refuse release artifacts whose embedded panel version (or build SHA) drift from
# Cargo.toml / the tagged commit. Complements check-version-sync.sh (manifest only).
set -euo pipefail
project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin="${1:-}"
expected="${2:-}"
expected_sha="${3:-${GITHUB_SHA:-}}"

if [[ -z "$bin" || ! -f "$bin" ]]; then
  echo "Usage: $0 <cpn-installer-elf> [expected_version] [expected_git_sha]" >&2
  exit 1
fi

if [[ -z "$expected" ]]; then
  expected="$(sed -n 's/^version = "\([^"]*\)"/\1/p' "$project_dir/Cargo.toml" | head -1 | tr -d '\r')"
fi
if [[ -z "$expected" ]]; then
  echo "Could not determine expected version" >&2
  exit 1
fi

if ! command -v strings >/dev/null 2>&1; then
  echo "strings(1) is required to verify release binary embeds" >&2
  exit 1
fi

mapfile -t ua_versions < <(
  strings "$bin" | grep -oE 'CPN-Installer/[0-9]+(\.[0-9]+)+' | sed 's|CPN-Installer/||' | sort -u
)
if ((${#ua_versions[@]} != 1)); then
  echo "Expected exactly one CPN-Installer/* user-agent version in $bin; found: ${ua_versions[*]:-(none)}" >&2
  exit 1
fi
if [[ "${ua_versions[0]}" != "$expected" ]]; then
  echo "Binary embed version ${ua_versions[0]} does not match expected $expected" >&2
  exit 1
fi

if [[ -n "$expected_sha" ]]; then
  if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 is required to verify CPN_BUILD_SHA in release binaries" >&2
    exit 1
  fi
  python3 - "$bin" "$expected_sha" <<'PY'
import os, re, subprocess, sys
path, want = sys.argv[1], sys.argv[2].strip().lower()
blob = subprocess.check_output(["strings", path], text=True, errors="replace")
found = [m.group(1).lower() for m in re.finditer(r"CPN_BUILD_SHA=([0-9a-f]{7,40})", blob, re.I)]
want7 = want[:7]
require_sha = os.environ.get("CPN_REQUIRE_BUILD_SHA", "").strip() in ("1", "true", "yes")
if not found:
    if require_sha:
        print(f"CPN_BUILD_SHA missing in {path}; release builds must embed the tagged commit", file=sys.stderr)
        sys.exit(1)
    print(f"note: no readable CPN_BUILD_SHA in {path}; version-only gate passed")
    sys.exit(0)
ok = any(
    s == want
    or (len(s) >= 7 and want.startswith(s))
    or (len(want) >= 7 and s.startswith(want7))
    for s in found
)
if not ok:
    preview = ", ".join(found[:3])
    print(f"CPN_BUILD_SHA in {path} does not include {want} (found {preview})", file=sys.stderr)
    sys.exit(1)
print(f"CPN_BUILD_SHA ok ({want7})")
PY
fi

echo "Binary embed OK: CPN-Installer/$expected"