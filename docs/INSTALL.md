# CPN install and upgrade options

Current stable is **v1.4.17** (first stable was **v1.0.0**). Prefer a disposable test host, keep backups, and read [Platform Support](SUPPORT.md) before production-like installs.

## Preferred one-liners

Short pipes against `cpn.newstargeted.com` are the default. GitHub raw is only for when the site is down; wget is for hosts without curl. Those do not need to be in the primary command.

### Install (newest published Release with packages)

```bash
curl -fsSL https://cpn.newstargeted.com/install.sh | bash
```

Download size of that default package: [INSTALL-FOOTPRINT.md](INSTALL-FOOTPRINT.md).

### Upgrade (existing `cpn-installer`)

```bash
curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash
```

`upgrade.sh` upgrades the package, then **automatically runs** `cpn-installer --upgrade` when a panel install is detected. Repo-root `preUpgrade.sh` is a GitHub alias of the same script.

### Fallback if the site is down

```bash
curl -fsSL https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/scripts/install.sh | bash
curl -fsSL https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/scripts/upgrade.sh | bash
```

Hosts without curl: `wget -O - URL | bash`. Optional process substitution still works when you prefer `bash <(curl -fsSL URL)` (and args after `<(...)`).

## Pin a git ref or Release (`-b` / `--ref`)

```bash
curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash -s -- -b v1.4.17
curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash -s -- -b v1.4.14
curl -fsSL https://cpn.newstargeted.com/install.sh | bash -s -- --branch v1.4.17
curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash -s -- --ref v1.4.17 --bypass
```

Process substitution form (same flags): `bash <(curl -fsSL https://cpn.newstargeted.com/upgrade.sh) -b v1.4.17`.

Behavior:

| Input | Effect |
| --- | --- |
| `-b REF`, `--branch REF`, `--ref REF` | Sets `CPN_BRANCH`. Resolves packages via a matching **GitHub Release** tag (`REF` or `vREF`). |
| `CPN_BRANCH` / `CPN_REF` | Same as `-b` when the flag is omitted. |
| `CPN_RELEASE_TAG` | Explicit Release tag; wins over `-b` for package selection. |
| No pin | Newest non-draft Release that has `SHA256SUMS` + matching EL/arch RPM or arch `.deb` (prereleases included unless `CPN_STABLE_ONLY=1`). |

If `-b` is set but **no Release** exists for that ref, the script exits with a clear English error. It does not invent packages from source.

Shared helpers live in [`scripts/cpn-bootstrap-lib.sh`](../scripts/cpn-bootstrap-lib.sh) (also served at `https://cpn.newstargeted.com/cpn-bootstrap-lib.sh`).

## Docker Hub images (optional)

