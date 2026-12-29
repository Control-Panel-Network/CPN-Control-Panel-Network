# Changelog

All notable changes to CPN Control Panel Network are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.4.18] - 28/12/2026

Patch release after v1.4.17. Managed OpenLiteSpeed and PHP stack refresh on update paths, OLS PHP socket heal, mail TLS/SNI and mailbox password preservation across heal, webmail admin SSO and login timeout fixes, Version Management GitHub links, and dependency updates.

### Added

- **Version Management GitHub links**: Version and commit values on Version Management link to the matching GitHub release notes and commit pages (#901 / #902).

### Changed

- **Managed stack refresh on update paths**: Automatic updates, already-up-to-date Upgrade, tip-upgrade, and repair now refresh installed OpenLiteSpeed, lsphp, Remi/system PHP, and Remi parallel Apache PHP packages (ModSecurity follows the OpenLiteSpeed RPM). Package metadata is refreshed first. Failures stay warnings so a mirror blip does not undo a successful CPN update (#922).
- **OpenLiteSpeed PHP sockets**: New CPN vhosts write `uds://usr/local/lsws/extapp-sock/cpn-lsphp.sock` on OLS 1.9.5+. Upgrade and OLS heal rewrite leftover `uds://tmp/lshttpd/<name>` address lines and leave `/run/php-fpm/` sockets unchanged (#922).

### Fixed

- **Webmail admin SSO left Auth false after a valid panel owner session**: Current webmail admin sessions are JSON records (`start`, `last`, `fp`). The SSO hook stored a bare timestamp, so `adminSessionValid()` deleted the record and the admin page stayed on the login form even though the panel audited a successful owner-session sign-in. SSO now calls `newAdminSession()` (or writes the same JSON record) and hook version v4 re-applies on heal (#923).
- **Mailbox passwords overwritten on upgrade/heal**: Light email heal no longer rehashes live Dovecot SQL from registry plaintext when a passdb row already exists. Heal only inserts a missing row (#923).
- **Mail TLS client hostname mismatch**: Mail SSL heal writes Dovecot and Postfix SNI so the advertised mail hostname presents a matching certificate, and keeps an existing Let's Encrypt cert instead of replacing it with a self-signed fallback. Default `ssl_cert` rewrite no longer overwrites `local_name` SNI blocks, and heal replaces a stale SNI path when the mail hostname certificate exists (#923).
- **Webmail Login timed out under load**: OpenLiteSpeed webmail `maxConns` matches php-fpm (24). php-fpm keeps 24 children, 30s socket timeout, and a 90s request terminate timeout instead of healing back to 8/8 (#923).
- **Dependency updates**: Cargo, Panel, installer-ui, and GitHub Actions bumps already merged on `stable` after v1.4.17, including actix-web, tokio, TypeScript 7, Next.js, and related frontend packages.

## [1.4.17] - 17/12/2026

Patch release after v1.4.16. ACME/Let's Encrypt renewal heals (certbot, OLS vhost paths, lineage repair), Cloudflare API Settings sub-tabs, paid seasonal theme unlocks, Tachyon attachment plugin slot heal plus VirusTotal catalog 1.0.1, MFA sign-in destination and false expired-session flash fixes, tip upgrade verify by commit SHA, host-mail DNS legacy cleanup, and dependency security bumps.

### Added

- **Cloudflare API Settings sub-tabs**: Clearer Cloudflare DNS/API settings layout with Test Connection available per tab and an OAuth-oriented connect flow (#842 / #843).
- **Paid seasonal theme unlocks**: Instance-bound unlocks for paid themes and seasonal animations (#871).

### Fixed

- **ACME renewal and OLS webroot heals**: Certbot heal on site ready, normalize ACME vhost challenge paths away from stale Example/html and legacy no-slash contexts, and repair corrupt Let's Encrypt lineages so renewals stay Cloudflare-compatible (#878 / #895).
- **Tachyon VirusTotal attachment Check/Submit after tip-upgrade**: Webmail heal, Tachyon install, and post-version activate now ensure `MailMessageView.html` exposes the Knockout `messageView.attachment` plugin slot. Upstream 4.8.0 core templates may omit it, so package/tip upgrades that replace the template no longer wipe a one-off host patch. Idempotent, backs up under `/home/backup/cpn-tachyon-attachment-slot/` before the first edit, and is safe when VirusTotal is not installed (#872).
- **Tachyon VirusTotal catalog 1.0.1**: Panel package catalog points at `virustotal-1.0.1.tgz` so Store/heal installs pick up the fixed package (#897).
- **MFA / passkey sign-in**: Honor the shared sign-in destination after MFA, and never flash a hard session-expired error after a successful 2FA or passkey sign-in (#852).
- **Tip source verify**: Tip-from-source / ahead-of-package upgrades verify success by stamped tip/commit SHA instead of failing solely on `rpm -V` drift vs an older release RPM (#848).
- **Cloudflare settings save redirect**: Sync settings save returns to the expected Cloudflare settings view (#844).
- **Host-mail DNS legacy cleanup**: Extend cleanup for legacy mail DNS row shapes (#846).
- **Theme instance secret tests**: Use a literal array length in the instance secret test so the suite stays Clippy-clean (#898).
- **MFA enroll-url CodeQL cleartext-logging**: Clear CodeQL cleartext-logging alert on `cpn mfa enroll-url` (#850).
- **Dependency security bumps**: lettre/p521 rustsec advisories, actix-web, webauthn-rs, and related Panel/installer-ui Dependabot updates on `stable`.

## [1.4.16] - 03/12/2026

Patch release after v1.4.15. Release binary embed / build-SHA gating, RPM `--replacepkgs` heal when NEVRA matches but on-disk ELF semver drifts, and tip package fallback that records the release package version.

### Fixed

- **Release binary version drift and tip package fallback**: Release CI verifies that built `cpn-installer` / `cpn` ELFs embed exactly one `CPN-Installer/{Cargo.toml version}` user-agent string and (on tag builds) a readable `CPN_BUILD_SHA` for the tagged commit; RPM/DEB packaging writes `.cpn-git-sha` and exports `CPN_GIT_SHA` before `cargo build`. Package apply runs `rpm --replacepkgs` when NEVRA already matches but the on-disk ELF semver diverges, then refuses success if `--version` / embed still mismatches the release. Tip fallback records the release package version (not tip Cargo.toml alone) and falls back to source when embed checks fail.

## [1.4.15] - 03/12/2026

Patch release after v1.4.14. Durable OpenLiteSpeed stability heal (LSAPI pool normalization, worker distress watchdog), subdomain mail-support routing and orphan mail DNS cleanup, live mailbox passdb sync and MariaDB defaults lifetime, site access logs outside document roots, panel HTTPS alias SNI on OLS, dashboard full overview after login with hideable widgets, sidebar session countdown and resizable scroll layout, panel hostname listener map retarget, and notification asset cache bust after tip upgrades.

### Added

- **OLS stability heal**: Normalizes conflicting `LSAPI_CHILDREN` settings, heals orphan `lsphp` after hung stops, and installs a timer-backed watch for prolonged high-CPU `lshttpd` workers (tip-upgrade durable, not one-off server edits).
- **Subdomain mail-support toggle**: Creating or editing a subdomain can enable or disable mail support (default off). Disabled subdomains skip Cloudflare mail DNS publish; creating a mailbox enables support and provisions DNS when Cloudflare is connected.
- **Dashboard overview widgets**: After login, the panel upgrades from the quick dashboard stub to the full overview when host checks finish. Edit overview can hide cards/widgets and restore them via the edit control.

### Fixed

- **Release binary version drift and tip package fallback**: Release CI verifies that built `cpn-installer` / `cpn` ELFs embed exactly one `CPN-Installer/{Cargo.toml version}` user-agent string and (on tag builds) a readable `CPN_BUILD_SHA` for the tagged commit; RPM/DEB packaging writes `.cpn-git-sha` and exports `CPN_GIT_SHA` before `cargo build`. Package apply runs `rpm --replacepkgs` when NEVRA already matches but the on-disk ELF semver diverges, then refuses success if `--version` / embed still mismatches the release. Tip fallback records the release package version (not tip Cargo.toml alone) and falls back to source when embed checks fail. Version Management reads running semver from the on-disk installer and prefers stamped on-disk `CPN_BUILD_SHA` for the Running commit row when it differs from the compile-time embed.

- **Panel host alias TLS on OpenLiteSpeed**: `cpn network enable-https` mapped every hostname to the shared `CPNPanel` vhost cert. Aliases with their own Let's Encrypt material now stay on their named vhost in `httpd_config.conf` so SNI matches Cloudflare Full/Strict (avoids HTTP 526 on alias login URLs).
- **Panel hostname listener map retarget**: Stale OLS listener mappings after panel hostname changes are retargeted so HTTPS and the panel proxy keep serving the correct vhost.
- **Mail DNS publish respects mail_support**: Bulk mail DNS publish and light email heal skip subdomains with mail support disabled instead of republishing orphan `mail.<sub>` records.
- **Orphan subdomain mail DNS cleanup**: Light email heal can remove CPN-managed mail DNS for subdomains without mailboxes when mail support is off (with CLI dry-run/apply).
- **Site logs outside docroot**: Website heal keeps access and error logs outside `public_html`, adds a generated `/logs/` deny for defense in depth, and creates log directories before PHP-limit vhconf rewrites on nested paths.
- **Panel mailbox password SQL update failed with MariaDB defaults file missing**: Password-based local MariaDB logins wrote a short-lived `--defaults-extra-file` and deleted it before the client process ran, so Change Password could report `Could not open required defaults file` after the registry save. The temp defaults file is now kept until the client exits.
- **Mailbox password change missed the live SQL passdb after upgrade**: Change Password and `cpn mail passwd` looked up classic `e_users` only in a historic schema name. After migrate/upgrade, Dovecot often keeps `password_query` on `e_users` while `dbname` is `cpn_mail` (or another schema), so the panel wrote the registry only and webmail IMAP auth stayed stale. Lookup now follows Dovecot `dbname=` / `information_schema`, upserts a missing row when the mailbox is in the panel registry, and light email heal imports classic mailboxes into the registry and live passdb. Dovecot configs that still query `e_users` are treated as classic passdb even when `dbname=cpn_mail`.
- **Sidebar session countdown on legacy panel shells**: Routes that still called `panel_shell` without session expiry omitted the Session row under Uptime and disabled client-side expiry redirect. Settings (including Version Management), server/docker subpages, several email and website routes, and account security gates now use `authenticated_panel_shell` or `panel_shell_blocking` with captured session TTL.
- **Resizable sidebar layout**: Dragging the sidebar edge scales nav text on wide screens; sidebar and main content regions scroll fully so items below FTP and long pages stay reachable.
- **Notification bell Clear all after tip upgrade**: Panel JS/CSS cache bust uses version plus commit SHA so tip upgrades pick up Clear all and related notification handlers.

## [1.4.14] - 28/11/2026

Patch release after v1.4.13. Package host limits and panel resource reserve, tabbed System Processes Monitor with CPN usage, backup destinations (local, OneDrive, FTP, Dropbox) and email-aware backups, Docker list update checks, faster hub SPA navigation, passkey/session/sidebar UX, notifications Clear all and grey read styling, Version Management prerelease help, site Unix ownership and File Manager Fix permissions, plus webmail SELinux, rspamd Auth-Results, and MFA enroll-cli fixes.

### Fixed

- **Notification bell Clear all appeared broken after tip upgrade**: Sidebar HTML included the new **Clear all** control, but `/cpn-panel.js` could stay cached for up to an hour because the `?v=` query used only the package version (not the commit SHA). Browsers then kept older JS without the Clear all handler. Asset URLs now bust cache with `{version}-{shortSha}`; the notification loader also clears the list while a fresh feed request is in flight so stale rows do not linger after abort/reload races.
- **Notification bell read styling**: Items marked as read now render with a muted grey toast (neutral background and icon tile) instead of keeping bright success green at reduced opacity only. Applies to the sidebar bell popover on classic panel chrome and the Panel UI package.
- **Login 2FA passkey after session expiry**: WebAuthn auto-start on `/login/2fa` now waits until the MFA pending session probe succeeds, so a dead page does not fire a passkey ceremony first. Browsers that block passkey without a user gesture no longer show a red failure banner on load; a gentle hint appears until you click **Sign in with passkey**. Manual passkey still shows clear errors. Panel session countdown redirects use `replace` with `?error=session_expired&next=...` instead of leaving a half-signed-in shell.
- **Resizable sidebar**: On wide layouts, drag the right edge of the sidebar to change width (248–420px, stored in `localStorage` as `cpn-sidebar-width`). Collapsed and mobile drawer modes keep the existing behavior.

### Added

- **Notification bell Clear all**: The notifications popover adds **Clear all** next to **Mark all as read**, with a confirmation step. Clear all removes every non-sticky notification via `POST /api/panel/notifications/mark-read` with `clear_all: true`; sticky items (`sticky: true`, `announcement`, `warning_long`) stay until dismissed with the per-item X.

- **Package host CPU/memory limits and panel reserve**: Host packages expose Host CPU (%) and Host memory (MB); sites inherit package limits. Install and upgrade reserve CPU/memory for the panel process so the UI stays responsive as sites are added.
- **CPN usage on System Processes Monitor**: Panel RSS and CPU in a dedicated tab with Kill confirmation and audit, sharing summary cards with Top Processes.

- **Docker list image update hints** (`/docker/list`): Active Containers shows an **Image update** column (Up to date / Update available / Unknown / Not checked). **Check for updates** compares local and registry digests (Docker Hub via CLI manifest inspect with HTTP fallback; other registries when the engine can reach them). Results cache under panel data for about three hours to limit Hub rate use. No auto-pull; use Manage Images or Compose Stacks to upgrade.

- **System Processes Monitor tabs** (`/server/processes`): Top Processes and CPN usage share one page with pill tabs. Deep links: `/server/processes?tab=cpn-usage` and `/server/cpn-usage` (redirect). CPN usage tab includes admin Kill with confirmation via the same `/server/processes/kill` route. Host summary cards stay on a clean 3-column grid (no orphan teaser card).
- **System Processes Monitor**: Server → Top Processes now shows host summary cards (CPU, process counts, load, memory, swap, CPU time), a searchable Running Processes table (PID, USER, STATE, CPU %, MEMORY %, VIRT, RES, TIME, COMMAND), admin-only Kill with confirmation and audit, and a manual Refresh control. Auto-refresh stays off by default (no 1s polling); work runs in `spawn_blocking`.
- **Local storage destination**: `/backups/destinations` and `/backups/local` make local archives first-class with enable toggle and optional absolute path (default panel backups dir). Schedule Destination can target local.
- **OneDrive backup destination**: Host plugin `backupDestinations` unlocks `/backups/onedrive` (Microsoft Graph OAuth client ID / secret / refresh token stored under panel data; no shipped secrets).
- **Email backup contents on Create Backup**: Panel scope gains **Email stack** (mail inventory, DKIM, `/var/lib/cpn-webmail` data, mail DBs when present, and email Host plugins). Website/Subdomain scope gains **Email** (domain `e-mails/` Maildirs, domain DKIM, classic `vmail` when present, and email-related site plugins). Restore discovers `e-mails/`, `email-stack/`, and `email-plugins/` and can apply mailbox trees with confirmation.
- **Delete local backup archives**: `/backups/restore` and `/backups/schedule` list archives with a Delete action, confirmation dialog, path-safe delete under known backup roots, and audit entries without secrets.
- **FTP and Dropbox backup destinations**: Destinations (unlocked by Host plugin `backupDestinations`) add FTP and Dropbox configure pages alongside Google Drive, SFTP, and S3-compatible targets.

### Fixed

- **Version Management prerelease help**: The **Include GitHub prerelease tags** control documents GitHub Releases marked prerelease (beta/RC/alpha), not the `dev` branch. **Latest available** shows a Released date alongside the tag.
- **Top Processes storage units**: Virt/Res and related size labels honor the profile **Storage display unit** preference with a space before KB/MB/GB/TB.
- **MFA enroll-cli POST**: Registers the enroll-cli Continue POST route so CLI MFA enrollment works after tip upgrades.
- **File Manager Fix permissions batch**: Mixed `/home` Fix skips unregistered non-site paths with an N fixed / M skipped summary instead of aborting the whole batch.
- **Site home resolution for Fix permissions**: Prefer on-disk docroot trees over stale registry paths when matching site homes.
- **Panel hub navigation latency**: Websites, Email, Databases, Packages, Server, Settings, and Dashboard hub routes render on the blocking pool with SPA fragments (smaller HTML on in-panel clicks). Member Packages view uses dashboard-style usage collection (no deep disk walk). Startup warms host sidebar, gauges, and service health caches; package usage TTL extended to 90s.
- **Backup store hid Host destination plugins on Site target**: Browsing Plugin Store category Backup (or searching destination keywords) while Site was selected only showed site Backup plugins (for example Contabo auto snapshot). Host package `backupDestinations` is now included so Google Drive / SFTP / FTP / S3 / Dropbox unlock is discoverable.
- **Tachyon Auth UI SPF/DMARC still `none` on EL10 (and EL hosts without rspamd in AppStream/EPEL)**: OpenDKIM alone writes `dkim=` Authentication-Results, so webmail correctly shows SPF/DMARC as `none` until rspamd's milter adds those results. `#714` already wired rspamd when active, but the package is missing from default EL10 repos, so heal never started it. CPN now writes the official rspamd.com `centos-<major>` DNF repo when needed, soft-ensures rspamd during OpenDKIM/mail Auth-Results heal (fail-soft), and re-wires `smtpd_milters` to include `:11332`. Email > Rspamd Enable uses the same path. Cloudflare DNS publish is unrelated to inbound Auth-Results icons.
- **Blank `/tachyon/` after Tachyon version upgrade on SELinux hosts**: Upgrades stage the archive under `/var/tmp` and copy the new `tachyon/v/<version>` tree with `cp -a`, which can leave the tree labeled `tmp_t`. PHP-FPM (`httpd_t`) then cannot `include` the version files and the public mount returns HTTP 200 with an empty body. Install now prefers `cp -a --no-preserve=context`, always `restorecon`s `/opt/cpn-webmail` on webmail heal (not only the data tree, and not only once via the fcontext stamp), and the HTTP health check fails closed on an empty body with a clear hint.

### Added

- **File Manager Fix permissions**: Root and Site File Manager gain a **Fix permissions** toolbar action that uses the same selection checkmarks as Copy / Delete. Website paths under the hosting home are set to the CPN site Unix account `user:user` (mailbox homes under `e-mails/<local>` prefer the mailbox account when present) with dirs `0755` and files `0644`. Folders are fixed recursively. Non-site paths keep an existing non-root owner and only normalize modes; root-owned non-site paths, protected system paths, jail escapes, and symlinks are refused. See `to-do/SITE-UNIX-OWNERSHIP.md`.
- **Tachyon VirusTotal enabled by default**: When Tachyon webmail is installed or healed (including tip-upgrade), CPN installs the bundled `virustotal` extension under the Tachyon data plugins tree, sets `[plugins] enable = On`, and adds `virustotal` to `enabled_list`. INI key matching uses an exact assignment boundary so `enable` never collides with `enabled_list`. Works without an API key (GUI links); optional free public key for inline results. No VirusTotal secrets are written by CPN.
- **Website Unix ownership on create**: New websites and sub-domains get a CPN website Unix account as both user and group (`siteuser:siteuser`) for the site home and `public_html`. Create runs a security check (owner/group/mode) and fails closed if chown/chmod verification fails. System Repair `sites.ownership` detects root-owned registered homes; `cpn doctor heal --id sites.ownership` heals them to the existing website Unix account when present. Jailed SFTP uses `/var/lib/cpn/sftp-jails/` so OpenSSH chroot no longer forces website homes back to `root:root`. See `to-do/SITE-UNIX-OWNERSHIP.md`.

## [1.4.13] - 25/11/2026

Patch release after v1.4.12. Panel state moves into MariaDB with an automatic, backed-up migrate on upgrade; Tachyon webmail gains old-version pruning, extensions repository and client key fixes; the prior webmail can be retired after Tachyon is live; Docker image automatic updates reach stable; plus faster panel navigation, firewall editing and UX, Apache PHP controls, and several migrate and lab-script hardening fixes.

### Added

- **Panel state in MariaDB with automatic migrate on upgrade (`cpn panel-db`)**: Panel state under `/var/lib/cpn` now lives in the `cpn_panel` and `cpn_mail` databases. On panel start (package upgrade, tip upgrade, or fresh install) CPN takes a verified backup under `/home/backup/cpn-panel-db/` first, creates the databases and least-privilege accounts, imports documents copy-only (sources are never edited or deleted), encrypts secret-bearing rows with AES-256-GCM, verifies every file against its row, and runs a cheap incremental sync on later starts. Runs are keyed on version plus build commit so tip upgrades re-run the migrate. See `docs/PANEL-DB-MARIADB.md`.
- **Docker outer-image updates**: Hub Compose deployments can install a root-owned host systemd timer that follows the configured AlmaLinux or Ubuntu image stream, honors the Owner automatic-update toggle and interval, pulls changed image digests, validates persistent mounts, and recreates the CPN service with rollback on failed health verification. Version Management delegates latest-release updates to the host helper instead of updating only the package inside a stale container image. The panel container never receives the Docker socket. OLS/LiteSpeed and mail-enabled guests require their documented persistence overlays before the helper will update.
- **Retire the prior webmail after Tachyon is live (`cpn app retire-snappymail`)**: Classic panel migrate and installs already import the prior webmail's settings and address book into Tachyon. CPN now also removes what is left behind, in a safe order: import into Tachyon (every discovered source, never overwriting existing Tachyon files), make Tachyon the active client when it is not (operator-initiated only), pass the webmail HTTP health check, archive every tree and a database dump under `/home/backup/cpn-snappymail-retire-<timestamp>/` and verify the archives, and only then delete the prior webmail application tree, its data tree, obsolete `snappymail-*` extract directories, and the old copies left by the prior panel (only when that panel is gone). The prior webmail MariaDB database is dropped only when it holds nothing but `rainloop_*` tables and a row-level comparison proves every prior contact, property, and user already exists in the Tachyon address-book database; otherwise it is dumped and kept. Tachyon data, its address-book database, mailbox Maildirs, and the shared extensions index are never touched. The light email heal runs the same retire step automatically (throttled, once per host, fail-soft, and it never switches an operator's explicit SnappyMail choice). Use `--dry-run` to preview and `--keep-db` to keep the database.

### Fixed

- **Tachyon Admin SSO failed during tip-upgrade with "Authentication failed"**: While a tip/cargo upgrade holds the panel in maintenance, the signed-in owner can still open `/tachyon/?admin` (session bypass), but the PHP bridge called `/api/internal/tachyon-admin/session` and `/verify` without a browser session Cookie, so those loopback posts hit HTTP 503 and SSO (and form login) failed closed. The maintenance guard now exempts those two bridge routes (still loopback + shared token gated). The PHP hooks (login/SSO v3) also forward `cpn_panel_session*` as a Cookie header so older panel builds keep working via the owner maintenance bypass, and form login shows a clear "panel is updating" hint when a maintenance JSON body is returned. Heal/watcher re-apply the v3 hooks after webmail-only updates.
- **Panel state migrate no longer fails on files that change during the run**: Files rewritten while the verify step ran (for example live session or journal files) are now re-synced and re-verified with bounded retries instead of aborting the migrate.
- **Prior webmail retire dump verification**: The dump verification step no longer trips on `pipefail`, so the archive-then-delete order completes when the dump is valid.
- **No hard-coded lab passwords in helper scripts**: Lab and test helper scripts now read credentials from the environment instead of literals in the repository.
- **Old Tachyon versions piled up under `tachyon/v/`**: Each webmail update left the previous version directory behind (the Tachyon Admin About page even says earlier versions are "never removed"), so every upgrade cost another full copy of the app. CPN owns the install layout, so after a new version is in place and verified (admin SSO hooks current, PHP-FPM reloaded, `include.php` present, and the webmail loopback answering when Tachyon is the active client) it now removes every superseded `tachyon/v/<version>` directory plus stale `.<version>.cpn-new` staging leftovers, keeping only the active (highest) version. The cleanup runs right after a CPN release upgrade and on every webmail heal / tip-upgrade, so leftovers from earlier upgrades are removed too; if verification fails the old directories are kept and retried on the next heal. Only strict numeric version directories are ever deleted (symlinks and unknown names are skipped); mailbox data under `/var/lib/cpn-webmail`, `include.php`, and `index.php` are never touched. Create `/var/lib/cpn/tachyon-keep-old-versions` to opt out and keep old versions. The upstream About page wording is not patched; with this policy the Old versions list is simply empty after heal.
- **Tachyon was installed at an old pinned version (4.2.3)**: Install now resolves the newest stable upstream release from the project's GitHub Releases API and verifies the download against the SHA-256 digest GitHub publishes for the `tachyon-<version>.tar.gz` asset (download URL must stay under the upstream project, prereleases and drafts are ignored). The built-in release (4.8.0) is only an offline fallback, and the newer of the two always wins. Installed hosts follow upstream too: the throttled webmail heal (every 6 hours after a successful check, 1 hour after a failure) downloads a newer release, validates the archive listing, adds it as a new `tachyon/v/<version>` directory next to the old one (old directory kept, data and `include.php` untouched), refreshes `index.php`, then re-applies the local repository stubs, SELinux labels, the owner-only admin SSO hooks in the new version directory, and reloads PHP-FPM. Create `/var/lib/cpn/tachyon-auto-upgrade.disabled` to opt out. Host package and release metadata now show 4.8.0.
- **Webmail Admin > Contacts Test failed with "Duplicate column name 'prop_value_lower'"**: CPN provisions the address-book database and user (for example `cpn_tachyon_ab`, credentials only under `/var/lib/cpn/webmail-contacts/`) and creates the final schema itself, but recorded the schema level under `mysql-ab-version` while the webmail reads `mysql-ab-version_version`. The webmail therefore saw level 0, replayed its upgrade steps, and the step that adds `prop_value_lower` failed on the column CPN had already created. Install and heal now write the correct `<driver>-ab-version_version` key (MariaDB level 4, SQLite level 2, never downgrading a higher level), check `information_schema` before adding `prop_value_lower` and tolerate a concurrent duplicate-column error, and remove the legacy key. The SQLite fallback had the same key mismatch and is fixed too. Existing hosts are repaired by the next webmail heal or tip-upgrade; no data is touched.
- **Tachyon Admin session reuse now works behind the internal webmail listener**: The first release of session reuse asked the panel to pick the session cookie name from the request Host, but webmail requests reach PHP on the internal listener (loopback port), so the port-scoped name never matched and every visit fell back to the login form. The panel now verifies every forwarded cpn_panel_session / cpn_panel_session_<port> cookie (each is signed) and admits the first one that belongs to the owner; Host is ignored. The hook also no longer calls the admin class's private token helper (the object passed to the app-data hook can be the base action class) and issues the same admin session token inline. Hook versions are bumped (SSO v2) so the background watcher re-applies them on hosts that already have the first version.
- **Tachyon Admin reuses the panel owner session, and says when the authenticator code is missing**: Opening the webmail admin page while signed in to the CPN panel as the owner now admits you without a second login. The webmail hook forwards only the panel session cookie to a loopback-only POST /api/internal/tachyon-admin/session (shared token, proxied requests rejected); the panel verifies the signed session exactly as for any panel request and admits only the owner (bootstrap admin). Normal users, resellers, ACL accounts, disabled owners, and owners who must change their password are refused even with a valid session, and refusals are audited (uth.webmail_admin.sso, uth.webmail_admin.sso_denied, no secrets). Cross-site navigations never auto-admit, and an explicit admin sign-out sets a session cookie that pauses reuse until the owner signs in with the form again. The sign-in form keeps working for the owner (password plus authenticator or backup code) but no longer answers a missing code with a generic Authentication failed: after the password is verified the form now says the authenticator code is required (or wrong, or that the account is passkey-only, must enroll 2FA, or must change its password). Account existence is never revealed because hints are only returned after a correct password. The integration is upgrade-safe: every webmail heal and tip-upgrade re-applies the hooks, and a background watcher restores them within about a minute after a webmail-only update (including a new version directory from the webmail self-update) that never runs a CPN heal; older hook versions are upgraded in place.
- **Email > Webmail and Email > Change Password took 7 to 30 seconds**: Three causes sat on the request path. (1) Every `GET /email/webmail` ran the full loopback heal inline, including `setsebool -P httpd_can_network_connect 1` (policy rebuild), `semodule -l`, `semanage fcontext`, a recursive `restorecon`, `chown -R`, and PHP-FPM checks. The page now only schedules a throttled background heal (one thread, at most every 30 minutes, immediately after saving settings) and never waits for it. The SELinux helpers are cheap on repeat: they skip hosts without selinuxfs, only run `setsebool -P` when `getsebool` reports the boolean off, check the loaded policy module at most every 30 minutes per process, and use a stamp file so the fcontext rule and recursive `restorecon` run once. (2) The mailbox list built `MailAccountPublic` rows that probed local Postfix (`systemctl is-active postfix`, then port probes) several times per mailbox; the webmail page only needed addresses, and `postfix_is_ready()` is now cached (10 seconds up, 3 seconds down, invalidated by Start/heal). (3) The Webmail page rendered on an Actix worker; it now renders in `spawn_blocking`, supports the SPA fragment, and reads the cached feature snapshot instead of scanning every site's plugins for Proton Mail. Email Accounts builds its mailbox list once per render instead of twice. Email > Change Password also ran `ensure_snappymail_operator_defaults()` inline on every view (`doveadm help`, `chown -R` of every Maildir, address-book provisioning, webmail HTTP calls); it now schedules that work in a throttled background thread (at most every 30 minutes).
- **Internal view showed only "Enable internal webmail embed ... first"**: `/email/webmail/app` no longer depends on the `internal_embed` setting. Internal view works whenever webmail is installed and proxied (Tachyon, SnappyMail, Roundcube, or SOGo). The setting is now labelled "Also show webmail inline on this settings page" and only controls the extra frame under the settings form. Tachyon Admin stays panel-owner only.
- **Firewall tabs were slow to switch**: every tab click (`?tab=rules|banned|trusted`) was a full page load that called the host firewall probe three times (`firewall_status()` runs `systemctl is-active`, `firewall-cmd --state`, `--list-services` and `--list-all` each time, so about a dozen subprocesses per click) on an Actix worker thread. The three tabs are now rendered into one page and switched on the client with no request (tab links keep their `?tab=` URLs as the no-script fallback, arrow keys move between tabs, and the URL is updated with `history.replaceState`). The page runs its blocking work in `spawn_blocking`, reads the firewall status once per render, and caches it for 10 seconds; start, stop, reload, rule edits, and ban changes invalidate the cache. Banned IP search now filters on the client.
- **Firewall Stop button**: Start, Stop, and Reload are now matching round pill buttons (green, red, blue). Stop was an unstyled orange square.
- **Webmail admin password no longer changes for non-owner accounts**: Creating an account, resetting a password, or changing your own password for a normal user, reseller, or ACL (sub-user) account used to overwrite the SnappyMail / Tachyon / NextSnapMail `/?admin` password with that user's new password. Only the panel owner (bootstrap admin) now syncs that credential.
- **Notification backlog auto-dismiss**: Default panel notifications (for example "Panel upgrade completed" from tip and panel upgrades) are now removed server-side once older than 48 hours, on every feed read, so all browser sessions stay consistent and the bell list no longer fills with stale success toasts. Long-lived notifications are exempt: items with `sticky: true` (optional field on `POST /api/panel/notifications`) or the `announcement` / `warning_long` categories (including remote broadcasts sent as `announcement`) stay until the user dismisses them. The per-item X now removes the notification (`POST /api/panel/notifications/mark-read` with `dismiss: true`), "Mark all as read" still only marks read, and cards show a relative age such as "2 days ago". The notification JSON gains `sticky` and `expires_at` (null for sticky items).
- **Passkey removal confirmation**: Removing a passkey on Modify User (Security tab) now opens a themed confirmation dialog that names the passkey label, with Cancel and Remove buttons. Cancel aborts; Remove posts to the existing delete route. Browsers without `<dialog>` support fall back to a native confirm that also names the label.
- **Windows Hello passkey registration**: The platform attempt now asks for a discoverable local passkey (`residentKey=required`, user verification required, `client-device` hint) and drops CredProtect/uvm request extensions so Windows can save the key instead of showing "problem saving the passkey". The Type column labels platform plus internal credentials as Windows Hello even when the browser also reports ble/hybrid transports, while roaming Bluetooth keys stay Security key (Bluetooth). Embedded browsers (Electron) now get a clear message to register in Chrome or Edge.
- **Faster panel navigation**: website list and email pages render off the Actix worker. Site disk, package disk walks, MariaDB schema size (one query), origin certificate checks, sidebar host info, dashboard gauges, and mail health probes are cached for a short time. List pages no longer start screenshot captures or an origin-certificate pass on every click. Shared panel CSS and JavaScript are cacheable files (`/cpn-panel.css`, `/cpn-panel.js`). SPA navigations to websites and email can return a lighter HTML fragment.
- **Tachyon Login Request timed out under load**: Webmail PHP-FPM pool defaults raised from `pm.max_children=8` / `default_socket_timeout=8` to `24` / `30s` (idle timeout 20s). Loopback heal rewrites undersized pools so bcrypt IMAP auth and concurrent Login Ajax no longer hit PHP/FPM exhaustion timeouts while Dovecot remains healthy.

### Added

- **Edit firewall rules, banned IPs, and trusted IPs**: `/security/firewall` rows now have an Edit button that opens a dialog (name, protocol, IP / CIDR, port for rules; address, reason, and expiry for banned IPs; address and label for manual trusted IPs). Saves post to `POST /security/firewall/rules/update`, `/banned/update`, and `/trusted/update` (admin only, CSRF checked, audited). Rule edits swap the host firewall entries (the panel listen port rule must keep TCP and its port), ban edits move the drop rule and never allow a protected address, and server and first-admin trusted entries stay locked.
- **Delete confirmation on the firewall page**: Deleting a rule, banned entry, or trusted IP opens a themed confirmation dialog like passkey removal, with Cancel focused by default.
- **"Both" protocol for firewall rules**: Protocol now offers TCP, UDP, and Both. A Both rule is stored as one row and applied to the host as two entries (tcp and udp), for open ports and for source-restricted rules, and removed the same way. Import accepts `both` too.
- **IP / CIDR info tip**: An info button beside the IP / CIDR field explains that `0.0.0.0/0` means all sources (anyone on the internet can reach the port), that `::/0` is the same for IPv6, and how to limit access with a single address or a range.
- **Tachyon / SnappyMail admin (`/?admin`) signs in with the panel owner account**: The webmail admin form now verifies against the CPN panel owner (bootstrap admin) instead of a separate local `admin` login. Use the owner username, the same panel password, and the authenticator (or backup) code when 2FA is enrolled. **Owner only**: normal panel users, resellers, and ACL (sub-user) accounts are always denied, as are disabled owners, owners who must change their password, passkey-only owners (the admin form has no passkey step; enroll TOTP), and owners who still have to enroll required 2FA. Mailbox IMAP login for regular webmail is unchanged. Implementation: a loopback-only `POST /api/internal/tachyon-admin/verify` (shared token in `/var/lib/cpn-webmail/admin-bridge.json`, mode 0640 group `cpn-webmail`, rejects proxied requests, constant-time token compare) reuses the panel PBKDF2 hash and MFA store, with its own rate-limit namespace and audit entries (`auth.webmail_admin.login` / `auth.webmail_admin.fail`, no secrets). Webmail heal patches each installed `ActionsAdmin.php` (PHP lint first, backup kept as `*.cpn-bridge-orig`, re-applied after webmail upgrades) and fails closed when the config exists but is invalid. Escape hatch: create `/var/lib/cpn-webmail/admin-bridge.disabled` and re-run webmail heal to fall back to the local webmail admin login. Panel copy on Email > Webmail and Email > Change Password now states the owner-only rule.
- **GitHub links on update notifications**: "Panel upgrade completed" (commit and tip upgrades) now carries a "View commit <sha>" link to the commit on the configured update source repo (official repo or the fork set under Update source), plus "View changes" (previous..new compare) when the previous commit is known. Release-package upgrades link to the release tag. Links are validated (`https://github.com/<owner>/<repo>/...` only, hex SHA or safe tag), escaped in the bell list, and open in a new tab with `target="_blank" rel="noopener noreferrer"`. The notification JSON gains `kind` and `links`.
- **CPN Settings with update notifications toggle**: `/settings` has a new "CPN Settings" card with an "Update notifications" checkbox (per panel user, stored in the user prefs, default on). Turning it off stops new upgrade-completed notifications for that user and removes the ones already listed; upgrade failures and other notification types are unaffected. Save route: `POST /settings/cpn-settings`.
- **Apache PHP on PHP Configurations**: `/server/php/configs` gains an Apache / httpd PHP control beside the LiteSpeed lsphp host default. Preference is stored in `/var/lib/cpn/php-apache-default.json`. On lsphp hosts CPN prefers Remi parallel packages (`php86-php`, and siblings) so Apache PHP can change without fighting lsphp opcache paths. Basic/Advanced editors honor `runtime=apache` so saves do not overwrite LiteSpeed php.ini. When httpd is missing, the control is disabled with a System Repair heal path (`httpd`).

## [1.4.12] - 21/11/2026

Patch release after v1.4.11. Mail and webmail hardening: OpenDKIM plus SPF/DKIM/DMARC defaults, Cloudflare DNS publish, virtual-alias/MX fixes, light email heal on install/upgrade, Tachyon folders/Auth-Results/Sieve/notifications, and host-site release version display (#703 to #717).

### Added

- **Light email heal on install and upgrade (#717)**: When the mail stack is present, install and upgrade run a CyberPanel-style light heal (not heavy Reset Email every time) so OpenDKIM, milters, and related mail paths stay coherent after package updates.
- **Mail auth Cloudflare DNS on Email Start / DKIM ensure (#713)**: SPF, DKIM (`default._domainkey`), and DMARC (`_dmarc`) now publish via `provision_mail_dns` not only on website create / `site ready`, but also on Host Email Start and DKIM Manager Ensure for every known local-mail apex. Soft-skips with a clear message when `/var/lib/cpn/cloudflare.json` has no token. CLI: `cpn mail publish-dns --domain <apex>` or `--all`. Upsert planner unit-tested (create vs update vs placeholder skip). Operator note: `to-do/MAIL-AUTH-CLOUDFLARE-DNS.md`.
- **OpenDKIM by default for Host email (#710)**: `panel_ops_opendkim` installs OpenDKIM when missing, copies keys into `/etc/opendkim/keys` (SELinux-safe), syncs KeyTable/SigningTable from `/var/lib/cpn/dkim` (preserves classic CyberPanel rows), wires OpenDKIM listen as `inet:8891@localhost` and Postfix milters as `inet:127.0.0.1:8891`, and runs from Email stack start, mail backend heal, DKIM Manager ensure, and local-mail `site ready` / domain create. SPF plans include `ip4:` when the host public IP is known (still `a mx`, no invented includes). DMARC starter remains `p=none` with `rua=mailto:dmarc@<domain>`.
- **Sidebar session countdown (#703)**: Panel sidebar shows remaining session time below Uptime (12-hour absolute TTL from login).
- **Host site release version from GitHub (#704)**: `cpn.newstargeted.com` landing resolves the displayed version from GitHub Releases (cached), with a local fallback.
- **MFA CLI documentation (#707)**: Documents complete MFA, TOTP, and passkey CLI commands.

### Fixed

- **Tip upgrade rustup heal**: When `cargo` is missing, rustup-init now uses `.output()` (drains stdout/stderr into `/var/log/cpn/panel.log`), real retries with backoff, `-y --default-toolchain stable --profile minimal`, a sane PATH for the systemd panel environment, chmod on the init script, and a post-install cargo check. Misleading "will retry" without a retry loop is gone. Warns when `cc`/`gcc` is missing so source builds fail with a clear next step.
- **Tachyon Auth UI SPF/DKIM/DMARC "none" (#714)**: OpenDKIM now sets `AlwaysAddARHeader` + `AuthservID`; Postfix `smtpd_milters` keeps OpenDKIM and appends rspamd `:11332` when rspamd is active so Authentication-Results includes SPF/DKIM/DMARC for Tachyon. Rspamd heal syncs Redis `requirepass` (no secret logging), emits milter Auth-Results headers, raises `task_timeout`, and disables antivirus when clamd is not listening (prevents milter EOM stalls that dropped Auth-Results).
- **Tachyon / SnappyMail new-mail notification `%count%` (#715)**: Norwegian (and any locale) `NEW_MESSAGE_NOTIFICATION` that used lowercase `%count%` left the literal placeholder in browser push toasts. `i18n(..., { COUNT })` only replaces `%COUNT%`. Heal on webmail install/runtime and loopback heal normalizes the token in `**/app/localization/*/user.json`.
- **Tachyon/SnappyMail Sieve shortLogin (#716)**: install, upgrade, and webmail heal now set domain `Sieve.shortLogin` to the same value as IMAP/SMTP shortLogin (never leave Sieve false when IMAP shortLogin is true). Also provisions apex and `mail.<apex>` domain profiles so Filters ManageSieve auth matches mailbox login.
- **Dovecot Sieve install on EL (#712)**: try `dovecot-pigeonhole` / `dovecot23-pigeonhole` / `dovecot24-pigeonhole` one package at a time (a combined `dnf install` fails when any alias is missing). Soft-skip ManageSieve when no pigeonhole package exists so Roundcube/IMAP mail install can finish.
- **OpenDKIM on EL9/10 (#712)**: enable EPEL + CRB/PowerTools and install `libmemcached` before OpenDKIM so EPEL `opendkim` can resolve `libmemcached.so.11` in containers and minimal hosts.
- **Tachyon / SnappyMail system folders on CyberPanel namespaces (#711)**: detect Dovecot `prefix = INBOX.`, create/subscribe `INBOX.Sent` / `INBOX.Drafts` / `INBOX.Junk` / `INBOX.Trash` / `INBOX.Archive` via doveadm (including `/home/vmail`), and pre-fill Tachyon `settings_local` with those IMAP full names. Migrates empty or CPN bare defaults (`Sent` to `INBOX.Sent`) via `.cpn-system-folders-v2`; leaves custom mappings (for example `INBOX.Spam`) alone so compose is not stuck on "Select system folders".
- **Virtual-alias clash with classic mailbox domains (#709)**: avoid Postfix virtual-alias / MX conflicts on domains that already host classic virtual mailboxes.
- **Mail Client Configuration domains (#708)**: Host email / mail client settings use real website domains (no placeholder apex).
- **Skip local mail provision when mailbox disabled**: do not locally provision mail paths when the mailbox is disabled.

## [1.4.11] - 21/11/2026

Patch release after v1.4.10. CyberPanel coexistence migration, classic mail import and webmail loopback fixes, OLS WebAdmin proxy and HTTPS SNI, LiteSpeed license ops, PHP 8.6 defaults, login and upgrade resilience, and SSH MOTD public IP (#694 to #702, #697, #698, #699, #700, #701, #702).

### Added

- **CyberPanel migration installer path (#698)**: Detects coexistence with a classic panel install and guides migration with installer and coexistence fixes.
- **LiteSpeed Enterprise license ops (#697)**: Server → LiteSpeed plans shows license status (`serial.no` / `license.key` / `trial.key`), applies serial with `lshttpd -r`, accepts pasted `license.key` (mode 600 + backup), refreshes license, and requests trial.key. Safe LSWS restart after apply. Helpers in `src/litespeed_license.rs` with unit tests.
- **CyberPanel → CPN → AlmaLinux 10 checklist (#697)**: `cpn panel-migrate checklist` plus migrate UI hints (`classic` = CyberPanel). Operator gap doc: `to-do/CYBERPANEL-308-TO-CPN-MIGRATION.md`.
- **OLS WebAdmin proxy and HTTPS SNI (#695)**: Session-gated `/ols/` reverse proxy to loopback WebAdmin; phpMyAdmin and webmail mounts hardened; OLS HTTPS listener maps avoid stealing site SNI on post-migration hosts.
- **Operator docs**: `to-do/PERF-KRAO-INVESTIGATION.md` (slowness findings) and `to-do/SOCIAL-OAUTH-LOGIN.md` (OAuth login scaffold plan).
- **Stack upgrade**: `upgrade_stack` refreshes installed LiteSpeed `lsphp82` through `lsphp86` (plus Remi php/php-fpm and common extensions) so every series gets security patches without hardcoded patch pins.
- **SSH MFA enroll documentation (#701)**: Documents `enroll-url` for additional passkeys and Windows Hello.

### Changed

- **PHP 8.6 preferred on EL9/EL10 (#697)**: Install default is Remi `php:remi-8.6` (fallback 8.5 -> 8.4 -> 8.3 -> 8.2). EL8 stays on Remi 8.2. CLI/web installers, `MANAGED_BRANCHES`, lsphp maps (`lsphp86`), cron/wp-cli binary candidates, and `upgrade_stack` now cover the 8.6 series. Webmail PHP max stays 8.5 until SnappyMail/Tachyon/Roundcube confirm 8.6. See `to-do/PHP-INSTALL-DEFAULT-86.md`.

### Fixed

- **Classic virtual mail import (#700)**: Import classic virtual mailbox registry into CPN mail inventory and align Tachyon `shortLogin` with full-address IMAP login.
- **Webmail loopback port (#699)**: Relocate webmail loopback binding when host port `:8080` is already taken.
- **SSH MOTD banner (#702)**: MOTD shows the server public IP in the SSH banner; panel login URL no longer points at loopback.
- **Login service gate perf (#694)**: Stale-while-revalidate for cached health probes; probe timeout fail-open with banner instead of blocking sign-in; fewer stalls on `/login` and `/api/login/services`.
- **Dashboard activity (#694)**: Dashboard activity feed and login service gate improvements.
- **Email client settings hostnames**: Mail Accounts client configuration uses each mailbox domain (multi-domain cards); onboarding hostname no longer overrides unrelated tenant domains.
- **Login 2FA passkey UX**: `/login/2fa` clarifies Windows Hello and security keys; auto-starts WebAuthn on page load with button fallback; TOTP form still shown when both factors are enrolled.
- **Automatic updates Check now**: Version Management no longer shows "permission denied" when GitHub rate-limits release fetches (HTTP 403 in the error text). `cpnFriendlyFetchError` only maps panel auth `HTTP 403` responses, and dry-run checks prefer cached releases when the live GitHub API is throttled.
- **Commit / tip upgrade resilience**: Resolving `stable` (or another branch) no longer hard-fails on anonymous GitHub commits API HTTP 403. The panel tries token-backed API, last-good commit cache, `git ls-remote`, and raw `.cpn-git-sha`, then Actions binaries, matching release packages, and source build with download retries. Failures roll back `/usr/bin` binaries when possible, clear maintenance mode, and end with one `FAILED (job)` line plus next-step hints (token, retry, or release upgrade).

## [1.4.10] - 11/11/2026

Patch release after v1.4.9. CRA audit trail and release SBOMs, Phase 1b dependency hygiene, WebAuthn 0.6, Version and dashboard UX polish, legacy lab cookie guard, and audit category fixes (#652 to #654, #656, #666, #667, #668).

### Added

- **Phase 2a panel audit trail (#654)**: Settings expose a searchable panel action log with category filters, export, and coverage for authenticated mutations. Deny-by-default auditing remains; non-essential UI preference routes honor the `ui` opt-out.
- **CRA release artifacts (#653)**: Official `v*` builds attach CycloneDX SBOMs (`cpn-installer.cdx.json`, installer UI, Panel), `cpn-security-release.json`, and a `cra-release-audit-gate.sh` pass on critical/high `cargo-audit` and npm findings before publish. Coordinated vulnerability disclosure policy docs and public security advisory surfaces ship with this line.

### Changed

- **WebAuthn 0.6 (#656)**: `webauthn-rs` 0.6.2 with the current discoverable authentication API; vendored `crypto-glue` patch for upstream RSA audit alignment.

### Fixed

- **Version Management save feedback (#666)**: Upgrade, downgrade, commit, and auto-update saves show a green success notice instead of failing silently.
- **Dashboard Save visibility (#667)**: The overview **Save** button stays hidden until **Edit overview** is active, matching the edit-lock pattern from v1.4.7.
- **Concurrent lab panels (legacy cookie guard, #668)**: When the browser sends an explicit `Host` port (`localhost:2087` vs `:2092`), CPN no longer accepts unscoped `cpn_panel_session` / MFA / login-return / install-token cookies, and redirects to sign-in expire those legacy names. This stops a stale pre-1.4.9 cookie from one NAT port from blanking or hijacking another lab panel on the same loopback host. Use the same hostname for both labs (`localhost` or `127.0.0.1`, not mixed). Version Management sessionStorage cache keys are port-scoped; the Panel auth helper matches the same rule.
- **CRA audit route categories**: Database, FTP/SFTP, DNS, automatic update, panel notification, and UI preference mutations use stable audit actions and intended categories instead of `other`.
- **Phase 1b GitHub security (#652)**: Clear Dependabot and CodeQL findings in the panel stack (for example installer-ui `minimatch` and `zod`).

## [1.4.9] - 07/11/2026

Patch release after v1.4.8. Fail2Ban ban management, SPA tab navigation, async login with fade, live dashboard gauges, checkbox/switch styles, MOTD ASCII N fix, and port-scoped lab session cookies (#627, #617 to #619, #621, #645 to #649).

### Added

- **Fail2Ban ban management (#627)**: `/security/fail2ban` lists banned IPs per jail with search and jail filter, and admins can unban with confirmation. JSON APIs `GET /api/security/fail2ban/bans` and `POST /api/security/fail2ban/unban` use argv-only `fail2ban-client` (validated jail/IP, no shell), CSRF, admin ACL, and `security.fail2ban.unban` audit rows. Graceful when Fail2Ban is missing or stopped.
- **Panel SPA tab navigation (#617)**: Sidebar and in-panel same-origin links swap `.panel-main` via fetch + History API (URL, Back/Forward, keyboard focus, polite live region) without a full document reload.
- **Async login JSON (#618) / login fade (#619)**: `POST /login` accepts `Accept: application/json` and returns `{ok,error,redirect,fade}` without a form-document round trip on failure. Successful sign-in fades out the login view (honors `prefers-reduced-motion`) then fades in the panel.
- **Live dashboard gauges (#621)**: Authenticated `GET /api/dashboard/metrics` plus client polling (5s, exponential backoff, pause when the tab is hidden) updates CPU/RAM/Disk gauges without a full page reload. Shows last-updated time and a stale state on disconnect. Minimalist mode disables polling.

### Changed

- **Checkbox style C + switch style D (#649)**: Panel forms use Option C checkboxes and Option D switches panel-wide for consistent interactive controls.

### Fixed

- **CPN MOTD ASCII N**: Restore the missing underscore on the letter **N** in `packaging/cpn-motd.sh` so the banner matches C/P weight.
- **Port-scoped lab session cookies (#645)**: Auth cookies (`cpn_panel_session`, MFA pending, login return, install token, locale) include the browser `Host` port when present (`cpn_panel_session_2092`), so concurrent lab panels on the same loopback host (for example AlmaLinux `:2087` and Ubuntu `:2092`) keep independent logins. Production hosts without a port in `Host` keep the unscoped base name; legacy unscoped cookies remain readable for one upgrade cycle.

## [1.4.8] - 06/11/2026

Patch release after v1.4.7. Owner automatic updates (default ON, All newer releases, Owner can toggle off), panel host aliases for multi-hostname MFA, tip Node heal / SHA stamp, and actix/pulldown cargo-audit patches (#628, #629, #642, #643).

### Added

- **Owner automatic updates**: Version Management (`/settings/version`) adds an **Automatic updates** block (**enabled by default** on new installs / missing config, strategy **All newer releases**). The panel Owner can turn it off at any time; an explicit saved OFF is never overwritten by seeding. Optional security-looking tags/titles mode remains available (best-effort keywords: CVE, GHSA, security, secfix, advisory) but is not the default. When armed, the panel uses the same package upgrade path as Upgrade to latest release (maintenance page, guest-matching RPM/DEB preferred, MFA and sites/docker/mail/accounts/plans preserved). Config: `/var/lib/cpn/auto-upgrade.json`. APIs: `GET/POST /api/auto-upgrade`, dry-run `POST /api/auto-upgrade/check` with `apply: false`. Interval default 6 hours (`CPN_AUTO_UPGRADE_INTERVAL_SECS`).
- **Automatic update schedule jitter and countdown**: Background checks use per-install jitter (stable offset from install UUID, up to 45 minutes or one quarter of the interval) on top of the configured interval so panels do not hammer GitHub in sync. `next_check_at_unix` is stored in `auto-upgrade.json`. Version Management shows a live countdown when automatic updates are on (hide via Settings overview display preference). Upgrades still apply only when a newer installable release exists.
- **Panel host aliases (multi-hostname, one install)**: `cpn network add-host-alias|remove-host-alias|list-host-aliases|clear-host-aliases` stores extra reverse-proxy hostnames in `/var/lib/cpn/panel_host_aliases.json`. Aliases join the Host/Origin allowlist and WebAuthn allowed-origin list while `panel_public_url` / `panel_hostname` stay the primary URL for emails and MOTD. Passkeys remain RP ID / origin scoped: enroll on one primary HTTPS hostname (or re-enroll per unrelated hostname); TOTP works across aliases on the same install. See `docs/MULTI-HOSTNAME-MFA.md` and `docs/CLI.md`.

### Fixed

- **Tip upgrade Node heal / SHA stamp**: Commit source builds no longer fail when distro Node 16/18 is ahead of a modern Node on PATH (Vite 8 / `styleText` needs Node `>=20.19`). Rustup cargo and `/usr/local` npm are preferred; tip jobs detect Node before `npm run build`, auto-install Node 22 LTS under `/usr/local` when needed, retry the UI build once, and only fail after heal+retry. Matching release-package tip fallback stamps `CPN_BUILD_SHA` via temp+rename so a running `/usr/bin/cpn-installer` does not hit Text file busy.
- **cargo-audit actix / pulldown**: Bump `actix-web` to 4.18.2 (`actix-http` 3.20.3) and `pulldown-cmark` to 0.13.6 for RUSTSEC-2026-0446, 0447, 0448, 0455, and 0433.

## [1.4.7] - 01/11/2026

Patch release after v1.4.6. Panel HTTPS front on first install, login health gate fail-closed, sub-users, notifications inbox plus toast severity and remote broadcast, phone-home registry, Manage user UX, dashboard Edit overview lock, and `cpn password` account naming (#613 to #616, #622 to #626).

### Added

- **Sub-users (ACL secondary logins)**: Panel owner manages `/account/users/sub-users` to create secondary accounts with selected section capabilities. Sub-users reuse sidebar visibility ACL and site ACL (`all_owned_by` parent). They manage the owner's panel within that scope; Reseller Center stays the separate multi-tenant hierarchy. Website/sub-domain create and WordPress create-if-missing assign sites to the parent owner via `resource_owner_for()`.
- **Remote notification broadcast**: `POST /api/nt/notifications/broadcast` accepts HMAC-SHA256 signed JSON from News Targeted (`api.newstargeted.com`) to push inbox items to all panel accounts or a username list. Config at `<data dir>/notifications/remote-push.json` (disabled by default). Replay nonces, timestamp skew, per-minute rate limit, optional AES-256-GCM body, and `panel.notifications.remote` action-log rows. Existing GET / mark-read / session self-push routes are unchanged. See `docs/REMOTE-NOTIFICATIONS.md`.
- **Phone-home registry client**: periodic HMAC registration to `POST https://api.newstargeted.com/api/cpn/phonehome/register` so creator broadcasts can reach all installs. Stable `install_id` under `/var/lib/cpn/phonehome/`, CLI `cpn network phone-home --on|--off|--now|--status`, background daily worker, and automatic remote-push enablement when the API issues `push_hmac`. Opt-out is local and best-effort remote. See `docs/REMOTE-NOTIFICATIONS.md` and `docs/PHONEHOME.md`.

### Changed

- **Login health gate fails closed when probes are unconfirmed**: `/login` and `/api/login/services` still block when MariaDB or the web stack are known unhealthy. On probe timeout they reuse a recent confirmed-ready cache (stale-while-revalidate); without that cache, sign-in stays disabled with a clear "wait and try again" banner instead of inviting login. Recovery remains `CPN_LOGIN_SERVICE_GATE=0`. TCP-first MariaDB/OLS checks cut false timeouts on reverse-proxy hosts where the panel listens on loopback.
- **Panel HTTPS on first install**: When a panel hostname is set at install (CLI prompt, `--panel-hostname`, or `cpn network set-hostname`), CPN configures the selected web server (OpenLiteSpeed, nginx, or Caddy) as a reverse proxy from `https://hostname` on port 443 to the plain-HTTP listen port (default 2087), issues Let's Encrypt when public DNS is ready, and sets `panel_public_url` to `https://hostname`. Operators can also run `cpn network enable-https` or Security > Hostname SSL > Enable HTTPS hostname. The listen port never speaks TLS; `https://IP:2087` is unsupported and no longer implied.
- **Domain-only vs Domain + IP backup**: After HTTPS proxy setup, CPN defaults to Domain-only (loopback bind). Owners can enable Domain + IP backup (`cpn network set-ip-backup --on` or Settings > Change Port) to keep plain HTTP on `SERVER_IP:listen_port` as emergency access when DNS fails. MOTD and `cpn panel url` show the HTTP backup URL only when enabled; never `https://IP:port`.
- **Notification toast severity**: Panel inbox items expose optional `severity` (alias `level`: `error` | `warning` | `success` | `info`). Missing values are inferred from category and title keywords. Bell popover renders dark tinted toast bars with icon tiles and dismiss (mark read). `POST /api/panel/notifications` accepts `severity` / `level`.

### Fixed

- **`cpn password` names the account it resets**: Before prompting and after success the CLI prints the target username (`password updated ok for user '...'`). With no `--username`, a single configured account (normally the bootstrap primary administrator) is still the default; when more than one account exists, `--username` is required so the wrong login is not reset silently. Same confirmation on `cpn account passwd`.
- **Notifications inbox auto-fill**: high-value panel events push into the existing per-account store (`/var/lib/cpn/notifications/<user>.json`) with short title/body and categories `ssl`, `plugins`, `panel`, and `generic`. Wired for SSL renew/fail/expiring, plugin install/uninstall, panel upgrade/version completion, and site create/delete.
- **Manage user modal contrast**: List Users manage dialog uses theme `--canvas` / `--ink` tokens (not undefined `--panel`) with readable dark and light label, muted, and form control colors on Account / Security / Other tabs.
- **Edit user without target 2FA**: mandatory MFA enroll remains for the bootstrap panel owner's dashboard use only. Secondary accounts are created without `totp_required`, and owners can Save details for users who have not enrolled 2FA.
- **Dashboard Statistics stay non-interactive until Edit overview**: overview gauges and widgets are not clickable until the signed-in user enters Edit overview, so accidental navigation from the dashboard is avoided.

## [1.4.6] - 25/10/2026

Patch release after v1.4.5. Docker Hub guest hardening (no world-writable data dirs, Hub Compose, explicit privileged opt-in) and site package quota plus docroot ownership fixes from #595 and #596.

### Added

- **Hub Compose without local build**: `docker-compose.hub.yml` runs pre-built `master3395/cpn-installer` tags (set `CPN_HUB_IMAGE` for Ubuntu or AlmaLinux 10). Optional OLS bind overlay: `docker-compose.hub.lsws.yml`.

### Changed

- **Site docroot ownership on create**: New website and sub-domain document roots (`public_html`) are chowned to the preferred web runtime user (`nobody` / `apache` / `nginx` / `www-data`) so PHP can write uploads. Site home and parent directories stay `root:root` mode `0755` for OpenSSH SFTP chroot. Never uses world-writable modes.
- **Package website vs sub-domain counting**: Dashboard and quota usage treat **Websites** as apex/main sites only. Nested FQDN sites count under **Sub-domains**. Alias hostnames count under **Alias domains**.
- **Docker Hub guest hardening docs**: `docs/DOCKER-DATA-LAYOUT.md` documents that `/usr/local/lsws`, mail config/queues, and OS account files are outside the default binds; security section states remaining systemd trade-offs (`SYS_ADMIN`, unconfined AppArmor/seccomp, rw cgroups) without claiming app-container isolation.

### Fixed

- **Sub-domain and alias package quotas on create**: Creating a nested site now enforces the package `subdomains` limit (and FQDN flag). Adding a domain alias enforces `alias_domains`. Previously those fields were shown on the dashboard but not checked at create time.
- **No world-writable Docker data dirs**: `scripts/docker-run.sh` and install examples use mode `0755` only (never `chmod 777`). Privileged mode is explicit opt-in via `CPN_DOCKER_PRIVILEGED=1` with no automatic privileged retry.
- **Docker matrix and OS docs match Hub hardening**: `tests/docker-matrix.sh` no longer auto-falls back to `--privileged` (same `CPN_DOCKER_PRIVILEGED=1` opt-in). AlmaLinux 8/9/10 local path and Ubuntu 26.04 Hub Compose share 0755 / reduced-caps guidance in `docs/OS-SUPPORT-MATRIX.md`, INSTALL, hub-overview, and Dockerfiles.

## [1.4.5] - 19/10/2026

Patch release after v1.4.4. Panel migrate from `dev` is on `stable`, the default install download size is documented, and Rust plus Panel dependencies are refreshed.

### Added

- **Default install download size**: `docs/INSTALL-FOOTPRINT.md` records the measured package size from the v1.4.4 GitHub Release assets (about 7.3 MiB for the Enterprise Linux RPM, about 6.8 MiB for the deb). README and INSTALL link to it.
- **Migrate another panel**: Server page `/server/panel-migrate` and `cpn panel-migrate detect|plan|apply|wipe|checklist` find a hosting panel already on this machine, copy websites into CPN docroots, import databases when the MariaDB client is present, and copy mail and DNS zones on a best-effort basis. Panel users are listed in the verify report and are not created as CPN accounts. After a verified copy, wipe removes that panel's install prefix and the duplicate files named in the report. Shared MariaDB, the web server, and mail stay. A site that already uses the CPN docroot is kept in place. Ajenti, and Webmin when Virtualmin is absent, stay "detected, inventory not mapped yet" until a site layout is present. CyberPanel is id `classic`.

### Changed

- **Dependency refresh**: actix-web 4.17.0, tokio 1.53.3, sha2 0.11.1, serde_json 1.0.154. Panel: next 16.4.2, eslint-config-next 16.4.2, react 19.3.1, react-dom 19.3.1 (peer aligned), lucide-react 1.58.0, eslint 10.13.0, @typescript-eslint/parser 8.71.2. Installer UI: react 19.3.1, react-dom 19.3.1, lucide-react 1.58.0, motion 14.3.0, simple-icons 16.35.0.

### Fixed

## [1.4.4] - 16/10/2026

Patch release after v1.4.3. In-panel Documentation and User Panel Store wording, Plugin Store Backup/Host empty-state clarity, tip-upgrade release-package fallback, tip installs without `/usr/local/bin` shadows, and non-blocking Docker Hub overview sync.

### Added

- **In-panel Documentation**: Sidebar **Documentation** (`/docs`, alias `/documentation`) for all signed-in users. Browse and search Markdown manuals bundled from repo `docs/` (INSTALL, CLI, SUPPORT, Host/Site, User Panel plugin scope, RELEASES, OS matrix, upgrade maintenance, and related). Images under `docs/images` serve at `/docs/images/...`. Policy lists (`blocked-passwords.txt`, `reserved-usernames.txt`) stay out of the browser.

### Changed

- **Plugin Store install target label**: Operator-facing **CPN only** is renamed to **User Panel** (pills, help text, Installed section, badges, action-log labels). Internal ids and URLs stay `target=cpn` / `cpn-only` / category `CPN` so existing bookmarks and install routes keep working.

### Fixed

- **Plugin Store Backup / Backups empty grid**: `backupDestinations` is Host-scoped, so Install target Site + category Backup(s) correctly shows zero site packages. Store now aliases Backup ↔ Backups (one category chip), and the Site empty state hints to switch Install target to Host for Backup Destinations.
- **Tip upgrade release-package fallback**: When a tip SHA has no guest-matching GitHub Actions binary, tip upgrade can install the newest matching Release RPM/DEB when Cargo version matches and the tip is binary-neutral (docs/CI-only) over the tag, instead of always building from source.
- **Tip upgrade no `/usr/local/bin` shadows**: Tip and Actions installs write only to `/usr/bin`; legacy local overrides remain removable via post-upgrade cleanup and `cpn doctor --heal`. Staging cleanup is documented in `docs/PANEL-UPGRADE-MAINTENANCE.md`.
- **Docker Hub publish overview sync non-blocking**: The `Sync Docker Hub repository overview` step in `.github/workflows/docker-hub.yml` warns and continues on Hub API login/PATCH failures (including HTTP 403) so a description-only sync cannot red-X a job after `almalinux9` / `almalinux10` / `ubuntu26.04` images are already live. No v1.4.3 re-cut.

## [1.4.3] - 15/10/2026

Patch release after v1.4.2. Feature gap slice (Docker apps, LIVE backups, site Apps, CSF/malware, incremental/Apache/bandwidth), remote backup destinations gated behind Host plugin `backupDestinations`, and login MariaDB/web health gate no longer flaps under lab load.

### Added

- **Feature gap slice**: Docker exec CSRF + owner ACL; one-click n8n/Hermes Agent on `/docker/apps`; LIVE Google Drive / remote SFTP / S3 backup destinations (secrets mode 600); Mautic and Joomla site Apps; optional CSF Services status; ClamAV docroot malware scan without LLM keys; restic incremental jobs; optional Apache handler toggle; `cpn bandwidth-reset` (`0 0 1 * *`) and `sql/0009_backup_incremental_meta.sql`.
- **Docker Active Containers search and pagination**: `/docker/list` and local images on `/docker/images` support search, per-page size (default 10; 5/10/25/50), and go-to-page controls so large host inventories stay usable on desktop and mobile.

### Changed

- **Backup destinations Host plugin**: Google Drive, Remote SFTP/SCP, S3-compatible, and Incremental UIs require the free Host plugin `backupDestinations` from the Plugin Store (feature flag `backup-destinations`). Create, Restore, Schedule, and local Destinations remain core and always LIVE.
- **Docker Owner column**: Host-managed or system containers show **Host** (not `CPN` / `System`). Account-owned rows keep the account name; unlabeled CLI containers stay **Unassigned**.

### Fixed

- **Login MariaDB/web health banner flapping on busy labs**: The login service gate cache TTL is 30s (was 3s) and the eval budget is 4s (was 1.8s), with outer `/api/login/services` and POST `/login` timeouts at 5s. On probe timeout the gate returns the last ready status (stale-while-revalidate) instead of always injecting the timeout warning. The login poll JS clears the notice when ready with no warnings, only shows the timeout banner after repeated poll failures, and resets a stuck "Signing in..." button on `pageshow` / `visibilitychange` and delayed redirects.
- **Docker Hub `ubuntu26.04` Scout Critical/High (Go stdlib)**: Hub Scout on digest `ba4691ca03a6` reported 2 Critical / 8 High / 3 Other against `golang/stdlib` `go1.26.7` embedded in Canonical Pebble (`/usr/bin/pebble`) from the rockcraft `ubuntu:26.04` base (layer 0). Alma tags stay clean because they do not ship Pebble. `docker/Dockerfile.ubuntu` now purges Pebble (apt package when present, plus binary/paths) before installing systemd; Hub smoke asserts `/usr/bin/pebble` is absent. Fix version for those CVEs is Go 1.26.9 if a future base still needs Pebble. Optional rebuild: Actions `Docker Hub publish` workflow_dispatch with `os_tag=ubuntu26.04`. No v1.4.2 re-cut.
- **Docker list image/tag accuracy**: When Docker/Podman `ps` returns an empty, `<none>`, or ID-only image field, `/docker/list` resolves the real image reference via bounded `inspect` so rows no longer show Unknown for local containers. Local image listing also requires a live engine and surfaces stderr on failure. Manage Images stays on `/docker/images` with a count link from the containers page.

## [1.4.2] - 10/10/2026

Patch release after v1.4.1. Reseller Center goes LIVE (hierarchy, quotas, branding, stats, and a Users list tab), tip-upgrade no longer false-fails on Compiling thiserror, source tip builds cap CARGO_BUILD_JOBS from free RAM, and MariaDB CLI helpers redact account passwords for CodeQL cleartext-logging.

### Added

- **Reseller Center LIVE (`/account/users/reseller`)**: Replaces the scaffold tile with v1 multi-tenant reseller hierarchy. Owner/admin can promote/demote resellers, set pool quotas (websites, mailboxes, databases, FTP, storage MB, bandwidth MB; `0` = none, `-1` = unlimited), assign/unassign child users, and manage branding (display name, tagline, logo URL, primary color). Resellers see only their own pool and children, create child users under themselves, and edit their branding. List Users is ACL-jailed to self + children for resellers. Hub tile and Users sidebar entry are LIVE and hidden from plain users. POSTs require CSRF (HMAC hour token) plus same-origin checks. Store: `/var/lib/cpn/resellers.json` (mode 600); account fields `role` / `parent_reseller` (serde defaults). Migration `0008_reseller_center`. Modules: `panel_reseller.rs`, `panel_reseller_quota.rs`, `panel_reseller_csrf.rs`, `panel_hub_pages_reseller.rs`, `panel_hub_routes_reseller.rs`.
- **Reseller Center tabs**: `/account/users/reseller` uses Overview / Resellers / Users / Quotas / Branding pill tabs (Plugins/Design Store style, readable dark and light) with `?tab=` deep links. Overview keeps the Total Users / Total Websites / Resellers stats cards; the Users tab lists ACL-scoped reseller/child accounts with search, role/parent/status filters, and pagination (default 5); manage forms, pool edits, and branding each live on their own tab. PRG redirects return to the matching tab. New module `panel_hub_pages_reseller_tabs.rs`.

### Changed

### Fixed

- **Version tip-upgrade false `FAILED Compiling thiserror`**: Cargo progress lines whose crate names contain the substring `error` (for example `thiserror` / `thiserror-impl`) were misclassified as failures and shown as `FAILED` in the Version installer log even when the build finished with `DONE`. Tip stderr classification is now cargo-aware (progress lines stay info; real `error:` / `could not compile` / SIGKILL lines stay failures). On a real cargo failure the last stderr lines are appended to the failure message, and SIGKILL / exit 137 gets an OOM hint. Source tip builds set `CARGO_BUILD_JOBS` from free RAM (capped) to reduce OOM kills on 4 to 8 GB labs. Actions artifact lookup also accepts guest-matching Release packages (`cpn-rpm-elN`, `cpn-deb-release`) when tip binaries are absent, with clearer logs when runs exist but nothing matches.
- **MariaDB CLI helpers never echo account passwords (CodeQL `rust/cleartext-logging`)**: The database ensure path used by host packages (SOGo, SnappyMail-family contacts, phpMyAdmin defaults) and the `cpn apps install` / `--ensure-database-defaults` CLI now wraps the account password in a `DbSecret` type that cannot be formatted (no `Display`, redacting `Debug`); the only output is the escaped SQL literal placed in the statement. `mariadb` / `mysql` client stderr is scrubbed before it is embedded in any error (`IDENTIFIED BY '...'`, `PASSWORD('...')`, `USING '...'` payloads become `'[redacted]'`, error codes and messages are kept, 400 character cap), and success messages are built from the validated database name, user, and host list only. Resolves the three open high alerts on `src/cli_apps.rs` and `src/cli_maintenance.rs`. New module `panel_ops_db_secret.rs` with unit tests for the redaction and the secret wrapper. No behavior change for successful installs.

## [1.4.1] - 10/10/2026

Patch release after v1.4.0. SOGo groupware host package goes LIVE (with an EL10 runtime shim and CalDAV/CardDAV through the panel), upgrade jobs clean their staging leftovers, the Version installer log gains timestamps, a Done state, Copy log, and a Main Log link, Version Management adds a branch picker and estimated time remaining, every plugin card gets a thumbnail, Mr Agent surfaces PHP bridge errors, and Windows developer builds pass again.

### Added

- **Version Management branch picker (`stable` or `dev` for latest commits)**: `/settings/version` > Update source gains a **Branch for latest commits** select. `stable` (default; production: published releases and stable commits) and `dev` (pre-release testing, lab only) are always offered; other branches of the configured repo (or fork) are appended from the GitHub Branches API with a lab-only label when GitHub answers. The choice is saved beside the repo in `/var/lib/cpn/update-source.json` (mode 600, new `branch` field; files without it keep `stable`) and drives **Upgrade to latest commits**, the Update source row (`official · owner/repo · branch dev (lab)`), the `Latest commits: <branch> @ <sha>` line, the `Update available: <branch> commits are ahead` status, the installer log and maintenance page copy (`Installing dev commits ...`, `Building panel from dev commits (cargo)`), and the recorded install tag (`dev@<sha>` instead of always `stable@<sha>`). A non-stable choice shows an orange warning before and after save, and the Details row names the branch. Env override: `CPN_UPDATE_BRANCH` (legacy `CPN_STABLE_BRANCH` still honored). CLI commit targets now accept `--to stable`, `--to dev`, `--to branch:<name>`, `--to <branch>@<sha>`, a bare SHA, or `--to tip` for the saved branch; release tags are unaffected. New read-only `GET /api/version-branches` (any signed-in user; saving stays admin-only through `POST /api/version-source`, which accepts an optional `branch`). The official upstream tip comparison for forks is unchanged. New modules `releases_branches.rs` and `maintenance_api_branches.rs`.

- **Version Management installer log: timestamps, Done state, Copy log, Main Log link**: Every line of the `/settings/version` installer log now starts with a `dd/mm/yyyy HH:MM:SS` stamp (24h; stored as server UTC in `/var/lib/cpn/upgrade-session.log`, rendered in the browser's local time with the server time on hover). The log header shows a `running` / `done` / `failed` state, and each job ends with an explicit final line (`DONE Updated to ...` in green, or `FAILED (job) ...`) that names the persistent log so the transcript never trails off in the middle of a build. New **Copy log** button (clipboard API with a textarea fallback for non-secure origins) and **Open Main Log** link to `/server/logs/panel`; the toolbar names `/var/log/cpn/panel.log` as the full persistent copy. New module `panel_hub_pages_version_log_script.rs`.

- **SOGo host package is LIVE** (Email > Host packages, Plugin Store `sogo`): Install provisions SOGo groupware (webmail, calendars, contacts, CalDAV/CardDAV) from Inverse packages on AlmaLinux/RHEL 8 and 9 (`packages.sogo.nu` nightly repo via `/etc/yum.repos.d/cpn-sogo.repo`) and on Ubuntu/Debian (distro `sogo` first, Inverse `jammy`/`noble`/`bookworm` suite fallback with a signed-by keyring). CPN writes `/etc/sogo/sogo.conf` (loopback `127.0.0.1:20000`, IMAP `127.0.0.1:143`, Sieve `4190`, submission `587`, memcached), creates MariaDB database `cpn_sogo` (secret at `/var/lib/cpn/sogo/db.json`, mode 600), and mirrors Postfix/Dovecot mailboxes into a SQL user source (`sogo_users`, crypt hashes) so mailbox passwords from Change Password sign in to SOGo without a second account. The panel reverse-proxies `/SOGo/` (webmail), `/SOGo/dav/` (CalDAV/CardDAV), `.well-known/caldav|carddav`, and serves `WebServerResources` and product `Resources` from disk with real JS/CSS/font MIME types. Start/Stop/Install/Uninstall/Set as active have parity with Tachyon/SnappyMail/Roundcube (Uninstall keeps `cpn_sogo` and the secret for reinstall); `/server/services` gains a logical `sogo` row (resolves `sogod` on RPM hosts or `sogo` on deb) plus `memcached`. Installer CLI/UI SOGo option now installs instead of returning a SCAFFOLD error. Details, paths, and the OS matrix: `docs/SOGO-HOST-PACKAGE.md`.
- **Version Management estimated time remaining**: `/settings/version` shows an ETA next to the percent and status message while Upgrade to latest release, Upgrade to latest commits, Apply selected version, and Repair selected run (for example `About 4 min left`, `About 45 sec left`, `Almost done`). The estimate is a hybrid: each known stage (download, RPM/DEB install, npm, cargo build, verify) carries a typical time-left hint that is blended with the measured progress rate (hints dominate early, rate dominates late), then smoothed and rounded so it does not fake precision. It shows `Estimating time left...` for the first seconds and clears on completion, failure, or panel restart. `/api/maintenance/status` now includes `job_elapsed_secs` and `job_started_unix` while a job is busy so a page reload keeps the same clock.
- **Plugin card thumbnails (Store and Installed)**: Every plugin card on `/plugins` (Host, CPN only, and Site targets, in the Store, in Installed grid, and in the Installed table view) now shows a visual thumbnail beside the title, not only text pills. Sources in order: a catalog icon (`<icon>` / `<icon_url>` / `<logo>` in `meta.xml` or a bundled `icon.svg|png|webp` next to it, resolved to the `https://raw.githubusercontent.com/Control-Panel-Network/CPN-Plugins/...` URL, `https` only, layered over the fallback tile so a failed image still shows a visual); a bundled brand mark by plugin id (Docker, MariaDB, PostgreSQL, Redis, RabbitMQ, phpMyAdmin, Nextcloud, Roundcube, Proton, Discord, PayPal, Google Tag Manager, PM2, Contabo, Cloudflare, Dovecot, PHP, Let's Encrypt; path data from Simple Icons, CC0, self-hosted with no CDN); a glyph on a per-plugin gradient (hue derived from the id) for known ids and categories (ClamAV, Fail2ban, BIMI, MTA-STS, Mr Agent, FileGator, Security, Email, Database, ...); and lettermark initials as the last fallback. Dark-mode readable, `aria-label` / `alt` text, 56px on desktop and 48px on small screens, compact 30px variant in the table. Pagination, search, filters, and the SPA grid are unchanged (`article.plugin-card` root and `h3` title kept). New modules: `panel_plugin_icons.rs`, `panel_plugin_icons_brand.rs`, `plugins_catalog_icon.rs`; `CatalogEntry` gained a serde-default `icon` field.
- **Installed Domain / Sub-domain cards name their site**: The status line on each site-scoped card under Installed now reads `Status: ... · Site: <domain>`, so it is clear which website a plugin belongs to when several sites are listed (Installed shows every site under Domain and Sub-domain; the Store never lists installed plugins as a trailing section).

### Changed

- **Upgrade leftovers are cleaned up (UI and CLI; latest release, latest commits, apply selected, repair)**: Each maintenance job now downloads into one staging directory (`/var/tmp/cpn-upgrade-<id>` for release packages, `/var/tmp/cpn-tip-<id>` for commit builds) owned by an RAII guard, so the directory, the downloaded RPM/DEB/tarball, and SHA256SUMS are removed when the job ends, on success and on every error path (a failed cargo build no longer leaves a 200 MB source tree). Jobs that die with the process (for example a commit build interrupted by the upgrade restart) are swept at panel start and at the end of the next job: orphaned `cpn-tip-*`, `cpn-upgrade-*`, `cpn-gpg-*`, `cpn-install-*`, `cpn-release-*` dirs and `cpn-rustup-init.sh` are removed once they are older than the grace period (`CPN_STAGING_GRACE_HOURS`, default 2) and no live process has them as cwd, exe, or on its command line (a CLI `cpn-installer --upgrade` running beside the panel is left alone). Earlier per-commit cargo build dirs (`cpn-cargo-target/tip-<sha>`, about 700 MB each) are pruned after a successful commit build, keeping only the dir of the commit just installed (and, at panel start, the one matching the running binary). The sweep is allowlisted to those CPN staging names under `/var/tmp` and `tip-*` leaves under the cargo target roots; it never touches `/var/lib/cpn` (MFA keys, accounts, sites), `/etc/cpn`, `/home`, or the shared `debug` / `release` cargo dirs. New modules `upgrade_staging.rs` and `upgrade_tip_run.rs` (the commit path moved out of `upgrade.rs`).
- **Login-gate probes no longer look like a failed upgrade**: `login_service_gate: ... timed out; sign-in left open` lines are written while the panel comes back after the upgrade restart; they still go to Main Log and Error logs, but the Version page session log now drops them when no job is running and demotes them to a dimmed `note ... (transient while the panel restarts; not an upgrade failure)` while one is. Only `FAILED` prefixed lines and `[error]` lines are painted red; plain words such as "error" in a normal line are not.
- **SOGo on EL10**: AlmaLinux 10, Rocky 10, and RHEL 10 install the Inverse nightly EL9 build (Inverse publishes no `rhel/10` channel yet). The build resolves cleanly on EL10; the only runtime gap (`libsodium.so.23`) is filled from the signed EPEL 9 `libsodium` RPM (scoped repo section, `rpm -K` verified, library extracted into `/usr/lib64/cpn-sogo-compat/` with its own `ld.so.conf.d` entry; distro files untouched, removed on Uninstall). Verified on the CPN AlmaLinux 10 lab (Install, Start, `/SOGo/` login page through the panel proxy, `/server/services` row `sogo (via sogod)` Active); the card names the source and shows a short compatibility note instead of a dead-end warning. EL8/EL9 keep their own Inverse channels; Ubuntu/Debian use distro `sogo` first with Inverse `jammy`/`noble`/`bookworm` as fallback. The operator override `/var/lib/cpn/sogo/repo-override.json` (`baseurl`/`gpgkey` or `apt_line`/`keyring_url`) is honored on every OS and always wins over the built-in selection. Only Windows and EL7-or-older fail fast with a clear message. See `docs/SOGO-HOST-PACKAGE.md`.

### Fixed

- **SOGo proxy header hygiene and CodeQL findings on the promote**: The /SOGo reverse proxy now resolves the public scheme / host and the client IP from length-capped, character-checked X-Forwarded-Proto, X-Forwarded-Host, Host, and X-Forwarded-For headers (or the bound socket / TCP peer) instead of connection_info(); X-Forwarded-For is only used when it parses as an IP address, so IPv6 clients are no longer split on :. Email CSRF unit tests use per-run secrets instead of hard-coded key literals. The SOGo database access record is read through load_or_create_db_access / db_access_exists (old names kept as aliases); install and Start messages only ever carried the database name and user, never the password.
- **SOGo Install on Ubuntu 26.04 (resolute) failed on `sope4.9-gdl1-mysql`**: The apt install set hard-required the separate SOPE MySQL adaptor package, which Ubuntu 26.04 no longer ships (the adaptor lives inside `libsope1` as `GNUstep/GDLAdaptors-4.9/MySQL.gdladaptor`), so `apt-get install` failed even though `sogo` and `memcached` were available, and because Inverse publishes no resolute suite the operator saw "not available". `sogo` and `memcached` are now the required set; `sope4.9-gdl1-mysql` is installed only when `apt-cache policy` reports a candidate (Debian 12 and the Inverse nightly suites), otherwise it is skipped with a note in the Install result. The install result also warns when no `MySQL.gdladaptor` bundle is present after install. Uninstall only names packages dpkg reports as installed, so Remove no longer fails on unknown package names. EL hosts and Debian 12 / Ubuntu 22.04 / 24.04 keep their existing paths. New module `apps_sogo_apt` with unit tests for the selection logic (verified against live `apt-cache policy` output on the Ubuntu 26.04 lab).
- **SOGo CalDAV/CardDAV through the panel**: the panel catch-all only accepted GET/HEAD/POST/PUT/PATCH/DELETE, so WebDAV verbs from calendar and contact clients (`PROPFIND`, `REPORT`, `OPTIONS`, `MKCALENDAR`, `MOVE`) answered 404 on `/SOGo/dav/` even though the webmail worked. `/SOGo`, `/SOGo.woa`, and `/.well-known/caldav|carddav` are now routed to the SOGo proxy without a method guard (verified `PROPFIND` 207 Multi-Status with `current-user-principal` on the AlmaLinux 10 lab).
- **Activity log crash on UTF-8**: `sanitize_log_line` sliced log text by byte index, so any non-ASCII line (systemd's `→` in unit warnings, Norwegian `æøå`) panicked and, with `panic=abort`, took the whole panel down (seen during SOGo install on AlmaLinux 10). The sanitizer now walks chars; secrets are still redacted and long lines still truncated.

- **Mr Agent chat showed an empty `PHP bridge exited 1:` error**: `POST /plugins/float-chat` only read stderr when `panel_bridge.php` exited non-zero, but the bridge writes its `{"ok":false,"error":"..."}` payload to stdout, so the real reason (for example `Unknown provider.`, ACL, or rate-limit messages) was dropped. The route now surfaces the stdout JSON error, falls back to the first stderr line (PHP fatals), and never returns an empty message (a non-zero exit with no output explains that `php` may be missing or the plugin outdated). The panel also normalizes the float provider to `free` (or an explicit `openai|anthropic|custom|local`) instead of sending `auto`, which older mrAgent 1.4.x site installs rejected with `Unknown provider.`; newer plugin builds treat `auto` and `free` identically, so behavior is unchanged there. Pair with mrAgent 1.8.1, whose free helper answers date / time questions from the server clock without a provider key or local model.
- **Installed site cards rendered titles one letter per line**: The single-card unwrap in the Installed hub removed the first `</div>` after the grid wrapper instead of the trailing one, which left the first child block of the card unclosed so the title, badges, description, and actions collapsed into one flex row (visible as vertical letters on Domain and Sub-domain cards). Only the trailing wrapper `</div>` is removed now; a unit test guards the balanced markup.
- **Upgrade to latest commits failed with "Stamped CPN_BUILD_SHA marker was not readable back from the binary"**: The marker reader only inspected the first `CPN_BUILD_SHA=` occurrence in the built ELF. A release binary also carried decoy copies of that prefix in `.rodata` (the `inject_keep_module` format string and the parser needle literal), so depending on linker layout the first hit was followed by non-hex bytes and the real marker (and the EOF stamp) were never read. The reader now scans every occurrence and prefers a NUL-terminated 40-hex marker; the parser/stamper build the prefix at runtime so new commit builds no longer contain a decoy prefix (older first-match readers also succeed on them). Stamp readback errors now name the SHA and binary path, and the same failure is no longer logged three times. 1.4.0 release builds still run the old reader, so release users need the next release (or a one-time CLI/hot-deploy) before commit upgrades succeed on their panel.

## [1.4.0] - 09/10/2026
### Added

- **Email Proton Mail** (plugin `protonMail`): Host-scoped Plugin Store package unlocks `/email/proton` (sidebar and hub tile gated until installed). Open Proton Mail (https://mail.proton.me), operator settings (display email, Bridge host/ports, button label), and Bridge guidance. Honest external integration: CPN does not host Proton encryption or replace Tachyon as default active webmail. Bridge automation remains follow-up.
- **Webmail OpenPGP (classic PGP)**: Install/heal enables SnappyMail-family `openpgp` + `gnupg` in `application.ini` (Tachyon, SnappyMail, NextSnapMail) and Roundcube Enigma with keydir `/var/lib/cpn-webmail/roundcube-enigma` (outside the HTTP docroot). Soft-installs the GnuPG CLI when missing. Email > Webmail shows short EN+NO operator notes (Settings paths). Not Proton E2E. Details and gaps: `docs/WEBMAIL-OPENPGP.md`.
- **Plugin Store CPN-only install target**: Install target is Host | CPN only | Site. Host remains owner/admin only. CPN only installs account-scoped panel tools under `$CPN_DATA_DIR/user-plugins/<user>/<id>/` (default `/var/lib/cpn/user-plugins/`; not a public site app; `.htaccess` deny marker). Catalog `<scope>` / `<install_scope>` supports `host`, `cpn`, `site`, and combinations (`host+cpn`, `cpn+site`, `host+cpn+site`). Store and Installed cards show Host / CPN / Site badges plus Active/Deactivated. Installed hub adds a CPN only section and filter pill. Routes: `POST /plugins/install-cpn`, `/uninstall-cpn`, `/enable-cpn`, `/disable-cpn`. Settings use domain token `_cpn:<username>`.
- **Mr Agent panel setup buttons**: Plugin settings for `mrAgent` show **Run setup / Publish folder** and **Prune chat logs** (`POST /plugins/mr-agent/setup`, `POST /plugins/mr-agent/prune`). Store Install, Activate, and Enable run the same setup path (secrets + folder publish, optional `install.sh` fallback). Operator notes / CLI dump fields are hidden and stripped on save. SSH `install.sh` remains docs-only.
- **Mr Agent host policy**: Panel owner toggles on `/plugins/mr-agent` (`POST /plugins/mr-agent/host-policy`), stored at `/var/lib/cpn/mr-agent/host-policy.json`. `allow_host_chat` (default on) gates the panel bubble and `/plugins/mr-agent`. `allow_site_install` (default off) blocks Store Site Install with a clear error. Existing site installs are left in place. Visibility ACL remains separate.
- **Mr Agent Host/Site install modes**: Catalog dual scope (Host + Site). Host install serves panel chat with no site takeover. Site install defaults to folder publish under `/mr-agent/` (site index kept). Vhost takeover requires explicit confirmation in Store/Activate and never runs silently. New panel page `GET /plugins/mr-agent` is the bubble Expand target (does not depend on site docroot). Auto folder publish after site Install when the guest supports symlinks.
- **Plugin float widgets (Mr Agent bubble)**: Panel shell injects Active site plugins that declare `panel_float` (Mr Agent implied). New routes: `GET /plugins/float-asset` (serves `public/assets/panel-float/*` only) and `POST /plugins/float-chat` (ACL-gated PHP bridge for mrAgent). Visibility ACL mirrors plugin settings (`admins_only` / `all_authenticated` / `packages`). Install/enable no longer strips catalog `settings_fields` from `cpn-plugin.json`. Builtin Mr Agent settings fields cover older stripped installs. Sidebar Feedback icon is unchanged.
- **Version Management installer log**: `/settings/version` has a collapsible SSH-style transcript (closed until a job is in progress). `/api/maintenance/status` includes a redacted `log` tail from `/var/lib/cpn/upgrade-session.log` (same stream as CLI cargo/package output). Failures use a `FAILED` prefix. The last run stays until the next upgrade. Tokens are not included.

### Changed

- **Version Management commit copy**: User-facing Version UI says commits instead of tip (`Upgrade to latest commits`, `Building panel from stable commits (cargo)`, `Stable commits:`). CLI `--to stable` is unchanged. Cargo cache dirs still use `tip-<sha>`.
- **Site preview cache TTL**: Successful homepage thumbnails under `/var/lib/cpn/site-previews/` stay Fresh for **7 days** (was 24 hours). JSON sidecars store `expires_at`. `/websites` and `/subdomains` list loads serve disk cache or placeholders only: they never N+1 Microlink (or other remote screenshot APIs). Background auto-capture uses local Chromium only when no usable cache exists. **Refresh preview** still force-recaptures (local first, Microlink only when no browser and remote previews are enabled). Microlink requests are debounced host-wide and reuse Fresh disk cache when `force` is false.
- **Version Management release picker**: Lists all discovered GitHub Releases that have installable assets (paginated API fetch, empty-asset tags skipped), not only the newest 20. Support policy text stays latest two releases only; selecting an older tag still warns outside support. CLI `--to` / `--downgrade` and `/api/releases` use the same full publishable list so operators can upgrade or downgrade later.

### Fixed

- **Post-upgrade verify false fail on tip skip-rebuild**: When the installed binary already matches the tip SHA, upgrade no longer restarts the panel mid-verify or schedules a detached reload. `/login` probes accept HTTP `200` and maintenance `503` (panel up behind the upgrade gate), retry for about 40 seconds before failing, and Version UI marks the job completed when services answer.
- **Version Management Repair false orphan at 96%**: Repair/upgrade package apply and post-apply verify no longer get marked failed because cargo/rustc is absent. The in-process job flag, RPM/DEB/dnf/apt children, and registered child PIDs keep the lock until the worker actually finishes. Real dead workers still clear so retry works. Repair of the selected release reinstalls that package and reports success (not a scare failure).
- **Commit source builds missing CPN_BUILD_SHA**: Local `cargo build --release` now embeds a strings-visible `CPN_BUILD_SHA=` marker (`#[used]` keep-static, `CPN_BUILD_SHA`/`CPN_GIT_SHA` cargo env, `.cpn-git-sha`, git HEAD). After a commit cargo build, unmarked leftover ELFs are stamped only when they have no marker (mismatched SHA still refused). Extracted older trees get a keep module so verify can pass. Unmarked binaries that were not just built for that SHA are still refused.
- **Open preview PHP download and redirect parity**: `/preview/{domain}/content/` no longer serves a PHP index as `application/octet-stream` (browser download). When the primary index is PHP on a public hostname (for example a ddns `index.php` that redirects to apex), Preview fetches the live HTTPS origin, follows redirects, and sets `<base href>` to the final origin so alias/ddns sites match Visit site. Local-only PHP hosts get an HTML explanation instead of a download. Open preview still opens in a new tab (`target=_blank`, `rel=noopener`). Stub or empty docroots keep the live-origin path. Local Chromium remains primary for thumbnails; Microlink stays a fallback for public hostnames only.
- **Version DEB apply on Ubuntu/Debian**: `/settings/version` upgrade, repair, and downgrade now install the guest-matching `.deb` from GitHub Releases (`apt-get install` on a local path, then `dpkg -i` plus `apt-get install -f` if apt refuses the file). The previous stub that refused DEB package apply is gone. SHA-256 verification is unchanged. The running panel is not stopped by `pkill`; detached reload after apply is unchanged.
- **Passkey / WebAuthn after restart**: `/login/2fa` keeps one in-flight `credentials.get` (abort stale requests, no duplicate pending error). Passkey files live under `/var/lib/cpn/mfa/passkeys/` (legacy `$CPN_DATA_DIR/passkeys/*.json` is copied, never deleted). Loopback RP ID stays `localhost` with remembered `localhost` and `127.0.0.1` origins across upgrade, downgrade, repair, and restart. Missing MFA pending session redirects to `/login`. WebAuthn failures log to Main/Error without secrets.
- **Website Open preview**: Opens in a new tab (`target=_blank`, `rel=noopener`). When the document root is the CPN Site ready stub, missing, or has no `index.html` / `index.htm` / `index.php`, `/preview/{domain}/` and Site preview captures use the live public HTTPS origin instead of an empty directory listing. Local Chromium remains primary; Microlink stays a fallback for public hostnames only.

## [1.3.0] - 05/10/2026

Minor release after v1.2.0. Operator-facing features: Dashboard meters follow the signed-in user's assigned package, Database disk is Used of the package quota, Feedback sends branded HTML with a CID logo and public Panel host, and Plugin Store uses a Host/Site install target. Tip-upgrade cargo PATH healing and Postfix loopback Feedback relay land in the same cut.

### Added

- **Assigned package dashboard meters**: Statistics Used of limit cards follow the signed-in user's assigned package (Manage user Account tab picker), not the last-edited package. Websites, mailboxes, databases, FTP/SFTP, storage, and bandwidth use the same package fields.
- **Plugin Store Host/Site install target**: Store filters switch Host vs Site without a full reload. Host is owner/admin only (site dropdown hidden). Email stays in the Email category when the target changes. Tachyon is listed first among Host Email options.
- **Feedback CID logo and public Panel host**: HTML Feedback embeds the CPN logo as a CID image. Panel host uses the public server IP or hostname plus port from `panel_public_url`, never `127.0.0.1`, localhost, or lab NAT guest IPs when a public address exists.

### Changed

- **Dashboard Database disk meter**: Statistics shows Database disk as Used X of Y like Storage. The denominator is the package `database_disk_mb` quota (`-1` = unlimited / infinity, `0` = none allowed). Existing packages without the field default to unlimited. Used is live MariaDB schema size for owned databases.
- **Feedback HTML mail**: `POST /api/panel/feedback` sends `multipart/alternative` (plain text plus branded HTML). Recipients stay `info@newstargeted.com` and `info@discord-bot-network.com`. From display name is `CPN Panel` without changing the envelope address. User fields are HTML-escaped. Body includes a `dd/mm/yyyy` 24-hour UTC timestamp. HTML is last, uses `text/html; charset=utf-8` and 8bit transfer so clients like SnappyMail prefer the branded card over the plain fallback.

### Fixed

- **Version Upgrade to stable tip**: Commit/tip upgrades no longer hard-fail when `cargo` is missing from the systemd PATH. The apply path searches rustup homes (`/home/cpn/.cargo/bin`, `/root/.cargo/bin`, `/usr/local`), tries GitHub Actions tip binaries for the commit SHA, and can install rustup once on lab/source hosts. Failures (missing cargo/npm, compile, package apply, detached reload) are written to `/var/log/cpn/panel.log` (Main Log) and `/var/log/cpn/error.log` (Error logs) with timestamp, module `upgrade_tip`, message, and retry count. Secrets stay redacted. Detached panel reload after apply is unchanged. Binary replace uses a same-directory rename so the running `/usr/bin/cpn-installer` is not truncated (that produced Exec format error).
- **Light theme sidebar contrast**: Light mode now resets readable ink/surface tokens after Theme Store CSS and locks sidebar labels, nested items, search, IP card, and footer icons to dark-on-light. Dark mode tile pairing is unchanged.
- **Feedback mail delivery**: `POST /api/panel/feedback` uses the owner-configured outbound provider (`smtp.json`) when present, otherwise local Postfix. Local injection uses a dedicated `127.0.0.1:2525` listener (no SASL, no virtual-mailbox reject) so support inboxes are not treated as hosted aliases. The send path waits for that listener after `postfix reload` instead of falling back to port 25. Failures return a precise operator error (no secrets).
- **Feedback Postfix 5.1.1 bounce**: The `:2525` injector now uses a dedicated `panelout-cleanup` service with empty virtual maps. Hosted-mail sync no longer lists domains in `virtual_alias_domains` when Postfix `inet_interfaces` is loopback-only (this host cannot be the public MX). A lab mailbox such as `smoke@newstargeted.com` therefore no longer makes `info@newstargeted.com` bounce locally; Feedback relays to the real MX. Existing `master.cf` listeners are rewritten on the next Feedback send.
- **Feedback dialog placement**: The sidebar keeps the Feedback button. The form opens as a viewport-centered modal (body portal, backdrop, Esc, focus trap) so aside overflow and drawer transform cannot pin it to the nav column.

## [1.2.0] - 04/10/2026

Minor release after v1.1.2. Ships package limit schema 2 (`0` hard zero, `-1` unlimited), Dashboard Statistics first, LIVE email provisioning meters, Apps lifecycle, sidebar Feedback, Ubuntu 26.04 OpenLiteSpeed install/repair, and File Manager hardening.

### Changed

- **Package limit semantics**: Only `-1` means unlimited (infinity symbol). `0` means none allowed (Used 0 of 0). Existing packages stored under schema 1 that used `0` as unlimited are migrated to `-1` on first load (schema 2). Package create/edit/bulk copy and Statistics meters use the new rules.
- **Dashboard Statistics**: Stock overview order puts Statistics first. Missing stock widgets (including Statistics) are re-inserted at their default relative positions so a custom layout cannot bury or drop the meters unnoticed.

### Added

- **Email provisioning meters**: Package limits and Statistics rows for mailing lists, autoresponders, forwarders, and email filters. LIVE panel routes at `/email/lists`, `/email/autoresponders`, `/email/filters`, plus Postfix map apply for forwarders. Database disk size is shown on Statistics (informational MariaDB schema sum).
- **Sidebar feedback modal**: Signed-in users can open Feedback beside the sidebar theme toggle and send categorized feedback without leaving the current page. `POST /api/panel/feedback` validates the session, same-origin request, HMAC CSRF token, required fields, length limits, and a five-per-hour account rate limit, then uses the configured SMTP or local Postfix path to deliver identical messages to both support inboxes with user, host, and panel-version context.
- **Website Manage Apps tab**: Clean URL `/websites/manage?domain=...&tab=apps` (also `/websites/apps`). Per-site cards for CMS Made Simple (2.2.x installer in the site document root), Redis (host install once, site Activate/attach), Node, and Python (version picker, jailed app path, start/status). Host engines stay host-wide. Site users cannot uninstall host packages. WordPress stays under WordPress.
- **Apps backup-first lifecycle**: Apps cards and `cpn apps` now show installed and source-available versions, support install/update/upgrade/downgrade, and list/restore backups. CMS Made Simple uses its official installer source; Redis, Node, and Python use configured OS repositories. Mutating version changes create a restore point before package or site files change.
- **Category hub overview tiles**: Sidebar category overviews render as LIVE/SCAFFOLD tile hubs (Users-style) instead of dumping into list pages.

### Fixed

- **Ubuntu 26.04 OpenLiteSpeed install and repair**: OLS apt setup now temporarily disables the source while bootstrapping prerequisites, verifies both official LiteSpeed signing-key fingerprints, installs a repository-scoped keyring with `signed-by`, and only then refreshes apt. This removes the first-run `NO_PUBKEY` loop on `resolute`. Runtime ownership resolves the `nobody` user's actual primary group (`nogroup` on Ubuntu), canonical `lshttpd` service units are preferred over linked `lsws` aliases, and vendor-generated WebAdmin credentials are redacted from installer events and logs. Installer stack selection configures and starts the normal OLS vhost/listeners, while System Repair can refresh the keyring/repository and restart an existing OLS install without silently switching web servers.
- **Root File Manager (`/server/files`)**: The GET page no longer walks `/home` (or other restore-sized trees) on first load. Listing is a bounded JSON call (`/server/files/list`) with a time and entry cap. Slow listings return **503** JSON/UI instead of a hung connection that the browser reports as **408**. File Manager CSS/JS are versioned (`?v=panel-version-fm1`) so upgrades cache-bust without hashed asset filenames that 404. POST `/server/files/op` and `/server/files/upload` stay compatible for open tabs after update.
- **File Manager DOM XSS**: File Manager row builders use safe DOM APIs (no HTML string assembly of names/paths) and ship `fm.js` as UTF-8 text.
- **Sidebar Theme Store contrast**: Sidebar nav stays readable across Theme Store color modes (paired light/dark tile background and text after design CSS vars).

## [1.1.2] - 03/10/2026

Patch release after v1.1.1. Ships Website/WordPress list splits, origin vs Cloudflare SSL badges, live Site preview for stub sub-domains, storage unit scaling, sidebar hub overviews first, WordPress install/WP-CLI fixes, and origin Let's Encrypt backup with auto retry.

### Changed

- **Sidebar hub overview first**: Every expandable category (Settings, Email, Websites, WordPress, Users, Security, Databases, FTP, Plugins, Docker, Logs, LiteSpeed, and the rest) now lists `{Category} overview` as the first child under the parent, linking to the hub URL. Feature children stay after that (Email Accounts, List Websites, Version Management, and so on). This reverses Email overview-after-children.

- **Website SSL badges**: **Valid** remains origin certificate files on this host with a real expiry (`dd/mm/yyyy`). **CF SSL** is shown when origin files are missing and either Cloudflare orange-cloud proxy is on for the FQDN or the site SSL provider is Cloudflare CA (issuance setting, not a Valid origin cert). **NONE** is neither origin files nor those Cloudflare signals. Lab NAT grey-cloud records stay honest: n/a expiry still means no origin files. List and SSL tab copy is shorter. The old **INSECURE** label is gone.

- **Hosting package names**: New packages (Create and Duplicate) are stored as `{username}_{customname}` using the package owner username (Create form owner selector; defaults to the signed-in admin). Typing an existing `{owner}_` prefix is not doubled. The reserved **Default** package (`pkg-default`) stays named exactly `Default`. Edit keeps the owner prefix and only changes the custom part. CLI `cpn package create` requires `--owner`.

### Added

- **Origin Let's Encrypt backup**: SSL tab, websites list, and Manage SSL offer **Issue origin backup** so origin HTTPS still works if Cloudflare proxy stops. POST `/security/ssl/origin-backup`. Does not treat Cloudflare edge TLS as a local Valid origin cert. Auto retry (bounded background pass on `/websites` and `/subdomains` load, plus a 15 minute loop) issues origin Let's Encrypt when origin files are missing or Cloudflare/chosen SSL is not working: heals certbot if missing, prefers HTTP-01 for apex/SAN, uses DNS-01 only for wildcard when a Cloudflare token is present, persists the last error, and backs off so ACME is not spammed.

- **Website list cards**: Disk is this site's home/docroot used storage of the package disk allowance (`Used 19.3 GB of 488.3 GB`). Package bandwidth uses the same wording (never a bare `Quota` without used). Units never print `B` (KB floor). Cards also show Package, PHP, and IP when already stored.
- **WordPress install plugin ZIP upload**: `/wordpress/install` accepts plugin ZIP files (base64 staging under `/var/tmp/cpn-wp-plugin-uploads`) in addition to slug/URL sources. Full site ZIP restore stays under Backups / Restore.
- **WP-CLI public phar for site-user installs**: Ensure WP-CLI publishes a world-readable copy at `/usr/local/lib/cpn/wp-cli.phar` so site-user WP-CLI runs can open the phar when `/var/lib/cpn` is mode 700.
- **Websites and WordPress list split (one sidebar group each)**: Main domains at `/websites` (create at `/websites/create`). Nested sites at `/subdomains` (create at `/subdomains/create`). Manage Domains tab still shows parent/child cards. WordPress uses `/wordpress` vs `/wordpress/subsites` (matching install paths). Sidebar has one **Websites** group (List/Create Website plus List/Create Sub-domain) and one **WordPress** group (sites, install, sub-sites, sub-site install). Hiding Websites or WordPress in ACL also gates the nested list routes.
- **List search (`q=`)**: `/websites`, `/subdomains`, `/wordpress`, and `/wordpress/subsites` filter by domain (and parent on sub lists), case-insensitive, with a mobile-friendly search row matching other CPN lists.
- **Delete on split lists**: `/subdomains` cards keep Manage plus POST `/websites/delete` (same as `/websites` and Manage Overview). `/wordpress` and `/wordpress/subsites` site cards include Delete WordPress (POST `/wordpress/delete`). Successful site delete returns to `/websites` or `/subdomains`; WordPress delete returns to `/wordpress` or `/wordpress/subsites`.

### Fixed

- **Site preview for sub-domains**: `/preview/{domain}/` no longer serves the CPN **Site ready** placeholder when the local docroot is still the default stub. Preview fetches the live public URL (`https://` for internet hostnames) with an 8s timeout, injects a `<base href>` so CSS/images load from origin, and keeps Preview Mode chrome. Thumbnails on `/subdomains` Refresh from that live origin with a local headless browser (no loopback rewrite). Cache is dropped on refresh. Remote screenshot quota / PRO-plan copy is not shown; Microlink runs only when no browser binary exists. System Repair can install `chromium-headless` / Chromium. Discover AlmaLinux `headless_shell` paths and cache under `/var/lib/cpn/site-previews/`.
- **WordPress install / WP-CLI**: Plugin ZIP upload on install/create, public WP-CLI phar fetch, and Ensure showing the real WP-CLI version (not a blank or stale string).
- **WordPress one-click install**: Admin username defaults to the signed-in CPN account, failed installs retain form values, and WP-CLI root warnings are sanitized. Core download prefers curl/tar with longer WP-CLI timeouts.

## [1.1.1] - 03/10/2026

Patch release after v1.1.0. Hardens Email MTA-STS/BIMI under load, Tachyon Admin About and webmail proxy heal, large restore plan timeouts, System Repair responsiveness, Email Accounts sidebar order, Version Management clarity, and login-service-gate test races.

### Fixed

- **Email MTA-STS / BIMI white page or 408**: `/email/mta-sts` and `/email/bimi` now render via `html_blocking` (20s hub budget) so unlock checks and `panel_shell` host probes do not pin an Actix worker under disk load. Unlock prefers the O(1) host flag / host-plugin path before scanning site plugin trees. Each page reads the sites registry once for the default domain and dropdown.
- **Email MTA-STS / BIMI Recommended DNS overflow**: Recommended DNS no longer uses a crushed `data-table` (Name/Value letter-wrap). Records render as full-width padded cards (Websites-list style) with sensible wrapping; policy and push actions stay usable on narrow viewports.
- **Large classic restore plan timeout**: `/backups/restore/plan` no longer fails after 15s when inventorying multi-GB source control-panel archives. Listing uses a 2h budget, filters deep website noise, caches members under `/var/lib/cpn/backup-inventory/`, and large restores prefer selective path extract to reduce staging disk use.

- **System Repair hang / Busy stub**: `/server/system-repair` no longer runs the full probe suite inside the hub HTML render (which hit the 20s `gathering host status` 503). The page shell returns immediately and loads check cards from `/server/system-repair/api` with a 16s budget, 20s result cache, and 6s fail-fast per collector group. Cloudflare live verify is skipped on this path (use DNS Test connection). Login/getenforce probes use short timeouts.

- **Tachyon Admin About Json reset / empty PHP table**: Tachyon `DoAdminInfo()` calls GitHub Releases before returning system load and PHP extensions. Slow or failed outbound HTTPS stalled admin Json (browser `ERR_CONNECTION_RESET` / empty PHP table / load averages `0` / "Cannot access the repository"). The same local stub directory now includes `core-github.json`, and Tachyon `Repository::httpGet()` is patched to read it (and `packages.json`) first. Webmail PHP-FPM `open_basedir` also includes `/proc` for loadavg.

- **Webmail panel proxy heal stall**: first `/tachyon/` (or `/snappymail/`) request after panel start ran `heal_webmail_loopback_config()` inside `Once` on the request thread (SELinux `restorecon` / sieve sync). That blocked proxy workers until heal finished, so the browser saw timeouts / connection resets. Heal now runs on a background thread.
- **Email Accounts sidebar order**: Email hub overview sits after mailbox children so **Email Accounts** (`/email/accounts`) is not easy to miss-click.
- **Version Management UX**: clearer Current vs installed package, installed-at timestamp, Refresh without blank flash, and red/orange/green package age colors.
- **Mobile sidebar**: drawer stays above the nav backdrop so links stay clickable on small screens.
- **Login service gate cache**: `CPN_LOGIN_SERVICE_GATE=0` always bypasses a hot not-ready cache (stops flaky login 503 in CI). Listen-port tests recover from a poisoned `DATA_DIR_TEST_LOCK`.

## [1.1.0] - 02/10/2026

Second stable release after v1.0.0. Ships System Repair, Version tip-commit updates, branded upgrade maintenance page, MariaDB password/delete, Services status improvements, login/2fa passkey session fixes, backup restore plan hardening, Activity Board polish with editable dashboard layout, and faster phpMyAdmin Open auto-login.

### Added

- **Version Management stable tip updates**: `/settings/version` compares the running panel commit (build embed, install-manifest `source_commit`, or installed release tag SHA) to the configured repo `stable` branch HEAD. Shows **Update available** when the tip SHA differs even if the semver string is still `1.0.0`. Operators can **Upgrade to stable tip** (commit/source build labeled `stable @ abc1234`) beside the existing release picker. No new GitHub Release tag is required for incremental `stable` merges.
- **Install-manifest vs RPM identity**: stale `0.2.x-alpha.*` `install-manifest.json` no longer wins over a live `1.0.0` RPM; version resolve and reconcile prefer the newer package identity.
- **System Repair** (owner diagnostics): Panel hub at `/server/system-repair` (Settings tile redirects from `/settings/system-repair`) with pass/warn/fail cards and safe **Heal** actions for CLI shadows, panel service, email stack/ports/firewall, phpMyAdmin, firewalld, and Docker/Podman. Extends `cpn doctor` with aliases `troubleshoot` / `repair` / `system-repair`, subcommands `check` / `heal`, `--json`, and `--id`. MFA storage is checked only (never wiped).
- **Panel upgrade maintenance page**: While an owner upgrades or repairs from **Settings > Version** or `cpn-installer --upgrade` / `--repair` / `--downgrade`, CPN writes `/var/lib/cpn/maintenance.json` and shows every visitor a dark branded maintenance card (progress, auto-retry, optional admin/bypass). Flag clears on success, failure, TTL (45m), startup heal after restart, or `cpn doctor --heal`. See `docs/PANEL-UPGRADE-MAINTENANCE.md`.
- **Dashboard overview layout**: Signed-in users can Edit overview, drag widgets (Sites, gauges, Tools, health, Activity Board) on a wide screen, Save the order, or Restore default (with confirmation). Order is stored in per-user prefs under `/var/lib/cpn/user-prefs/`. JSON APIs: `GET`/`POST /api/panel/dashboard-layout` and `POST /api/panel/dashboard-layout/restore`.
- **Dashboard Activity Board polish**: Default page size is 5 on every tab. Traffic and Disk IO show grouped numbers and static share charts (Minimalist mode stays snapshot-until-refresh). Top Process truncates long commands and offers Manage for the full line plus Server â†’ Top Processes. Each row has More/Manage details. The board is collapsed by default and remembers expand via the same layout prefs.
- **Open phpMyAdmin auto-login latency**: `/databases/phpmyadmin/open` and the `/phpmyadmin/` proxy no longer re-run configuration-storage SQL (`create_tables.sql`), recursive TempDir `chown`, package queries, or OpenLiteSpeed/php-fpm rewrites when the sign-on bridge, storage marker, FPM socket, and `:8081` listener are already healthy. Optional Docker/Podman probes stay off this path. The dedicated FPM pool keeps a spare worker (`pm = dynamic`) so the first PHP request is not an ondemand cold start. Heal still runs when the sock, listener, or runtime stamp is missing (no restart thrash).
- **Services status**: /server/services shows Active / Inactive / Enabled / Deactivated / Not installed with Plugin Store install CTAs and accurate Docker vs Podman detection.
- **MariaDB Manager**: Change database passwords and confirmed delete with impact preview (protected users never touched).
- **Auth login/2fa**: Passkey session expiry and blank 408 handling for /login and /login/2fa.
- **Backup restore plan**: Bounded inventory scan so restore planning does not reset the connection.


## [1.0.0] - 01/10/2026

First stable release. Version identity moves from the 0.2.6-alpha.50 line to 1.0.0 (Cargo, RPM and DEB metadata). This cut contains everything merged on `stable` up to the alpha.50 tip, including the Logs hub with real access, FTP/SFTP and ModSecurity viewers, per-site monthly bandwidth metering, admin-only Users and ACL pages, the unified Plugins Store, the Docker Active Containers UI, webmail clients under Email, and the Docker Hub tags `latest`, `almalinux9`, `almalinux10` and `ubuntu26.04`. See the sections below for per-feature detail.

### Added

- **Package bandwidth metering**: Monthly transfer is now measured from each site's access log into a per-site ledger under `/var/lib/cpn/bandwidth/` (incremental reads, survives log rotation, resets each calendar month). **Packages > Your limits** shows used and limit with a percentage and an Over limit badge, the site Overview bandwidth card shows the month total against the package limit, and creating a new website is blocked while the account is over its monthly bandwidth limit (the same soft policy as disk). The "metering later" placeholder is gone.
- **Admin only Users & ACL pages**: Non-admin accounts no longer see Create New User, Create ACL, or Modify ACL in the sidebar or the Users & Plans hub. Opening those URLs directly shows an in-page 403 that names the signed-in account, and denied actions redirect with the short code `error=admin-only` (no spaces or `%20` in the URL).
### Changed

- **Docker Hub**: Retired the `master3395/cpn-installer` tags `ubuntu22.04` and `ubuntu24.04` (Docker Scout Medium/Low findings in base-distro packages with no Canonical fix yet, issue #353). Docker Hub now publishes `almalinux9`, `almalinux10`, `ubuntu26.04`, `latest`, and the release semver. Ubuntu 22.04 and 24.04 hosts remain supported through the native DEB install; only the container runtime tags changed.

### Added

- **Settings > Site messages**: Default suspend copy and site-ready templates now use the same Markdown/HTML editor as **Error messages** (formatting toolbar, Preview, and View HTML source). Suspend messages are stored as Markdown and rendered safely for visitors. Factory defaults include tasteful **CPN Control Panel Network** / News Targeted branding. Shared Markdown preview POST: `/settings/markdown/preview`; site-ready iframe preview: `/settings/site-messages/preview-site-ready`.

### Changed

- **Docker Active Containers UI**: Create Container moved to dedicated `/docker/create` (GET+HEAD); `/docker` lists containers only with a **+ Create Container** link. Container status shows **Running** (green, with uptime) or **Stopped** / **Dead** (red). Active Containers, Manage Images, and Compose Stacks use a stacked card list at all panel widths (no horizontal table scroll); actions wrap inside each card.
- **Settings > Error messages**: Richer built-in 403/404/500 Markdown defaults and dark-mode friendly rendered pages. **View HTML source** toggles the sanitized HTML fragment beside Preview.

### Fixed

- **Docker bind mount host paths**: Create Container and Compose stack provisioning now create bind-mount host directories under `/var/lib/cpn/docker-data/` with mode `775` and ownership aligned to the container image user when inspect succeeds (default UID/GID 1000), so empty root-owned mounts no longer cause permission denied crash loops on first start.
- **Docker Active Containers UI**: Status shows **Restarting** in red when the engine reports a restart loop, separate from **Running** and **Stopped**.

- **Docker routes and HEAD monitoring**: `/docker`, `/docker/images`, `/docker/stacks`, `/docker/view/{name}`, legacy `/server/docker/*`, and related GET pages now register HEAD alongside GET so `curl -I` returns the same redirect or success status as GET (no 404 from the catch-all).
- **Podman / docker-compatible pulls without TTY**: Hub search, manual pull, Create Container, and compose stack refresh now qualify unqualified Docker Hub names to `docker.io/...` before `pull`/`run`, strip podman-docker shim noise from panel errors, and heal Podman hosts with `/etc/containers/nodocker` plus `unqualified-search-registries = ["docker.io"]` on Docker Host package install when Podman is the engine.
- **Docker Host package compose provider**: Install/heal now pulls in `docker-compose-plugin` (Docker CE / moby) or `podman-compose` (Podman + podman-docker) so `docker compose` works for `/docker/stacks` Pull & Recreate. Re-running Install on an engine-only host adds the missing compose packages without touching CPN-managed stacks.
- **Compose on Podman**: CPN runs `docker compose` from the stack project directory with a relative `-f` file (no `--project-directory`) so `podman-compose` works on AlmaLinux Podman labs.

### Added

- **Site preview thumbnails via screenshot API fallback**: List Websites (`/websites`) and Manage Overview now show a real homepage thumbnail for public domains even when the host has no local headless browser. Local Chromium capture stays primary and keeps writing to the authenticated cache under `/var/lib/cpn/site-previews/`. When no cached shot exists, the card image points at the Microlink screenshot API (`https://api.microlink.io/?url=https://<domain>&screenshot=true&embed=screenshot.url`, 24h `ttl`) and falls back to the existing SVG placeholder if that request fails. `Refresh preview` still triggers a server-side capture: local backends first, then a forced remote shot stored in the cache with its real content type. Only publicly resolvable hostnames are sent: loopback, private IPs, and reserved suffixes such as `.local`, `.test`, and `.internal` stay local-only. New Websites toggle `Turn off screenshot service` (POST `/websites/preview-prefs`, pref `remote_site_previews` in `panel-ui.json`) disables the remote path for operators who do not want site hostnames leaving the server. Background captures are de-duplicated per domain so repeated list loads do not stack capture runs.
- **Website staging (Manage > Clone/Staging)**: `POST /websites/clone` creates a separate staging site (default `staging.<domain>` or `staging-<label>.<parent>`) with toggles (default on) for files, MariaDB (registry + wp-config), site plugins/host activations, cron jobs, and site-linked Docker compose stacks. Staging gets new DB users/passwords (never logged), wp-config remap when detected, `.cpn-staging-db-map.json` (mode 600) under the site home, Cloudflare DNS via the normal create flow, and `staging_of` on site JSON. Linked compose stacks clone to a new project under `<data>/docker/` with copied `<data>/docker-data/` and `docker compose up -d`; production stacks are left running. Manage shows production/staging links. Promote/sync to production remains phase 2.

- **Docker Compose stacks (persistent data)**: `/docker/stacks` creates CPN-managed compose projects under `<data>/docker/<stack>/` with bind-mounted host data under `<data>/docker-data/<stack>/data`. Quick templates default to upstream images (nginx:alpine, mariadb:11, redis:7-alpine). **Pull & Recreate** runs `docker compose pull` then `up -d` (volumes preserved). Hub search ranks Docker Official Images first; copy steers operators toward maintainer images, not custom CPN-only images. Create Container accepts optional bind mounts. Upgrade `--bypass` reuses the same compose refresh helper.

- **Docker Hub auto-publish**: `.github/workflows/docker-hub.yml` runs on every `v*` tag push (GitHub Releases from `GITHUB_TOKEN` do not trigger `release:published` for other workflows). Pushes `master3395/cpn-installer` tags `almalinux9`, `almalinux10`, `ubuntu22.04`, `ubuntu24.04`, `ubuntu26.04`, `latest` (AlmaLinux 9 baseline), and the release semver. Dockerfiles live under `docker/`. Documented in `docs/RELEASES.md` and `docs/OS-SUPPORT-MATRIX.md`.
- **Ubuntu 26.04 support**: `os_support`, maintainer `.deb` builds, bootstrap install checks, OS matrix smoke, and Hub runtime images treat Ubuntu 26.04 / 26.04.1 as **Supported** (suite `resolute`). `docs/SUPPORT.md` no longer describes CPN 1.0.0 as the current stable line.
- **Plugin Store install target**: Store tab adds **Install target** toggle (**Host** | **Site**). Host hides the site dropdown and explains one-time server installs; Site keeps the domain picker for site plugins and Activate. Host category links default to Host target.
- **Version Management release dates**: `/settings/version` shows GitHub release dates (`dd/mm/yyyy`, 24h when available) for Running, Installed package, and each tag in the searchable picker. Copy states CPN supports only the latest two published releases; older tags show an outside-support hint on apply (lab downgrade still allowed).
- **Sidebar search Docker discovery**: menu search lists Docker Containers/Images when the docker Host package is installed, or Install Docker / Host packages store links when it is not.

- **Docker Host package**: Plugins Store lists free Host package `docker` (search `q=docker`, Host / Utility / Featured). Installs Docker Engine or Podman with a docker-compatible CLI via dnf/apt (operator confirm). Manage UI at clean `/docker` (Active Containers table: name, owner, image, tag, status, start/stop/restart/remove/logs) and `/docker/images`. Sidebar Server > Docker appears when installed. Containers labeled `com.cpn.managed=1` cannot be removed from the UI; `/var/lib/cpn/docker` stacks stay untouched on install/uninstall. Legacy `/server/docker/*` routes still work.
- **Cloudflare site DNS on create/delete**: when Cloudflare OAuth or API token is connected, website create (`/websites/create` and `cpn site create`) upserts an A for the site FQDN (and `www.<fqdn>` CNAME when missing) under the matching zone. Public IPs are orange-cloud proxied; RFC1918/CGNAT lab IPs stay DNS-only because Cloudflare rejects proxied private targets. Site delete removes those CPN-managed A/AAAA/www records only (idempotent; TXT/MX/mail left alone). Zone lookup walks parent labels so subdomains like `test2.example.com` resolve the apex zone. Create/delete UI notices surface DNS success or warnings. Heal existing sites with `cpn site ready --domain <fqdn>`.
- **Account rename / deactivate**: Other accounts (admin) on Modify User gains Rename and Deactivate/Enable beside Reset password and Delete. CLI: `cpn account rename|deactivate|enable|list` with reserved-username rejection, flexible `y`/`yes` confirm, and last-admin safety (`--force` required to deactivate the last active bootstrap admin).
- **Lab/source build disk cleanup**: `scripts/cleanup-old-build-trees.sh` removes abandoned `/home/cpn/cpn-build-*` worktrees (skips the active keep dir, in-use process cwd/cmdline, and the main `CPN-Control-Panel-Network` clone) and stale `/tmp`/`/var/tmp` `cpn-*` extract dirs older than a TTL. `scripts/build-rpm.sh` and `scripts/build-deb.sh` call it before compile and after a successful package build (`--keep-count 0`). Agents should run the same helper when cloning a new `cpn-build-*` tree outside those scripts.

### Changed

- **SnappyMail-family Contacts**: install/heal provisions a dedicated local **MariaDB** database and user per client (`cpn_snappymail_ab`, `cpn_tachyon_ab`, and NextSnapMail when present). Admin UI Storage type remains **MySQL** (PDO) pointed at `127.0.0.1:3306`; credentials are stored only under `/var/lib/cpn/webmail-contacts/` (mode 600). Branding stays on the webmail Admin **Branding** sidebar tab (`/?admin#/branding`); heal still sets title/loading/favicon to CPN Webmail / CPN Panel on every lineage data root. SQLite is used only when MariaDB is unavailable.
- **Email > Change Password** (`/email/password`): mailbox dropdown includes a **Webmail admin** option (label shows live `admin_login` from each installed SnappyMail-family client). Selecting Admin updates bcrypt admin passwords for SnappyMail, Tachyon, and NextSnapMail when present (`/snappymail/?admin`, `/tachyon/?admin`, and NextSnapMail data). Selecting a mailbox only resets that mailbox. Copy is family-wide (not SnappyMail-only). Reloading the page heals lineage prefs and re-reads admin usernames from `application.ini`.
- **SnappyMail-family operator defaults** (Markdown, AllowStyles, Sieve/ManageSieve domain prefs, branding, Contacts, system folders) apply via a shared helper to every installed data root under `/var/lib/cpn-webmail/{snappymail,tachyon,â€¦}` and discovered NextSnapMail data. Tachyon install/heal now receives the same defaults as SnappyMail (not SnappyMail-only). Roundcube is unchanged.

### Fixed

- **MFA enroll pending: profile access**: while administrators must still enroll TOTP or a passkey before Dashboard and other Hosting areas, the Users & Plans nav (`active = "users"`) stays reachable the same way Settings already does. Modify User shows its Account / Security / Other tabs (not the full-page enroll shell); enroll-2fa and Settings remain available. Forced password change still blocks these areas until the password is changed.
- **Password policy blocked-list link**: Change password (Modify User), Create User, and Security hub policy copy now link **blocked-password list** to the live GitHub raw list (`docs/blocked-passwords.txt` on `stable`), opening in a new tab with `rel="noopener noreferrer"`. Dark mode uses readable accent link styling.
- **SnappyMail / Tachyon system folders**: mailbox create / email install / webmail heal now create IMAP **Sent**, **Drafts**, **Junk** (Spam role), **Trash**, and **Archive** (Maildir++ plus `doveadm`), enable Dovecot `auto = subscribe` with SPECIAL-USE (`\Sent`, `\Drafts`, `\Junk`, `\Trash`, `\Archive`), and pre-fill `settings_local` under both `/var/lib/cpn-webmail/snappymail/` and `/var/lib/cpn-webmail/tachyon/` (`JunkFolder` â†’ `Junk`, UI label Spam). Existing empty mappings migrate once so compose/send is not stuck on "Select system folders" with Spam = "Choose one".

### Added

- **Host install + per-site Activate**: panel admin installs Host packages (`/plugins?view=host`) and host-scoped catalog plugins once. Sites and subdomains **Activate** / **Deactivate** the shared host install (no second full copy). Non-admins cannot **Uninstall** host-owned packages (Deactivate only). Domain lists stay jailed via existing site ACL.
- **phpMyAdmin domain jail**: `/databases/phpmyadmin/open?domain=` mints an ephemeral MariaDB user granted only databases registered for that domain. Host open without `domain=` remains admin-only with full grants.
- **Active webmail switching**: Host packages and `cpn app activate --name <client>` switch the active panel webmail among Tachyon, SnappyMail, Roundcube, and NextSnapMail (when installed). Preference is stored in `/var/lib/cpn/active-webmail.json`; panel-proxied clients also update `/opt/cpn-webmail/current`, `webmail-panel.json` public path, and PHP-FPM/proxy. Postfix/Dovecot mailboxes are unchanged.
- **Nextcloud host package + NextSnapMail dependency chain**: `cpn app install --name nextcloud` (or Install Nextcloud first / Install Nextcloud + NextSnapMail on the NextSnapMail card) downloads Nextcloud under `/opt/nextcloud`, then installs the NextSnapMail app into `apps/nextsnapmail`. OCC/web setup remains an operator step for production.
- **Roundcube Email host package**: Roundcube is listed under Plugins > Host packages (Email) alongside SnappyMail and Tachyon. Install path is `/opt/cpn-webmail/roundcube` with panel proxy `/roundcube/` (IMAP `localhost:143`). CLI: `cpn app install --name roundcube` Â· `cpn app activate --name roundcube`. The Plugin Store `roundcubeWebmail` card no longer installs; it redirects operators to Host packages (CPN host paths only).
- **Uninstall confirmation with impact list**: Installed plugins and Host packages (`/plugins?view=host`) require a Confirm / Cancel dialog that lists services and features that will stop or become unavailable. POST `/plugins/uninstall` and `/apps/uninstall` reject requests without `confirm=1`. Host impacts live in `host_packages_catalog` (`uninstall_impacts`); plugins may declare them in catalog `meta.xml` (`<uninstall_impact>`) or `cpn-plugin.json`, with built-in maps for known ids (fail2ban, mtaSts, bimi, and similar) and a generic fallback otherwise.

### Changed

- **Default CPN webmail is Tachyon** (not SnappyMail) for fresh installer/CLI/Host packages copy. Existing labs keep the current active client when preference or `/opt/cpn-webmail/current` is already set.
- **SnappyMail-lineage admin password sync** also updates Tachyon data under `/var/lib/cpn-webmail/tachyon/` when present.


### Changed

- **Host database policy**: CPN installs **MariaDB only** as the MySQL-compatible host database. Oracle MySQL is no longer a Host packages card, installer option, or `cpn app` target. Legacy `--database mysql` / JSON `mysql` map to MariaDB. PostgreSQL remains an opt-in coexistence package. phpMyAdmin continues to target MariaDB.

### Fixed

- **Backup / restore with MariaDB-only host DB**: selective database backups prefer `mariadb-dump` (fallback `mysqldump`); SQL restore/import uses the MariaDB client and Host packages MariaDB (no Oracle MySQL app id). cPanel-style `mysql/` dump folders still import into MariaDB; UI copy clarifies compatibility paths.
- **SnappyMail Extensions / About repository hang**: upstream `snappymail.eu` package repo is often unreachable (connect timeout). Admin UI then waited until the browser aborted (~30s RequestTimeout / blank Extensions list). CPN now ships a local stub under `/var/lib/cpn-webmail/snappy-repo/v2/` and patches `Repository::get()` to read it first so installed plugins still list and core update checks return quickly. SELinux module `cpn_webmail_imap` **1.2** also allows `httpd_t` â†’ `http_port_t` (HTTPS 443) for when the upstream repo returns. Webmail PHP-FPM sets `default_socket_timeout=8`; panel proxy caps admin Json at 35s.

### Added

- **Host packages store-like UI** (`/plugins?view=host`): card grid with category pills (including Featured), search, and pagination/scrollbar controls matching the Plugin Store. Domain scope stays a header control.
- **Plugin Store metadata**: Released and Updated dates (`dd.mm.yyyy`), Featured badge, and Featured category filter. Featured = explicit `featured` in catalog meta, or `install_count >= 25`, or top 5 by `install_count`.
- **Webmail host packages / installer options**: SnappyMail (LIVE), Tachyon (LIVE, SnappyMail-lineage install under `/opt/cpn-webmail/tachyon`), NextSnapMail (honest Nextcloud gate, not standalone LIVE), SOGo (SCAFFOLD registry/UI). Wired through `cpn app install` and installer mail selection.

### Changed

- **SnappyMail defaults** for all accounts: **Convert HTML to Markdown** and **Allow styles** (`AllowStyles` / `<style>` CSS) default On (user-overridable). Existing accounts migrate once; later toggles are preserved.
- **SnappyMail admin password** (`/?admin`) stays in sync with the password set via **Email > Change Password** (`/email/password`), and also when the CPN panel account password changes (forced change, profile change, reset, or first-account setup). Same operator password for panel mail ops and SnappyMail admin.
- **SnappyMail Login**: **Try to determine user domain** defaults On (short login + multi-domain). Language selection / determine-language stay On.
- **SnappyMail Branding**: page title **CPN Webmail**, loading text **CPN Panel**, favicon `/favicon.ico` (panel logo). Applied on install and heal/upgrade (CPN branding only).
- **SnappyMail Contacts**: enabled by default; prefer dedicated MariaDB AddressBook databases per lineage client (see Unreleased). Older releases used SQLite `AddressBook.sqlite` under webmail data.

### Added

- **Email hub LIVE tools** (former SCAFFOLD cards): Pattern Forwarding (`/email/pattern-forwarding` with Postfix virtual maps), Email Limits (`/email/limits`), Change Password (`/email/password`), Email Debugger (`/email/debugger`), Mail Queue (`/email/queue` via allowlisted `postqueue`/`postsuper`), SpamAssassin / Rspamd / MailScanner status+enable pages, Email Marketing MVP (`/email/marketing`), and Plus-Addressing (`/email/plus-addressing` via `recipient_delimiter`). Admin ACL + CSRF on POSTs; MailScanner may show Unavailable on AlmaLinux 9 when the package is missing.
- **DNS Zones** create/manage UX at `/server/dns/zones` and `/server/dns/zones/create`: domain-only create (strips `http`/`www`), auto-seed SOA + NS from Default Nameservers plus apex A when the host IP is known, structured record table (A, AAAA, CNAME, MX, TXT, NS, SRV) with add/delete, optional Advanced raw zone editor. Zones persist as JSON + `.zone` under the CPN DNS data directory. Admin-only POSTs with CSRF and same-origin checks.
- **Nameservers** (`/server/dns/nameservers`): create/list/delete NS hostnames with glue A/AAAA.
- **Default Nameservers** (`/server/dns/defaults`): choose which NS hostnames are assigned to newly created zones. Server hub tiles and sidebar links stay live for Zones / Nameservers / Default Nameservers.

### Added

- **Site preview** thumbnails on `/websites` (and Manage Overview): cached homepage screenshots under `/var/lib/cpn/site-previews/`, 24h TTL, authenticated image + Refresh preview routes (registry domains only). Headless Chromium or wkhtmltoimage when installed; otherwise an honest placeholder. Minimalist mode skips auto-capture (refresh on demand). Lab hosts map the domain to loopback via Chromium host-resolver rules.
- Website Manage **Domain Alias** (`?tab=alias`): add/list/remove hostnames for a site, persist in the site registry, apply OLS map / Apache ServerAlias / nginx `server_name` when present, and optionally create Cloudflare CNAME or A records when `/var/lib/cpn/cloudflare.json` is configured. CSRF + site ACL on all POSTs.
- Website Manage **Cron Jobs** (`?tab=cron`): per-site schedule editor (list/add/edit/delete) with commands jailed under the site home, synced to `/etc/cron.d/cpn-site-*` (mirror under `/var/lib/cpn/site-crons/`). Domains tab cards and the header Cron Jobs button open the working UI (scaffold copy removed).
- Site Manage **Open Terminal**, **Manage Git**, and **Clone/Staging** (no longer greyed out): web terminal over authenticated WebSocket (`/api/websites/terminal/ws`, xterm.js UI, shell under site home via `script` PTY), Git tab with allowlisted status/pull/push/commit/init/clone (`POST /websites/git`), and staging clone to a subdomain or custom target (`POST /websites/clone`) with site registry update. CSRF, same-origin, site ACL, and rate limits apply.
- Site Manage **Logs** tab: Access/Error cards open a searchable, paginated modal (10/25/50 lines per page, Prev/Next, go-to-page, Refresh) via `/api/websites/manage/logs`. Domain-jailed to each site home `logs/access.log` and `error.log` only (parent never reads child subdomain logs; no aggregate all-logs view). New sites still get a `logs/` directory; opening Logs wires OLS/LSE/nginx vhost log paths when possible. Admin **Log retention** at `/settings/logs` (default **30 days**, optional max size MB) persists `/var/lib/cpn/log-retention.json` and writes `/etc/logrotate.d/cpn-site-logs` when writable.

### Fixed

- **SnappyMail IMAP login on SELinux hosts**: enable `httpd_can_network_connect`, set Dovecot `auth_username_format = %Ln` (email local-part for PAM), prefer `ssl = yes` over `required`, and point SnappyMail domain defaults at `127.0.0.1` with `shortLogin` so webmail can authenticate local Maildir users.
- **PHP-FPM IMAP `name_connect`**: ship local SELinux module `cpn_webmail_imap` so `httpd_t` may connect to Dovecot `pop_port_t` (143/993) and Postfix `smtp_port_t`. On AlmaLinux 9 the network-connect boolean alone still denied dest=143 (SnappyMail: Can't connect to host tcp://localhost:143). Module **1.1** allows `sieve_port_t` (ManageSieve 4190); **1.2** also allows `http_port_t` (HTTPS 443 for the package repository).
- **Webmail panel proxy**: parse curl responses as raw bytes so WOFF/fonts and other binary assets are not UTF-8-corrupted; preserve multiple `Set-Cookie` headers.
- **Change Password PRG**: `/email/password/save` redirects to clean `/email/password` with an HttpOnly flash cookie notice (no long `?notice=` query wall); Open Webmail links use `/snappymail/` instead of forcing `index.php`.

- **Set as host default** now runs `dnf module switch-to` (not enable-only) so Remi php/php-fpm packages actually upgrade or downgrade with the chosen stream. After apply, CPN verifies `php-fpm -v` matches the persisted branch so phpMyAdmin cannot stay on 8.5 while `/var/lib/cpn/php-default.json` claims 8.4.
- PHP Configurations **Set as host default** no longer leaves a blank 404 on `/server/php/configs/set-default`: the form POSTs to `/server/php/configs` with `op=set-default` (PRG back to the configs page), GET on the legacy `/set-default` path 303-redirects, and Actix registers GET+POST on one `web::resource` so the second method is not dropped.
- phpMyAdmin Open auto-login **503** after host PHP default / php-fpm thrash: `ensure_fpm_socket_for_ols` no longer unconditionally restarts php-fpm (reload when healthy; `systemctl reset-failed` + start when in `start-limit-hit`). Panel `/phpmyadmin` proxy heals a missing `cpn-phpmyadmin.sock` and retries once on backend 503 so `cpn-signon.php` reaches the UI again. Open auto-login no longer runs a full OLS listener refresh on every remint (that restart loop hit start-limit when SignonURL pointed at `/databases/phpmyadmin/open`).
- PHP Configurations unsaved-changes modal: use panel card surface (`--canvas`) so dark mode title/body stay readable; Cancel (secondary) and Abandon (danger) match pill button styles instead of unstyled borders.
- phpMyAdmin SSO after **Set as host default** (php-fpm restart): SignonURL now remints via `/databases/phpmyadmin/open` while the CPN panel session is valid; `cpn-signon.php` redirects there instead of plain-text "Sign-on token missing or expired." Proxy Location rewrite no longer prefixes panel routes with `/phpmyadmin`. Open clears stale PMA cookies; host-default apply refreshes the sign-on bridge, TempDir ownership, and OLS FPM socket.

### Changed

- Default panel password policy: minimum length **8** (was 12); special characters optional (uppercase and number still required; max 256; blocked-password list enforced). Installer/first-account copy and Security / Create User / Change password hints follow the policy.
- PHP Configurations (`/server/php/configs`): changing **Select PHP Version** auto-loads that version's settings. Unsaved basic/advanced edits show a modal (Cancel / Abandon changes / Save first). Load button remains as a `<noscript>` fallback.
- Server **Top Processes** (`/server/processes`): card toolbar with Refresh, truncated commands (full path in `title` tooltip), high-CPU highlight, and a stacked card layout under ~720px so CPU/MEM stay readable without horizontal scroll.

### Added

- **Site File Manager** full page at `/websites/files?domain=â€¦` (alias `/filemanager/site`): reuses the classic File Manager UI jailed to the site home (`/home/<domain>` or nested subdomain home). Manage banner and Files tab open that page (not Root FM). Path traversal and sibling sites are blocked.
- **Root File Manager** sidebar leaf under Administration (admins): top-level nav item to `/server/files`, also listed in menu search.
- **Root File Manager** (classic hosting file manager): full toolbar (Upload, New File, New Folder, Delete, Copy, Move, Rename, Edit, Compress, Extract), directory tree, and file table under `/server/files`, with aliases `/filemanager` and `/server/filemanager`. Admin-only; CSRF and same-origin checks on mutations; path traversal blocked; protected system paths refuse overwrite/delete; rate-limited dangerous ops. Starts at `/` for the panel owner (documented risk).
- Dashboard **Activity Board** under Recent Activity: admin-only tabs for Recent SSH Logins, Recent SSH Logs (with light SSH security review and hardening tips), Top Process (snapshot plus link to `/server/processes`), Traffic (`/proc/net/dev` counters), Disk IO (`/proc/diskstats`), and CPU Usage. Log lines are sanitized; mobile tab strip wraps or scrolls. Table tabs include search, default **10** per page, page indicator, Prev/Next, and Go to page (CPU Usage stays KPI-only).
- **Firewall manager** at `/security/firewall` (tabs: `?tab=rules`, `?tab=banned`, `?tab=trusted`): Start/Stop/Reload for firewalld, CPN-managed port rules with import/export, banned IPs (fail closed on trusted addresses), and SSH trusted / never-block IPs. Server IP and first admin login IP are auto-seeded and cannot be banned; panel listen port is kept open. Admin-only POSTs with CSRF + same-origin checks. Persists under `/var/lib/cpn/firewall-manager.json`.
- Password policy hints on Security hub, Create User, and Change password (min length from policy, max 256, uppercase/number required by default, special optional, blocked-password list).

### Notes

- Earlier `/security/firewall` was status-only (live firewalld dump + optional Enable http/https) because rule/ban management was deferred. This release adds the CPN-native manager UI.

### Added

- Server **PHP Configurations** (`/server/php/configs`): Basic Settings and Advanced php.ini editor per PHP version, Save Changes (backup under `/var/lib/cpn/php-ini-backups/`), Restart PHP, and **Set as host default** for system php-fpm / phpMyAdmin. Sidebar entry under Server; cross-linked with PHP Extensions. Admin-only POSTs with CSRF + same-origin checks.
- Installer failure UI **Open GitHub issue** opens `/issues/new` with a prefilled title and body (CPN version, OS, arch, kernel, install mode, failed step, sanitized error). Host IP addresses, MACs, tokens, passwords, and usernames are omitted or redacted. Status now exposes safe `os_pretty_name`, `arch`, and `kernel` on `environment` for that template.
- Server **PHP Extensions** manager (`/server/php/extensions`): select PHP version (default from `/var/lib/cpn/php-default.json`, prefer 8.5), Load Extensions, searchable install/uninstall table. Prefer an already-installed LiteSpeed `lsphpXX` tree; otherwise Remi/AppStream `php-*` (same surface as php-fpm / phpMyAdmin). Admin-only POSTs with CSRF + same-origin checks. **Set as host default** persists `php-default.json` and retargets php-fpm; does not force-install `lsphp` when Remi PHP is present (shared-path conflicts on EL).

### Fixed

- Host PHP default **Set as host default** now writes `/var/lib/cpn/php-default.json` before module apply so the Extensions/Configurations UI does not keep showing "not persisted yet" after a successful save. Module/package apply failures still surface as errors while the preference remains on disk.
- PHP Extensions on narrow viewports: card/stack layout so Install/Uninstall stay visible without horizontal scrolling; toolbar buttons stack instead of forcing an ultra-wide row.
- GET `/account/security/enroll-2fa/begin` (browser refresh after POST) no longer falls through to the installer SPA ("Could not query the installer"). It redirects to `/account/security/enroll-2fa`. Successful begin uses PRG to the same GET page. Extensionless unknown paths no longer serve installer `index.html`.

### Fixed

- Passkey register from **Edit profile** (or View/Edit URLs while the MFA gate overlays them) returns to `/account/users/modify` with a success notice so another passkey can be added. Dedicated `/account/security/enroll-2fa` enroll still unlocks to `/dashboard`. Register finish accepts an allowlisted `next` (same-origin relative `/account/users/...`, `/account/security...`, or `/dashboard` only).

### Changed

- Mandatory admin MFA enroll (`/account/security/enroll-2fa`): show an in-page **Register passkey** path alongside TOTP (same WebAuthn APIs as Modify User). Completing either TOTP or a passkey clears `totp_required` / unlocks the dashboard. Removed the dead "use Modify User after TOTP" hint (that page stays gated until MFA is enrolled).

- Install default PHP is **8.5** on AlmaLinux/RHEL 9+ (Remi). CLI and web installers offer 8.5 / 8.4 / 8.3 / 8.2. Missing packages fall back to the next branch with a clear log line; choice is stored in `/var/lib/cpn/php-default.json` and applied as the default `php_version` on new sites. See `to-do/PHP-INSTALL-DEFAULT-85.md`.

### Added

- Live reserved panel usernames list (`docs/reserved-usernames.txt` on `stable`) fetched with 24h disk cache and bundled fallback; blocked at first-admin setup, `cpn account create`, and rename.
- Live blocked passwords list (`docs/blocked-passwords.txt` on `stable`) with the same cache/fallback pattern; enforced via `password_meets_policy` on install, create, change, reset, and forced first-login change.
- Install first-admin UX: required non-reserved username; empty password auto-generates a strong secret shown once (CLI end / installer Complete screen); `must_change_password` when generated; panel admins require TOTP/passkey before full dashboard (`totp_required`, migration `0007_account_security_flags`).

### Notes

- GitHub raw URLs (override with `CPN_RESERVED_USERNAMES_URL` / `CPN_BLOCKED_PASSWORDS_URL`; offline tests: `*_OFFLINE=1`).
- Generated passwords are never logged; shown once in the installer UI/CLI only.

## [0.2.6-alpha.49] - 25/09/2026

Passkey Type column after `v0.2.6-alpha.48` (Cargo `0.2.6-alpha.49`).

### Added

- **Passkey authenticator Type**: Modify User (and related list surfaces) show a read-only Type beside Label and Created. Registration persists WebAuthn hints (`authenticatorAttachment`, `transports`, AAGUID when attested, backup/`credProps.rk`, and which register path succeeded). Friendly labels include Windows Hello, Security key (USB/NFC/Bluetooth), Browser / synced passkey, Platform authenticator, Security key, and Passkey when metadata is missing. Existing credentials without metadata show Passkey until re-registered (no invented types). Single Register passkey button unchanged.

## [0.2.6-alpha.48] - 24/09/2026

Windows Hello passkey registration on the single Register passkey button after `v0.2.6-alpha.47` (Cargo `0.2.6-alpha.48`).

### Fixed

- **Windows Hello enroll on localhost**: Presence-only create options used `userVerification: discouraged`, so Edge/Chrome Hello failed with `NotAllowedError` after the picker. Register now tries a platform ceremony first (UV required + congruent CredProtect, client sets `authenticatorAttachment=platform`), then silently retries presence-only security-key on `NotSupportedError` / `NotAllowedError`. One Register passkey button remains.

## [0.2.6-alpha.47] - 24/09/2026

Version UI reconnect (#302), single Register passkey (#303), and upgrade "Already up to date" / newest-release selection (#304) after `v0.2.6-alpha.46` (Cargo `0.2.6-alpha.47`).

### Fixed

- **Version Management UI post-upgrade reconnect** (#302): UI package upgrade/repair no longer calls `systemctl stop` on the live MainPID (that left the unit inactive and the browser on ERR_CONNECTION_RESET / "Waiting for panel after restart"). After a successful apply the panel schedules a detached reload (`systemd-run` / nohup), marks maintenance completed first, and the Version page polls the same browser origin (`localhost` vs `127.0.0.1`) until `/login` is back with a clear success or timeout message.
- **Passkey enroll UX** (#303): restore one **Register passkey** button on enroll-2fa and Modify User (no Windows Hello vs security-key split). Registration uses one presence-only ceremony (no CredProtect UV-required, no required resident key, no platform UV-required passkey path that steered Edge into Microsoft Password Manager). Client strips `hints` for a unified OS/browser picker; on `NotSupportedError` it silently retries with a cross-platform attachment hint. Status text is **Waiting for authenticator...**.
- **Upgrade Already up to date / newest tip** (#304): default `cpn-installer --upgrade` (no `--to`) picks the newest publishable GitHub Release (version-ordered; hollow empty-asset tips skipped) and refreshes the Releases cache when the cached tip lags the installed version. When the resolved tip equals installed (or is still older without an explicit `--to`), exit 0 with `Already up to date (X.Y.Z)` instead of a downgrade suggestion. Downgrade wording only when `--to` / `--downgrade` explicitly targets an older release.

## [0.2.6-alpha.46] - 24/09/2026

Passkey CredProtect fix after `v0.2.6-alpha.45` (Cargo `0.2.6-alpha.46`).

### Fixed

- **Passkey registration CredProtect incongruence**: Chrome/Edge rejected security-key create options when `userVerification` was preferred but the CredProtect extension required UV (`NotSupportedError: Requested protection policy is inconsistent or incongruent`). Security-key registration now uses presence-only keys (no UV-required CredProtect). Enroll UI momentarily offered separate Windows Hello and security-key buttons (superseded by `0.2.6-alpha.47`).

## [0.2.6-alpha.45] - 24/09/2026

Passkey registration fix after `v0.2.6-alpha.44` (Cargo `0.2.6-alpha.45`, #300).

### Fixed

- **Passkey / WebAuthn registration on lab NAT**: register with the security-key ceremony and `userVerification: preferred` so YubiKeys (touch; PIN optional) and Windows Hello work on `http://localhost:<panel_port>` (including host NAT port 2091). Credentials still store as Passkeys.
- **Clearer WebAuthn errors**: stop mapping every Chrome `NotAllowedError` (and W3C URL text) to "cancelled or timed out"; emit distinct friendly messages for Abort, NotAllowed, SecurityError, NotSupported, and InvalidState. Keep RP ID `localhost` plus `localhost`/`127.0.0.1` origin handling and `panel_public_url` support.

## [0.2.6-alpha.44] - 24/09/2026

Full CLI product uninstall after `v0.2.6-alpha.43` (Cargo `0.2.6-alpha.44`, #299).

### Added

- **CLI product uninstall**: `sudo cpn-installer --uninstall` (and `sudo cpn uninstall`) stops/disables `cpn-installer.service`, removes the `cpn-installer` package and leftover `/usr/bin/cpn*` / `/usr/local/bin/cpn*` binaries, and deletes `/var/lib/cpn` plus `/etc/cpn` unless `--keep-data`. Default keeps `/home/<domain>` website files and host MariaDB/OpenLiteSpeed. Optional `--purge-all` (CPN Docker volumes + webmail trees), `--purge-sites` (registered site homes, second confirmation), `--purge-stack` (common MariaDB/OLS packages), and `--dry-run`. Confirmation accepts `yes`/`y` or `no`/`n`; `--yes` skips prompts. Documented in `docs/CLI.md` and `docs/INSTALL.md`.

## [0.2.6-alpha.43] - 22/09/2026

`cpn doctor` and `/usr/local/bin` shadow cleanup after hot-deploy (Cargo `0.2.6-alpha.43`, #298).

### Added

- **`cpn doctor`**: health checks for `/usr/bin/cpn` and `/usr/bin/cpn-installer`, stale `/usr/local/bin` overrides, panel unit, `/login`, install-manifest core paths, and a host/plugin summary. Optional `sudo cpn doctor --heal` removes hot-deploy `/usr/local/bin/cpn*` overrides (then run `hash -r` in open shells).

### Fixed

- **Stale `/usr/local/bin/cpn` after hot-deploy cleanup**: upgrade/repair cleanup now removes `/usr/local/bin/cpn` and `cpn-installer` overrides (and `cpn.bak.*` leftovers) so PATH prefers RPM `/usr/bin`. Post-upgrade verify also checks CLI binaries. Documented in `docs/CLI.md` and `cpn-installer --help`.

## [0.2.6-alpha.42] - 22/09/2026

Upgrade self-kill fix after `v0.2.6-alpha.41`: orphan cleanup no longer `pkill`s the in-flight CLI `--upgrade`, and `upgrade.sh` heals active `/login` as success (Cargo `0.2.6-alpha.42`, #297).

### Fixed

- **Upgrade self-kill / false maintenance failure**: `stop_orphan_panel_listeners` no longer `pkill -x cpn-installer` the running CLI `--upgrade` process (lab symptom: `Terminated` / `Terminert`, unit left inactive, `upgrade.sh` "Panel maintenance was started but exited with an error"). Orphan cleanup now terminates other `cpn-installer` PIDs only. `upgrade.sh` heals the unit after maintenance and treats active `/login` as success when an older binary still exits early. Post-upgrade verify waits for the unit and HTTP before failing.

## [0.2.6-alpha.41] - 22/09/2026

MFA hardening after `v0.2.6-alpha.40`: survive MFA key loss with clear recovery, tolerant TOTP/backup code input, and lab passkey origin fixes (Cargo `0.2.6-alpha.41`).

### Fixed

- **MFA key loss / decrypt recovery**: do not mint a new AES key over existing TOTP ciphertext under `/var/lib/cpn/mfa/`. Decrypt failures show an operator recovery hint instead of silent invalid-code or rate-limit noise.
- **TOTP and backup code input**: accept spaced authenticator codes and backup codes with or without dashes (legacy dashed hashes still verify).
- **Passkey / WebAuthn lab origins**: allow `panel_public_url` origins; auto-redirect `127.0.0.1` to `localhost` before passkey login, register, and 2FA so the browser RP ID matches. Clearer SecurityError copy for labs.


## [0.2.6-alpha.40] - 22/09/2026

TOTP enroll dark-mode and backup-code Copy/Download, MFA enroll return to Modify User, sidebar ACL with owner markdown error messages, Version Management fork update source, Host packages sidebar cleanup, and related CI/fixups since `v0.2.6-alpha.39` (Cargo `0.2.6-alpha.40`).

### Added

- **Version Management fork source**: operators can point upgrades at a GitHub fork via `/var/lib/cpn/update-source.json` (mode 600) and optional token at `/var/lib/cpn/secrets/github-token`. Default remains `Control-Panel-Network/CPN-Control-Panel-Network`. Version check shows configured source tip and upstream official tip when using a fork. Panel APIs: GET/POST `/api/version-source` (POST admin-only). Per-fork release caches live beside the legacy `github-releases-cache.json` for the official repo.
- **Sidebar ACL visibility**: plans and ACL control which left-sidebar items a user can see or open; unauthorized deep links return 403. CPN owner can edit forbidden/error copy from Settings with a markdown editor.
- **cpn.newstargeted.com landing**: product introduction homepage under `site/` while `/install.sh`, `/upgrade.sh`, and `/cpn-bootstrap-lib.sh` keep serving bootstrap scripts. Sync with `scripts/sync-cpn-host-site.sh`; deploy notes in [HOST-SITE.md](HOST-SITE.md).
- **CLI MFA management**: `cpn totp status|disable|clear --username <user>` and `cpn mfa clear --username <user> --yes` clear TOTP and/or passkeys (plus pending WebAuthn ceremonies) from SSH without printing secrets. Passkey clear alone does not remove TOTP; use these when `/login/2fa` Authenticator code should stop after password sign-in.

### Changed

- **CLI destructive confirmation**: interactive prompts for `cpn mfa clear`, `cpn totp clear|disable`, `cpn passkey clear`, and other shared `confirm_delete` callers accept case-insensitive `yes`/`y` (and clear affirmatives like `yeah`/`ok`) or `no`/`n` (plus empty abort). `--yes` still skips the prompt. Previously only exact `YES` was accepted, which aborted lowercase `yes`.
- **Plugins sidebar**: remove the separate Host packages sidebar leaf; Host packages remain under Plugins (`/plugins?view=host`) with Store-matching Installed sections.

### Fixed

- **Upgrade panel restart on labs**: post-upgrade verification stops orphan foreground `cpn-installer` listeners (AddrInUse) before `systemctl restart`, so a leftover `sudo cpn-installer --web` no longer fails `cpn-installer.service is not active after restart` when the package apply already succeeded.
- **TOTP / 2FA enroll dark mode contrast**: form labels use `var(--ink)` instead of hardcoded slate; backup-codes and TOTP setup panels use theme-aware `.mfa-codes-panel` / `.mfa-totp-setup` (readable in light and dark). Applies to `/account/security/enroll-2fa` and Edit profile TOTP enrollment. Backup codes confirm adds **Copy to clipboard** (`navigator.clipboard` with `execCommand` fallback) and **Download** (`cpn-backup-codes.txt` via Blob).
- **MFA enroll return path**: after TOTP or passkey enroll from Modify User / Edit profile, return to `/account/users/modify` so more factors can be added (dedicated `/account/security/enroll-2fa` still unlocks to `/dashboard`).
- **Version Management fetch errors**: browser "Failed to fetch" on version checks and maintenance polls now surfaces actionable network/auth/service messages instead of opaque text.
- **Activity Board / dashboard hang on EL10**: when `firewalld` is installed but inactive, `firewall-cmd` can block forever on D-Bus (`Waiting on dbus connection...`). That blocked the whole `/dashboard` render after Activity Board started calling `firewall_status()`. Probes now check `systemctl is-active firewalld` first and apply a short timeout to host command helpers. Package `%posttrans` also `try-restart`s `cpn-installer` so RPM upgrades do not leave a deleted-inode process serving old UI.


## [0.2.6-alpha.39] - 13/09/2026

phpMyAdmin panel proxy assets, TempDir, and session binding (Cargo `0.2.6-alpha.39`).

### Fixed

- Panel `/phpmyadmin/` proxy no longer UTF-8-decodes response bodies (PNG/theme icons were corrupted to broken images; CSS/layout recovered).
- Create and chown `/var/lib/phpMyAdmin/{temp,upload,save,cache}` for the php-fpm pool user; set `$cfg['TempDir']` so the TempDir warning clears.
- Refresh TempDir ownership on every `/phpmyadmin` panel proxy request so a prior listener boot cannot leave dirs missing.
- Align phpMyAdmin cookie `Max-Age` and `$cfg['LoginCookieValidity']` with the CPN panel session TTL (12 hours).

### Security

- `/phpmyadmin/` continues to require a live CPN panel session.
- CPN `/logout` clears phpMyAdmin cookies under `/phpmyadmin` so PMA cannot stay open after panel logout.


## [0.2.6-alpha.38] - 13/09/2026

Auto SSL and SPF/DKIM/DMARC on domain create, DKIM store auto-create, mail client defaults, and CPN mail onboarding (Cargo `0.2.6-alpha.38`).

### Added

- On website create: ensure `/var/lib/cpn/dkim`, generate per-domain DKIM keys, upsert SPF/DKIM/DMARC (and MX/A when IP known) into local DNS zones, push to Cloudflare when configured (add-only).
- Auto-issue Let's Encrypt (or the install default SSL provider) after create; install `certbot` via dnf/apt when missing; fall back to SAN/HTTP-01 when Cloudflare DNS-01 is unavailable.
- `cpn site ready --domain` re-runs domain readiness for existing sites.
- Setup Wizard onboarding: hostname/rDNS notes, local vs external mail, skip rDNS checkbox (CPN branding only).
- Email Accounts: default Mail Client Configuration (POP3/IMAP/SMTP/Sieve) plus mailbox password for local Postfix/Dovecot provisioning.
- Migration `0006_mail_onboarding_ssl_defaults` persists Let's Encrypt as the default SSL provider for new sites (after WordPress `0004` and site-messages `0005`).
- Dedicated `/phpmyadmin` and `/phpmyadmin/{path}` panel routes so the mount cannot fall through to the installer SPA (`503 The web interface is not embedded`).
- phpMyAdmin configuration storage: create `phpmyadmin` DB, `pma__*` tables from `create_tables.sql`, and a local `cpn_pma` controluser. Control password is stored only under `/var/lib/cpn/phpmyadmin/control.secret` (mode 600) and wired into `/etc/phpMyAdmin/config.inc.php`.

### Fixed

- Proxy retries once after re-wiring the OLS `:8081` listener when the backend is briefly unreachable.

### Notes

- Cloudflare IP allowlists remain add-only.
- Coordinates with Email MTA-STS/BIMI plugins for additional DNS records.
- Lab Let's Encrypt FAIL without public DNS is expected and does not block create/readiness.
- Open auto-login and OLS listener setup both call the phpMyAdmin storage ensure path.
- CPN branding only; control credentials are never logged or shown in URLs.


## [0.2.6-alpha.37] - 13/09/2026

WordPress installer plus phpMyAdmin Open auto-login via panel reverse-proxy (Cargo `0.2.6-alpha.37`).

### Fixed

- WP-CLI phar runs via `php -d memory_limit=512M` (and `WP_CLI_PHP_ARGS` for system `wp`) so `wp core download` does not die on 128M PHP CLI defaults.
- **Open phpMyAdmin (auto-login)** no longer redirects to guest-only `http://127.0.0.1:8081/` (hangs under VirtualBox NAT). It redirects to same-origin `/phpmyadmin/cpn-signon.php?token=...` on the panel port.
- Sign-on config is written to distro `/etc/phpMyAdmin/config.inc.php` (EL loads that path, not only the share copy), with `PmaAbsoluteUri=/phpmyadmin/`.
- Make `/etc/phpMyAdmin` and `config.inc.php` readable by php-fpm (`nobody`) so sign-on auth actually loads (previously root-only, so Open fell back to the cookie login form).

### Added

- Editable suspend messages and site-ready placeholder under Settings (migration `0005_site_messages`).
- CPN-native WordPress installer and manager under Hosting (WP-CLI install, plugin preinstall, manage tabs, MariaDB provisioning). Migration `0004_wordpress_sites`.
- Panel reverse-proxy mount `/phpmyadmin/` to loopback OLS/nginx `:8081` (session required), matching the webmail proxy pattern.
- Open control uses `target=_blank` so the panel page stays open.

### Notes

- Host `:8081` NAT forward is optional; panel port alone is enough.
- CPN branding only; secrets are never shown in the Open URL.

### Changed

- **Email -> MTA-STS** and **Email -> BIMI** are gated behind free Plugin Store packages mtaSts and bimi (CPN-Plugins). Sidebar and hub tiles stay hidden until install; direct URLs show an install-from-store message. Policy/DNS behavior is unchanged after unlock.

## [0.2.6-alpha.36] - 13/09/2026

Cloudflare OAuth DNS link, panel API tokens, versioned SQL migrations, and OpenLiteSpeed WebAdmin alignment with the CPN admin account (Cargo `0.2.6-alpha.36`).

### Added

- At first-account setup, when OpenLiteSpeed is installed, WebAdmin htpasswd is set to the CPN admin username and the same password (re-hashed as apr1/bcrypt for OLS). CPN panel PBKDF2 hashes are not reversible and are never copied into htpasswd.
- `/server/openlitespeed`: Reset WebAdmin to CPN admin account (confirm checkbox + password confirmation) for later OLS installs or drifted credentials. Username field prefills the CPN admin. Copy: "Uses your CPN admin account by default."
- OLS install journal notes when alignment happens at first-account setup vs when a Reset is required.
- Panel API Access (`/account/api-access`): issue, list, and revoke opaque `cpn_` tokens (SHA256 hash at rest; scopes read/dns/admin). Bearer tokens authenticate panel routes alongside session cookies.
- Cloudflare OAuth on API Settings: PKCE connect via `dash.cloudflare.com/oauth2/*`, manual API token fallback, scopes `zone.read dns.write offline_access`. OAuth is DNS link only; CPN account login stays primary.
- Versioned migrations `0001` to `0003` under `sql/` with ledger `schema_migrations.json`; JSON store hooks plus optional `sqlite3 panel.db` apply. Migrations run at panel startup and after upgrade/repair.

### Notes

- Passwords are never logged or shown after save. Guests and manual Set WebAdmin password remain available.
- Lab smoke: after Reset or fresh install+account, `https://127.0.0.1:7080/login.php` accepts the CPN admin credentials (NAT forward `:7080` if needed).
- Register a Cloudflare OAuth app redirect URI matching your panel public URL (for example `http://127.0.0.1:2090/dns/cloudflare/oauth/callback` in NAT labs). See `to-do/CLOUDFLARE-OAUTH.md`.
- Set panel public URL (`cpn network set-public-url`) when OAuth callbacks must use a host NAT port instead of guest loopback.
- Tip `0.2.6-alpha.35` is the BOM/RPM packaging fix only; this tip ships CF OAuth + API Access after that merge.

## [0.2.6-alpha.35] - 12/09/2026

Fix RPM packaging failure: strip UTF-8 BOM from the installer spec so EL9/EL10 builds succeed (Cargo `0.2.6-alpha.35`).

### Fixed

- `packaging/cpn-installer.spec` no longer starts with a UTF-8 BOM (rpmbuild reported `Unknown tag: Name` on alpha.33/alpha.34).
- Restored correct UTF-8 Spanish changelog/description text that had been double-encoded on Windows.
- `scripts/sync-version.sh` and `scripts/build-rpm.sh` strip a leading BOM before writing or rpmbuild; `scripts/check-version-sync.sh` fails CI if a BOM is present.

### Notes

- `v0.2.6-alpha.34` remains tagged without EL9/EL10 RPM assets (retag avoided). Use alpha.35 RPM assets after this release, or DEB/Windows from tips where those jobs succeeded.

## [0.2.6-alpha.34] - 12/09/2026

Finish AppsÃ¢â€ â€™Plugins UI unification: one Plugins system in sidebar, website manage, and redirects (Cargo `0.2.6-alpha.34`).

### Fixed

- Website manage Plugins tab no longer splits **Site Apps** vs **Plugins**; one Plugins tile (plus Backups).
- Sidebar search and dashboard tools no longer advertise a standalone Apps destination.
- `/apps` issues a **301** to `/plugins?view=host`; with `domain=` it lands on site Plugins (`/plugins?domain=...`).
- Scaffold `PanelShell` nav matches Rust: Plugins with Host packages child, no Apps leaf.

### Notes

- `cpn app` CLI remains an alias; Host packages UI copy stays under Plugins.

## [0.2.6-alpha.33] - 12/09/2026

Clean2 lab epic: Plugin Store without a site, Apps folded into Plugins, feature gates, firewall enable, OLS WebAdmin users, phpMyAdmin auto-login, malware paid/free paths (Cargo `0.2.6-alpha.33`).

### Fixed

- Plugin Store (`/plugins?view=store` and legacy `?view-store`) loads the CPN-Plugins catalog even when no website exists yet; install still requires a domain.
- `upgrade.sh` / `preUpgrade.sh` retry with `rpm --oldpackage` / apt `--allow-downgrades` when an explicit `-b` / `CPN_RELEASE_TAG` pin targets an older package than installed.

### Added

- Plugins **Host packages** tab (former `/apps`); `/apps` redirects to `/plugins?view=host`; `cpn app` CLI unchanged.
- Sidebar/hub gates for Fail2ban, Firewall tooling, Malware scan, and removal of standalone Apps link until/unless package-backed.
- Firewall page: enable firewalld + http/https on AlmaLinux; writes CPN firewall journal.
- Open OLS: set WebAdmin password, add/remove guests via htpasswd (passwords never echoed after save).
- phpMyAdmin: OpenLiteSpeed loopback `:8081` wiring and panel auto-login sign-on token.
- Malware: free ClamAV status; paid News Targeted API probe from `/var/lib/cpn/malware.json` (`api_token`, optional `api_base`).

### Notes

- Fail2ban remains a CPN-Plugins catalog entry (`fail2ban`); sidebar appears after the host package/plugin is installed.
- Cloudflare DNS still needs `/var/lib/cpn/cloudflare.json` token on the lab before Sync works. IP allowlists stay add-only.

## [0.2.6-alpha.32] - 12/09/2026

Restore email-based panel password recovery on the web UI (Cargo `0.2.6-alpha.32`).

### Fixed

- `/forgot-password` again shows a username/email form that posts to the reset API and emails a one-time `/reset-password?token=...` link (SMTP or local Postfix when available).
- Re-registers `forgot_password_submit`, `reset_password_page`, and `reset_password_submit` routes removed by the installer/login UX change.
- Keeps `sudo cpn password` as an operator SSH/console fallback on the same page, not the only recovery path.
- Installer recovery-email hint copy again describes the forgotten-password email flow.

### Notes

- Ack responses stay non-enumerating: matching accounts get mail when delivery works; the page does not confirm whether an account exists.
- Lab without public DNS should use a reachable panel base (for example forwarded `http://127.0.0.1:2090`) so reset links open.

## [0.2.6-alpha.31] - 12/09/2026

GitHub Releases rate-limit resilience: authenticated API when configured, last-good cache, and direct CDN tip fallback when the API returns 403/429 with an empty cache (Cargo `0.2.6-alpha.31`).

### Fixed

- Version Management / `--version-check` no longer leave Latest empty under unauthenticated API 403 when tip packages are still downloadable from GitHub Releases CDN URLs.
- Running / Installed stay populated from local RPM/binary; UI softens the status line when a tip was resolved via cache or direct download.
- `install.sh` / `upgrade.sh` send `CPN_GITHUB_TOKEN` / `GITHUB_TOKEN` / `/var/lib/cpn/secrets/github-token` on API calls, and fall back to direct `SHA256SUMS` tip resolution when the list API fails.

### Notes

- Never commit GitHub tokens. Lab smoke: `sudo install -m 600` the token file under `/var/lib/cpn/secrets/`.
- Host scripts: `https://cpn.newstargeted.com/install.sh` / `upgrade.sh` with `-b` / `--ref` pin; see `docs/INSTALL.md`.

## [0.2.6-alpha.30] - 12/09/2026

OpenLiteSpeed / LiteSpeed Enterprise WebAdmin entry points in the CPN panel sidebar, plus LiteSpeed plan tier and package upgrade/downgrade management (Cargo `0.2.6-alpha.30`).

### Added

- Sidebar **Server** links: **Open OLS** (when OpenLiteSpeed is installed) and **Open OLSE** (when LiteSpeed Enterprise is installed), gated like phpMyAdmin/webmail.
- Server hub tiles and Dashboard Software tools for the same Open OLS / Open OLSE / LiteSpeed plans routes.
- `/server/openlitespeed` and `/server/litespeed-enterprise` pages with **Open WebAdmin** (default `https://127.0.0.1:7080`, or admin_config / panel override). Notes TLS self-signed lab certs.
- `/server/litespeed` LiteSpeed plans & versions: owned LSWS tiers (Web Host Lite / Essential / Professional / Enterprise / Elite), deep links to LiteSpeed store owned + support catalogs, serial apply to `serial.no`, WebAdmin URL override, OLS package upgrade/downgrade. Secrets in `/var/lib/cpn/litespeed.json` (mode 600); purchase stays on the LiteSpeed store.

### Notes

- Does not scrape LiteSpeed store credentials. Plan purchase happens on store.litespeedtech.com; CPN applies serial + package ops.
- Host scripts: `https://cpn.newstargeted.com/install.sh` / `upgrade.sh` with `-b` / `--ref` pin; see `docs/INSTALL.md`.

## [0.2.6-alpha.29] - 12/09/2026

Ship merged SnappyMail panel proxy fixes (#168) and quiet optional httpd/caddy upgrade probes (#169) as a tip RPM (Cargo `0.2.6-alpha.29`). Published `v0.2.6-alpha.28` was cut before those merges, so labs that upgraded to `.28` still got empty `404` on `/snappymail/` (catch-all method AND bug) and HTML MIME for `/snappymail/v/*/static/**`.

### Fixed

- Tip package now includes the webmail catch-all `guard::Any` OR methods, `/snappymail` + `/snappymail/` + `/snappymail/index.php` proxy to login HTML, and `/snappymail/v/{ver}/static/**` passthrough with real JS/CSS Content-Type.
- Missing `httpd`/`caddy` units on OpenLiteSpeed hosts are skipped quietly during upgrade verify (#169).

### Notes

- Host scripts: `https://cpn.newstargeted.com/install.sh` / `upgrade.sh` with `-b` / `--ref` pin; see `docs/INSTALL.md`.

## [0.2.6-alpha.28] - 12/09/2026

Combined tip: SnappyMail blank-page proxy fix + preferred mailbox picker, plus GitHub Releases disk cache packages from #164 (Cargo `0.2.6-alpha.28`). Published `v0.2.6-alpha.27` still pointed at the #166 packaging commit, so RPMs lacked `github-releases-cache`.

### Fixed

- Panel catch-all used chained `.method()` guards that AND together, so `/snappymail/*` never reached the PHP-FPM proxy (empty 404 / blank SnappyMail). Methods are now OR'd via `guard::Any`.
- Nginx webmail config accepts `index.php/` PATH_INFO for the SnappyMail SPA, and heals loopback docroot when SnappyMail is preferred but Roundcube was still rooted on `:8080`.
- Open SnappyMail / Roundcube lands on the login UI (with optional Email / `_user` prefill), not `#/mailbox/INBOX` before authentication.
- Panel mount strip collided with SnappyMail's own `/snappymail/v/{ver}/static/**` asset URLs: `/snappymail/v/...` became `/v/...`, nginx fell back to `index.php` (HTML), and the browser refused JS/CSS MIME types. Proxy now keeps the `/snappymail/v/...` backend path.

### Changed

- Email > Webmail preferred open account is a searchable mailbox picker from Email Accounts (clearable). Prefill only; true SSO still needs a future secure secret store.

### Notes

- Includes Releases cache / searchable Version Management picker already on `stable` at `47f2f6f`.
- Host scripts: `https://cpn.newstargeted.com/install.sh` / `upgrade.sh` with `-b` / `--ref` pin; see `docs/INSTALL.md`.

## [0.2.6-alpha.27] - 12/09/2026

Guest-matched EL RPM selection, Version Management searchable picker, and GitHub Releases disk cache (Cargo `0.2.6-alpha.27`). Retags the EL fix that landed on `stable` after `v0.2.6-alpha.26` was already published from the pre-fix tip.

### Added

- Disk cache at `/var/lib/cpn/github-releases-cache.json` (TTL default **30 minutes**, `CPN_RELEASES_CACHE_TTL_SECS`). Manual "Check for updates" min interval **60 seconds** (`CPN_RELEASES_CHECK_MIN_INTERVAL_SECS`).
- On GitHub HTTP 403/429 (or network failure): serve last good cache when present; English note such as "Checked recently; showing cached results" / try again in N seconds. No tight retry loop.
- Optional higher API limits via `CPN_GITHUB_TOKEN` / `GITHUB_TOKEN` or `/var/lib/cpn/secrets/github-token` (never committed). ETag / If-None-Match supported.
- Version Management searchable release typeahead; MariaDB/OLS/PHP refresh on upgrade when already installed (no database drops).

### Fixed

- Maintenance / Version Management installs the guest-matched `.elN` RPM via `compatible_package_asset`, not the first GitHub `.rpm` (often `.el10` before `.el9`). Fixes AlmaLinux 9 labs that failed with `libc.so.6(GLIBC_2.39)` / generic `Package install failed (dnf/rpm)`.
- `install_rpm` surfaces the real dnf/rpm stderr in the UI.
- Version Management progress label shows a numeric percent (example: `60% installing: ...`).
- Installed package prefers live `rpm -q` (mapped to Cargo prerelease) when the install-manifest is stale (example: manifest `0.2.2-alpha.17` vs RPM `0.2.6-alpha.24`).
- Phantom Installed package `1.0.0`/`1.0.1` when RPM is already `0.2.x` (manifest reconcile + RPM NVR to Cargo prerelease mapping).

### Notes

- Cache applies to Version Management, `--version-check`, and upgrade release discovery (`list_releases` / `find_release`).
- Host scripts: `https://cpn.newstargeted.com/install.sh` / `upgrade.sh` with `-b` / `--ref` pin; see `docs/INSTALL.md`.
## [0.2.6-alpha.26] - 12/09/2026

Ship Email webmail UX, MTA-STS/BIMI, and tip RPM helpers as a GitHub Release tip (Cargo `0.2.6-alpha.26`). Prior `v0.2.6-alpha.25` tag pointed at pre-webmail tip.

### Notes

- Includes changelog items from `0.2.6-alpha.24` (webmail / MTA-STS / BIMI) and `0.2.6-alpha.25` (Version-Release tip RPM accept).
- EL-matched RPM maintenance fix shipped in **0.2.6-alpha.27** (not in the original `v0.2.6-alpha.26` package binaries).

## [0.2.6-alpha.25] - 12/09/2026

Webmail UX + MTA-STS/BIMI (from alpha.24 line) plus same Version-Release tip RPM accept during maintenance (Cargo `0.2.6-alpha.25`).

### Fixed

- Compare RPM Version-Release before/after dnf so tip re-runs after `upgrade.sh` succeed even when NEVRA string compares fail.

## [0.2.6-alpha.24] - 12/09/2026

Email webmail UX (SnappyMail/Roundcube), MTA-STS/BIMI DNS helpers, and harder same-NEVRA RPM apply (Cargo `0.2.6-alpha.24`).

### Added

- **Email > Webmail**: detect installed SnappyMail/Roundcube on disk (fixes false "Not configured yet" after panel restart). Open client, Admin Panel, regenerate public path, auto-login Email prefill (best-effort), and optional internal iframe at `/email/webmail/app`.
- Panel reverse-proxy for the configured webmail mount (default `/snappymail` or `/roundcube`) to loopback PHP-FPM `127.0.0.1:8080`.
- Built-in settings fields for `snappymailWebmail` / `snappymailAdmin` / `roundcubeWebmail` plugins (auto-login, internal embed, public path) plus Open / Admin / Regenerate actions.
- Sidebar: active webmail plugins with Show in sidebar appear under **Email** (not only Installed plugins).
- **Email > MTA-STS** and **Email > BIMI**: policy storage, recommended DNS, copy-friendly UI, optional Cloudflare add/update push (no unrelated deletes). Honest notes that receivers/MTA and brand indicators matter more than SnappyMail/Roundcube logo support.

### Changed

- Install manifest preserve list includes `webmail-panel.json` and `email-auth/`.

### Fixed

- `install_rpm` checks installed NEVRA before dnf, and falls back to `rpm -Uvh --force` so same-tip maintenance after package upgrade no longer fails with Package install failed (dnf/rpm).

## [0.2.6-alpha.23] - 12/09/2026

Same-NEVRA success during forced same-version upgrade after bootstrap `upgrade.sh` (Cargo `0.2.6-alpha.23`).

### Fixed

- `cpn-installer --upgrade` treats an already-installed tip RPM as success even when the same-version path sets `force` (previously only non-force runs skipped reinstall).

## [0.2.6-alpha.22] - 12/09/2026

Allow leftover retired `1.0.0`/`1.0.1` package identities to move onto current `0.2.x-alpha` via official upgrade, plus `-b`/`--ref` pin for bootstrap scripts (Cargo `0.2.6-alpha.22`).

### Added

- Bootstrap `-b REF` / `--branch REF` / `--ref REF` (and `CPN_BRANCH`) on `install.sh` / `upgrade.sh`: pin packages to a matching GitHub Release tag (`REF` or `vREF`). Shared helpers in `scripts/cpn-bootstrap-lib.sh`. Docs: [INSTALL.md](INSTALL.md).
- Host serves `cpn-bootstrap-lib.sh` next to `install.sh` / `upgrade.sh`.

### Fixed

- Official `upgrade.sh` / `cpn-installer --upgrade` treats installed `1.0.0` or `1.0.1` (GitHub retag leftovers) as a **retag migration** onto published `0.2.x`, not a hostile downgrade. Uses `rpm -Uvh --oldpackage` (erase+install fallback) or `apt-get --allow-downgrades`. Non-interactive; no extra confirmation beyond running the official upgrade path.
- Stops DNF/RPM failures of the form "same or higher version already installed" when replacing those retired identities with tip `0.2.x-alpha` RPMs.

### Notes

- Docker opt-in remains `upgrade.sh --bypass` or `CPN_UPGRADE_BYPASS=1` (unchanged from alpha.21).
- `1.0.0-dev` is an optional tracking branch name, not a stable 1.0 product release.

## [0.2.6-alpha.21] - 11/09/2026

Safer upgrades: auto panel maintenance from `upgrade.sh`, allowlisted stale packaging cleanup, post-upgrade service verify, and opt-in Docker refresh via `--bypass` (Cargo `0.2.6-alpha.21`).

### Added

- After a successful package upgrade, `scripts/upgrade.sh` (and `preUpgrade.sh` when it delegates) **automatically runs** `cpn-installer --upgrade` when a panel install is detected (`/var/lib/cpn/install-manifest.json` or `panel-bootstrap.json`). Primary path no longer asks the operator to run maintenance by hand.
- Post-upgrade **cleanup** of stale CPN packaging/staging only (`/var/tmp/cpn-upgrade-*`, `/var/tmp/cpn-gpg-*`, installer status temp, `.bak`/`.old` installer binaries, obsolete `/opt/cpn-webmail` extract dirs). Preserves websites, apps, Docker stacks/volumes, plugins, SSL, MFA, `/etc/cpn`, and `/var/lib/cpn` configs. When in doubt, keep; skipped preservations are logged.
- Post-upgrade **verification** of panel service + `/login`, enabled web server units, MariaDB/MySQL when present, webmail/php-fpm when installed, and mail units when active. Required failures abort maintenance with a clear English error.
- Opt-in Docker refresh: `cpn-installer --upgrade --bypass` or `CPN_UPGRADE_BYPASS=1` / `upgrade.sh --bypass`. Refreshes only CPN-managed compose under `/var/lib/cpn/docker` and containers labeled `com.cpn.managed=1`. Preserves volumes. Default: leave all Docker stacks as-is.

### Changed

- Install manifest default preserve list expanded (MFA, SSL, docker prefs, listen_port, panel URLs, `/etc/cpn`, `/home`).

## [0.2.6-alpha.20] - 11/09/2026

Version Management UI, empty-asset release skip, and same-NEVRA upgrade tolerance (Cargo `0.2.6-alpha.20`).

### Added

- **Version Management** (`/settings/version`): panel admins can list GitHub releases and run upgrade / downgrade / repair from the web UI with two-step confirm and a live progress bar (`GET /api/maintenance/status`). Panel session auth is accepted alongside the installer token for version-check and maintenance APIs (fixes HTTP 401 on the settings page).

### Changed

- `POST /api/maintenance` requires `confirm_execute: true` for upgrade/downgrade/repair (installer UI and CLI send it). Downgrade still requires `confirm_downgrade`.
- Install/upgrade/preUpgrade release selection skips tags that have no matching package assets yet (for example a just-published prerelease while the Release workflow is still uploading), and falls through to the newest release that has `SHA256SUMS` plus an elN/arch RPM or arch `.deb`.

### Fixed

- `cpn-installer --upgrade` treats an already-installed same NEVRA RPM as success (bootstrap `upgrade.sh` may have installed the package before the installer binary runs).
- CLI help docs note that `--help` is a flag on `cpn` / `cpn-installer`, not a bare shell command.

## [0.2.6-alpha.19] - 11/09/2026

Cool live SSH MOTD and `cpn panel url` (Cargo `0.2.6-alpha.19`). Includes prior tip work from `0.2.5-alpha.19` (password-reset MIME / public URL).

### Added

- Cool CPN-branded interactive SSH MOTD (`/etc/profile.d/cpn-motd.sh`): ASCII banner, "This server has installed CPN", live login URL(s), start hints, load/CPU/RAM/disk/uptime. English only; CPN branding only; no passwords.
- Operator commands: `cpn panel url`, `cpn panel status`, `cpn info` (status alias), and `cpn panel install-motd` (root). `--raw` for scripts; `--motd` for indented MOTD embedding.
- MOTD resolves login URL(s) **live** on every interactive SSH login by calling `cpn panel url --motd` (fallback: `/etc/cpn` world-readable mirror, then `/var/lib/cpn`). Changing the panel port in the UI updates the next SSH banner without reinstall.
- Non-secret login facts (`listen_port`, `panel_public_url`, `panel_hostname`) are mirrored to `/etc/cpn/` (mode 644) whenever the panel writes them, so non-root SSH users see the same live URL while `$CPN_DATA_DIR` stays mode 700 for secrets.

### Changed

- Panel-ready banner prefers live `panel_public_url`, then hostname, then loopback listen port, and points operators to `cpn panel url`.

## [0.2.5-alpha.19] - unreleased (folded into 0.2.6 tip)

Password-reset MIME / DNS reachability fix line (Cargo was `0.2.5-alpha.19`). Not published as a GitHub Release; carried into `0.2.6-alpha.19`.

### Fixed

- Password-reset emails no longer use quoted-printable body encoding that turned `token=...` into `token=3D...` in raw MIME (broken clickable links). Bodies use 7bit (or base64 when needed) so query strings stay intact.
- Reset and login links no longer blindly prefer a panel hostname that has no public DNS. Operators can set an **external panel URL** (`panel_public_url`) used first for emails and status URLs; otherwise hostname HTTPS; otherwise `http://127.0.0.1:LISTEN_PORT`.
- When the primary email link differs from hostname HTTPS and/or the guest loopback listen URL, the reset email lists those as alternate links (helps VirtualBox NAT and private hostnames).
- Trailing slash is accepted on `panel_public_url` (normalized away). Old-port redirect helpers keep using the request Host instead of forcing loopback.

### Added

- Persist optional external panel base URL: `cpn network set-public-url --url http://127.0.0.1:2089` / `clear-public-url`, installer network step, CLI install prompt, and Settings Change Port form. Stored under `/var/lib/cpn/panel_public_url` (mode 600).

### Changed

- Bootstrap scripts and in-panel upgrade default to the newest **non-draft** GitHub Release including **alphas**. Optional `CPN_STABLE_ONLY=1` skips prereleases when a future non-prerelease Latest exists.
- Official install/upgrade one-liners use `cpn.newstargeted.com` first, then GitHub raw (`stable/scripts/install.sh` / `upgrade.sh`) when the site is down (`curl -fsSL` / wget chain). Prefer `/upgrade.sh` in user-facing copy; `preUpgrade.sh` remains a GitHub alias.

## [0.2.4-alpha.19] - 11/09/2026

Renamed from former **`v1.0.1`** (tag and release removed). Same signed artifacts; package filenames inside the release still say `1.0.1` so SHA256SUMS / GPG stay valid. GitHub prerelease only (no stable Latest).

### Fixed

- Forgot-password emails now include a **one-time, time-limited reset URL** (`/reset-password?token=...`) instead of an operator-only notice that only linked to `/login`.
- Reset page validates policy, consumes the token once, and signs the user into the panel after a successful password change.
- Installer cancel unit test accepts English `cancelled` as well as Spanish `cancelada` (English-default installer).

### Added

- After a successful web or CLI install, CPN **enables and starts** `cpn-installer.service` so `/login` stays up after SSH disconnect and across reboot (package `%post` only reloads systemd; it did not enable the unit).
- Optional remote bind persistence: when install/start used `--allow-remote` / `CPN_ALLOW_REMOTE=1`, CPN writes `/var/lib/cpn/allow_remote` and a systemd drop-in (`Environment=CPN_ALLOW_REMOTE=1`). Default remains localhost bind.
- End-of-install / MOTD English hints: login URL, `systemctl` manage lines, and VirtualBox NAT host-forward tip (`2089` -> guest port => `http://127.0.0.1:2089/login` on the host).
- CPN-branded SSH login MOTD (`/etc/profile.d/cpn-motd.sh`): panel version, login URL(s), start hints, and host resource stats (load, CPU load-based, RAM, disk `/`, uptime). Installed after a successful web or CLI install, and self-healed when starting `cpn-installer --web` as root. English only; CPN branding only; no passwords.
- Short English "panel ready" summary when starting the panel via `--web` / systemd (URL, port, version; password file path only when applicable elsewhere).
- Interactive SSH/CLI installer path: `sudo cpn-installer --cli` (alias `--ssh`). Prompts for web engine, database, phpMyAdmin, panel port, optional hostname, optional mail, and first account without opening a browser.
- Mode choice on interactive TTY when no front-end flag is passed: Web UI or SSH/CLI. Flags: `--web` / `--ui`, `--cli` / `--ssh`. Non-TTY and systemd default to the web UI (`ExecStart=... --web`).
- After the CLI Summary (and on the web network step): choose **Minimal** or **Full detailed** install logging for that run. Minimal shows high-level progress only; Full streams package-manager output. Failures always surface. Full transcript remains in `installation.log`.

### Fixed (installer)

- Installer UI language defaults to English regardless of guest OS/browser locale (previous fallback incorrectly preferred Spanish). Language selector still offers English, Spanish, and Norwegian.
- SnappyMail HTTP validation: OpenLiteSpeed no longer 301-redirects `/data` before deny; rewrite returns 403 for bare and slashed sensitive paths. Health check also rejects redirect chains that end in HTTP 200.
- Missing legacy `cpn-webmail` systemd unit: disable is skipped quietly when the unit file is absent.
- Proxy-front nginx package install leaves nginx stopped so it does not fight OpenLiteSpeed for `:80` before the front is wired.
- Post-install panel not listening: successful installs now enable/start `cpn-installer.service` instead of leaving the unit disabled.

### Changed

- Installer console, recipe titles, wait heartbeats, and install-engine errors default to English (same English-default policy as the UI locale).
- Long package-manager waits keep progress messaging that reads as in-progress, not failed/hung.
- README and CLI docs describe Web UI vs SSH/CLI invocation.

## [0.2.3-alpha.19] - 11/09/2026

Renamed from former **`v1.0.0`** (tag and release removed). Same signed artifacts; package filenames inside the release still say `1.0.0` so SHA256SUMS / GPG stay valid. GitHub prerelease only (no stable Latest).

First post-`0.2.2` alpha packaging cut after the `0.2.x` line. Install and upgrade from signed GitHub Release packages (EL9/EL10 RPM, Ubuntu/Debian `.deb`, Windows Phase A zip). Prefer a disposable test host; keep backups.

### Highlights

- Official install one-liner via `https://cpn.newstargeted.com/install.sh`, with GitHub raw fallback on `stable`.
- Upgrade one-liner via root `preUpgrade.sh` / `scripts/upgrade.sh` (pin with `CPN_RELEASE_TAG` when needed).
- Signed releases: `SHA256SUMS`, GPG signatures, RPM signing, SBOM, and GitHub provenance attestation.
- Web installer embeds the React UI, reports progress over WebSockets, and can bind remotely with `--allow-remote` (HTTP; trusted networks only).
- Operator CLI (`cpn`) for accounts, websites, network, plugins, host apps, and packages.
- Panel UI: responsive sidebar (hamburger/drawer), nested nav, light/dark toggle, traffic-light CPU/RAM/Disk gauges, feature-gated hub tiles.
- Hosting foundations: OpenLiteSpeed / Nginx / Caddy recipes, MariaDB Manager defaults with phpMyAdmin, Postfix fallback when SMTP is unset, SnappyMail webmail path.
- Per-site SSL modes (Let's Encrypt, ZeroSSL, Cloudflare CA, custom, none), Cloudflare DNS helpers, Wildcard/SAN coverage options.
- Safe jailed SFTP per website and subdomain; site registry and backups under domain homes.
- Plugins and themes catalogs (Control-Panel-Network org), domain-keyed install paths, ACL for install/reinstall/uninstall.
- Account security: TOTP 2FA and Passkeys (WebAuthn); MFA material stored per install under `/var/lib/cpn/mfa/`.
- Default panel port **2087** (Cloudflare-friendly), choosable at install and changeable later.

### Install and packaging (0.2.x ÃƒÂ¢Ã¢â‚¬Â Ã¢â‚¬â„¢ 0.2.3-alpha.19)

- Bootstrap scripts detect AlmaLinux / Rocky / RHEL (EL9/EL10) or Ubuntu / Debian and refuse unsupported OS versions closed.
- Manual RPM/DEB/Windows zip install paths documented in the README and [RELEASES.md](RELEASES.md).
- Release workflow publishes matching `el9` / `el10` RPMs, `.deb`, Windows zip, checksums, and signatures for each tagged release.
- `scripts/sync-version.sh` keeps Cargo.toml and RPM Version/Release aligned (no hyphen in RPM Version).

### Panel and operator UX (selected 0.2.x work)

- Dashboard gauges with green/orange/red thresholds.
- Users & Plans, Security, and Settings hubs with real icons and populated tiles.
- Notifications popover that is not clipped by the sidebar.
- Sidebar brand, page/feature search, and privacy-blurred host IP reveal/copy.
- Installer language select (en/es/nb); first-account setup with lowercase default `admin`.
- Login Remember me stores username only.

### Platform notes

- Primary smoke targets: AlmaLinux 9 / 10 and Ubuntu 22.04 / 24.04.
- Windows Server remains Phase A (no Linux web/mail recipe parity).
- EL8 has no native release RPM while the OpenSSL 1.1 / WebAuthn constraint remains.
- See [SUPPORT.md](SUPPORT.md) for supported, partial, and refused guests.

### Upgrade from 0.2.2 alphas

```bash
sh <(curl https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/preUpgrade.sh || wget -O - https://raw.githubusercontent.com/Control-Panel-Network/CPN-Control-Panel-Network/stable/preUpgrade.sh)
sudo cpn-installer --upgrade
```

Pin with `CPN_RELEASE_TAG=v0.2.3-alpha.19` or `CPN_RELEASE_TAG=v0.2.4-alpha.19` when you need a specific cut.

## [0.2.2] alphas (summary)

Pre-1.0 development line (`v0.2.2-alpha.1` ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â¦ `v0.2.2-alpha.18`). Notable themes:

- Install/upgrade bootstrap one-liners and News Targeted `/install.sh` mirror.
- Release signing, checksums, GPG, SBOM, and provenance.
- Panel auth (session cookie, login without installer token after bootstrap).
- Sidebar/layout, gauges, hubs, plugins/themes, Cloudflare DNS / SSL coverage.
- MariaDB + phpMyAdmin defaults, SnappyMail, CLI surface, MFA/Passkeys foundations.
- Dependency and CI hardening through the alpha.18 cut.

For per-tag PR lists, see the corresponding [GitHub Releases](https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases) notes.

[0.2.6-alpha.21]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases/tag/v0.2.6-alpha.21
[0.2.6-alpha.20]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases/tag/v0.2.6-alpha.20
[0.2.6-alpha.19]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases/tag/v0.2.6-alpha.19
[0.2.5-alpha.19]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/compare/v0.2.4-alpha.19...v0.2.6-alpha.19
[0.2.4-alpha.19]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases/tag/v0.2.4-alpha.19
[0.2.3-alpha.19]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases/tag/v0.2.3-alpha.19
[0.2.2]: https://github.com/Control-Panel-Network/CPN-Control-Panel-Network/releases?q=0.2.2-alpha