Official installer runtime images: [master3395/cpn-installer](https://hub.docker.com/r/master3395/cpn-installer). Source tree: [GitHub `stable`](https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/tree/stable). Current release on Hub is **v1.4.17**.

These images are for maintainer and lab installs (systemd as PID 1). They are not a replacement for native RPM/DEB on production hosts.

```bash
docker pull master3395/cpn-installer:almalinux9
docker pull master3395/cpn-installer:almalinux10
docker pull master3395/cpn-installer:ubuntu26.04
docker pull master3395/cpn-installer:latest      # AlmaLinux 9
docker pull master3395/cpn-installer:1.4.17       # semver on the AlmaLinux 9 image
```

Tags: `almalinux9`, `almalinux10`, `ubuntu26.04`, `latest`, plus the release semver. There are no `ubuntu22.04` or `ubuntu24.04` Hub tags; install those Ubuntu hosts with native DEB from GitHub Releases.

**Persistence:** without host bind mounts for `/var/lib/cpn`, `/home`, `/var/lib/mysql`, `/etc/letsencrypt`, and `/var/lib/cpn-webmail`, pull and recreate **does not** keep panel settings, websites, databases, or certificates. Layout and recipe: [`docs/DOCKER-DATA-LAYOUT.md`](DOCKER-DATA-LAYOUT.md).

**Security:** needs `--cgroupns=host` and a writable `/sys/fs/cgroup` mount. Default helper uses a reduced `--cap-add` set (not full `--privileged`); still broader host access than an ordinary app container (`SYS_ADMIN`, unconfined AppArmor/seccomp, rw cgroups). Lab/test hosts only; do not expose port 2087 on untrusted networks. Explicit privileged only: `CPN_DOCKER_PRIVILEGED=1` (no automatic retry).

**Hub Compose (no local build):** `docker compose -f docker-compose.hub.yml up -d` (set `CPN_HUB_IMAGE=master3395/cpn-installer:ubuntu26.04` for Ubuntu). Layout, LSWS/mail gaps, and permissions: [`docs/DOCKER-DATA-LAYOUT.md`](DOCKER-DATA-LAYOUT.md).

**Version Management and automatic image updates:** supported Hub Compose
deployments can install the root-owned host updater described in
[`docs/DOCKER-DATA-LAYOUT.md`](DOCKER-DATA-LAYOUT.md). Automatic updates stay
Owner-controlled and default ON. The helper pulls the matching OS stream image
and recreates the outer container after validating persistent mounts. The panel
does not receive the Docker socket. Without the helper, Version Management
shows that outer-image apply is unavailable instead of claiming that an inner
package update refreshed the running image.

Example with persistence binds and reduced capabilities (prefer [`scripts/docker-run.sh`](../scripts/docker-run.sh) or Hub Compose). Swap the image tag for `almalinux10` or `ubuntu26.04`; do not drop the capability flags:

```bash
DATA_ROOT=/var/lib/cpn-docker-host
mkdir -p "$DATA_ROOT"/{cpn-data,cpn-home,cpn-mysql,cpn-letsencrypt,cpn-webmail}
chmod 0755 "$DATA_ROOT"/cpn-{data,home,mysql,letsencrypt,webmail}
docker run -d --name cpn-installer --cgroupns=host \
  -v /sys/fs/cgroup:/sys/fs/cgroup:rw --tmpfs /run --tmpfs /run/lock \
  -v "$DATA_ROOT/cpn-data:/var/lib/cpn:Z" -v "$DATA_ROOT/cpn-home:/home:Z" \
  -v "$DATA_ROOT/cpn-mysql:/var/lib/mysql:Z" \
  -v "$DATA_ROOT/cpn-letsencrypt:/etc/letsencrypt:Z" \
  -v "$DATA_ROOT/cpn-webmail:/var/lib/cpn-webmail:Z" \
  --cap-add=SYS_ADMIN --cap-add=NET_ADMIN --cap-add=SYS_RESOURCE \
  --cap-add=SYS_NICE --cap-add=SYS_PTRACE --cap-add=AUDIT_WRITE \
  --cap-add=AUDIT_CONTROL --cap-add=SETUID --cap-add=SETGID \
  --cap-add=CHOWN --cap-add=DAC_OVERRIDE --cap-add=FOWNER \
  --cap-add=KILL --cap-add=MKNOD --cap-add=NET_BIND_SERVICE --cap-add=NET_RAW \
  --security-opt apparmor:unconfined --security-opt seccomp:unconfined \
  -p 2087:2087 --stop-signal SIGRTMIN+3 \
  master3395/cpn-installer:almalinux9
```

Use the same flags with `master3395/cpn-installer:almalinux10` or `:ubuntu26.04`. Prefer Hub Compose above when you do not need a custom `docker run` line. AlmaLinux 8: `CPN_ALMA_VERSION=8 ./scripts/docker-run.sh` (no Hub tag).

To **build and run from this checkout** (local RPM into a container, not a Hub pull), use [`scripts/docker-run.sh`](../scripts/docker-run.sh). Hub overview source is [`docker/hub-overview.md`](../docker/hub-overview.md) (synced by `.github/workflows/docker-hub.yml` on image publish).

## Raw GitHub URLs (correct form)

These work:

```text
https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/scripts/install.sh
https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/scripts/upgrade.sh
https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/<ref>/scripts/install.sh
https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/<ref>/scripts/upgrade.sh
```

These **do not** work as raw script URLs (browser HTML / 404):

```text
https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/dev/install.sh
https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/upgrade.sh
```

Pin scripts to a branch by putting the branch name in the **raw** path, then pass `-b` only when you also want packages from a matching **published** GitHub Release:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/dev/scripts/upgrade.sh) -b v1.4.17
```

### `stable` and `dev` branches

Production packages ship as GitHub Releases tagged `v1.4.x` from **`stable`**. **`dev`** is the integration branch; it does not replace Release packages. For lab work you may fetch `install.sh` / `upgrade.sh` from `raw.githubusercontent.com/.../dev/scripts/...` and still pass `-b v1.4.17` (or another published tag) so bootstrap downloads RPM/DEB assets that exist on Releases.

## Environment variables

| Variable | Purpose |
| --- | --- |
| `CPN_RELEASE_TAG` | Pin exact GitHub Release tag (example: `v1.4.17`). |
| `CPN_BRANCH` / `CPN_REF` | Same intent as `-b` (Release resolution). |
| `CPN_STABLE_ONLY=1` | Skip prereleases once a non-prerelease Latest exists. |
| `CPN_REQUIRE_GPG` | Default `1`: require `SHA256SUMS.asc` + expected fingerprint. |
| `CPN_ALLOW_UNSIGNED=1` | Lab only: allow missing GPG assets. |
| `CPN_UPGRADE_BYPASS=1` | Same as `upgrade.sh --bypass`. |
| `CPN_GITHUB_REPO` | Override `owner/name` (default Control-Panel-Network/CPN-Control-Panel-Network). |

## Docker refresh (`--bypass`)

Opt-in only. Refreshes CPN-managed compose under `/var/lib/cpn/docker` and containers labeled `com.cpn.managed=1`. Preserves volumes. Does not touch unlabeled user containers.

```bash
curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash -s -- --bypass
# or
CPN_UPGRADE_BYPASS=1 curl -fsSL https://cpn.newstargeted.com/upgrade.sh | bash
# or after package tip is installed:
sudo cpn-installer --upgrade --bypass
```

## Retag migration (leftover `1.0.0` / `1.0.1` RPM)

A few early lab hosts still have installer package identity **1.0.0** or **1.0.1** from retired GitHub tag names. Those RPM NVR strings sort **newer** than legitimate `1.4.x` packages in naive semver/RPM compares, which blocked normal upgrades.

Official `upgrade.sh` / `install.sh` and `cpn-installer --upgrade` treat that as a **retag migration**: replace with the selected current Release (today `v1.4.17` or newer on [Releases](https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases)) via `rpm -Uvh --oldpackage` (erase+install fallback) or `apt-get --allow-downgrades`. Non-interactive when you run the official upgrade path.

After a successful upgrade (or when Version Management / `--version-check` runs as root), CPN **reconciles** a stale `install-manifest.json` that still says `1.0.0`/`1.0.1` whenever the live RPM is already on a current `1.4.x` build. The Version Management "Installed package" line then matches the RPM/Cargo identity (for example `1.4.17`).

## GitHub Releases cache (Version Management)

Release lists are cached on disk at `/var/lib/cpn/github-releases-cache.json` (override data root with `CPN_DATA_DIR`).

| Setting | Default | Env |
|---|---|---|
| Cache TTL | 30 minutes | `CPN_RELEASES_CACHE_TTL_SECS` |
| Manual check min interval | 60 seconds | `CPN_RELEASES_CHECK_MIN_INTERVAL_SECS` |

On GitHub HTTP 403/429, CPN serves the last good cache when present and shows an English rate-limit note (no tight retries). If no cache exists yet, CPN falls back to direct release download URLs (CDN `.../releases/download/<tag>/SHA256SUMS`), which do not use the GitHub REST API quota. Optional token for higher API limits: `CPN_GITHUB_TOKEN` or `GITHUB_TOKEN`, or file `/var/lib/cpn/secrets/github-token` (mode 600; never commit).

```bash
sudo mkdir -p /var/lib/cpn/secrets
# Paste a classic PAT or fine-grained token with public_repo (or Contents: Read) only:
sudo install -m 600 /dev/stdin /var/lib/cpn/secrets/github-token <<<'ghp_...'
# Or: export CPN_GITHUB_TOKEN=... before cpn-installer / upgrade.sh
```

`install.sh` / `upgrade.sh` use the same token sources, and when the API list fails they resolve tip packages via direct download URLs (or `CPN_RELEASE_TAG=v1.4.17`).

## What upgrade preserves vs refreshes

**Preserved (never wiped by upgrade/repair unless `--reset-data`):**

- Website docroots under `/home/<domain>/` (and subdomain homes)
- Panel accounts, plans, billing/plan assignments, bootstrap, MFA, SSL prefs
- Plugin/app configs and instance data under `/var/lib/cpn` and site `apps/` trees
- Email / webmail data (`/var/lib/cpn-webmail`, live SnappyMail/Roundcube trees)
- Docker stacks and volumes by default (opt-in refresh only with `--bypass` for CPN-managed compose)

**May refresh (already installed only; never drops databases):**

- CPN core package (`cpn-installer` / `cpn`) to the selected release
- MariaDB server packages via `dnf upgrade --refresh` / `apt-get --only-upgrade`, then restart if active
- OpenLiteSpeed, LiteSpeed `lsphp*`, Remi/system PHP, and Remi parallel Apache PHP packages when already present, then restart active units
- Already-up-to-date Upgrade, tip-upgrade, repair, and Automatic updates also refresh those stack packages even when no newer CPN release exists
- On OpenLiteSpeed 1.9.5+, CPN PHP sockets use `/usr/local/lsws/extapp-sock/`; upgrade/heal rewrites leftover `uds://tmp/lshttpd/` address lines

### PHP version at install

- **Default on AlmaLinux/RHEL 9+ (including AlmaLinux 10):** PHP **8.6** (Remi `php:remi-8.6`).
- **Default on EL8:** Remi PHP **8.2**.
- CLI and web installers let you choose 8.6 / 8.5 / 8.4 / 8.3 / 8.2.
- If the selected packages are missing, CPN falls back (8.6 -> 8.5 -> 8.4 -> 8.3 -> 8.2) and writes `/var/lib/cpn/php-default.json`.
- LiteSpeed `lsphp86` is managed when present; public LiteSpeed docs still list through `lsphp85`, so installs fall back to Remi modular PHP / `lsphp85` when `lsphp86` is not in the repo yet.
- Webmail (SnappyMail / Tachyon / Roundcube) compatibility max remains **8.5** until those apps are confirmed on 8.6.
- See `to-do/PHP-INSTALL-DEFAULT-86.md`.

Post-upgrade verification checks panel `/login` (HTTP `200` or maintenance `503`), web server units, and MariaDB when present. Tip skip-rebuild (binary already on tip) verifies without restarting the panel and retries `/login` for about 40 seconds before failing.

## After package install

```bash
sudo cpn-installer          # interactive Web vs SSH/CLI
sudo cpn-installer --web
sudo cpn-installer --cli
sudo cpn panel url          # print login URL from live config
```

See also [Releases and Verification](RELEASES.md), [CLI](CLI.md), and [Changelog](CHANGELOG.md).

## Uninstall

Remove the product over SSH (confirmation required unless `--yes`):

```bash
sudo cpn-installer --uninstall
sudo cpn-installer --uninstall --yes
sudo cpn uninstall --yes
```

Default keeps website document roots and host MariaDB / OpenLiteSpeed. See [CLI.md](CLI.md) for `--keep-data`, `--purge-all`, `--purge-sites`, `--purge-stack`, and `--dry-run`.

## Lab / source builds (disk cleanup)

Parallel agent or maintainer checkouts under `/home/cpn/cpn-build-*` can fill the guest disk. Prefer a single worktree, and always clean abandoned trees:

```bash
# Standalone (keeps newest 1 idle tree by default; never touches the main clone)
./scripts/cleanup-old-build-trees.sh

# Before/after a named lab tree (recommended for agents)
CPN_KEEP_BUILD=/home/cpn/cpn-build-my-feature ./scripts/cleanup-old-build-trees.sh --keep-count 0

# Preview
./scripts/cleanup-old-build-trees.sh --dry-run
```

`scripts/build-rpm.sh` and `scripts/build-deb.sh` invoke the same helper automatically (keep current project dir, delete other idle `cpn-build-*` trees, prune stale `/tmp` and `/var/tmp` `cpn-*` dirs). Never deletes `/var/lib/cpn`, mail, databases, or `~/CPN-Control-Panel-Network`.
