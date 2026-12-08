# Architecture

## Overview

```
Browser ──► HTTPS reverse proxy (Nginx / Caddy / Cloudflare Tunnel)
                    │
                    ▼
        RustMin 127.0.0.1:8444 (unprivileged user `rustmin`, systemd-sandboxed)
                    │  sudo -n, per-helper allowlist only
                    ▼
        /usr/local/sbin/rustmin-* helpers ──► OS services, /etc configs, databases

        PostgreSQL ── panel users, sessions, cache, queued jobs, native VS metadata
        Redis ─────── optional (defaults use the database driver)

        Virtualmin CLI ── optional, legacy domains only (see LEGACY-VIRTUALMIN.md)
```

RustMin is a Laravel for Rust application rendered with Inertia + Vue 3. The single binary serves the panel
HTTP API/UI; the queue worker (`-- queue:work`) runs background jobs. There is no separate API server.

## Repository layout

| Path | Contents |
|---|---|
| `src/http/handlers/` | Resource-oriented request handlers (`index/show/create/store/edit/update/destroy` plus focused sub-resources) |
| `src/http/middleware/` | Panel-session guard, Inertia shared props |
| `src/routes/` | Web route registration (`web.rs`) |
| `src/services/` | Host integrations: system metrics, service control, databases, firewall, native virtual-server provisioning, the webserver config converter, Virtualmin CLI wrappers |
| `src/models/` | Panel database models (PanelUser, PanelSetting, native VirtualServer) |
| `src/config/` | Application configuration structs |
| `src/console/` | Console commands (e.g. setting the local panel password) |
| `resources/js/pages/` | Inertia Vue pages, one per panel module |
| `resources/js/components/` | AppLayout (sidebar/breadcrumbs/toasts), GlassCard, SearchableSelect, MetricGraph |
| `database/migrations/` | Forward-only SQL migrations |
| `deploy/` | systemd units, environment template, and the `/usr/local/sbin/rustmin-*` helper scripts |
| `tests/` | HTTP feature tests (`#[laravel::test]`) |

Long-running operations (package upgrades, virtual-server create/delete/migrate, script installs, Let's Encrypt)
run in the background and stream detailed progress to the browser over Server-Sent Events (SSE): the operation
writes lines to `/opt/rustmin/vservers/<op>.log` while a sentinel PID file marks it alive, and the UI tails that
file via `/virtualservers/op-log` (and equivalents). A final `BERHASIL` / `[GAGAL]` line makes the outcome
machine- and human-readable.

## Authentication model

RustMin has **its own local accounts**; Webmin logins are never consulted.

- Panel users live in PostgreSQL (`panel_users`) with bcrypt password hashes (`BCRYPT_ROUNDS=12` by default).
- Optional independent **TOTP** (RFC 6238) with encrypted secrets, QR enrollment, and hashed recovery codes;
  login steps up to the second factor when enabled.
- Sessions are stored in PostgreSQL (`SESSION_DRIVER=database` by default; see Settings → "Sesi Login" to list
  and terminate your own sessions).
- **Panel passwords and system passwords are separate credentials.**
  - *Ganti Password* (own account) changes only the panel password.
  - *Users & Groups → Password* changes a Linux system password (SSH/FTP/sudo) via `chpasswd`.
  - For root or your own account, the system-password form additionally requires re-entering your current
    **panel** password (step-up), and non-root system accounts cannot be changed from the panel at all.
- First-run setup (`/setup`) detects an existing installation (panel users / native virtual servers present)
  and offers adopt/reset paths before creating a new admin, followed by an optional VPS hardening checklist.

## Virtual servers: native and legacy

The Virtual Servers page has dedicated tabs: Buat Baru (create), Kelola (manage), **Migrasi** (migrate),
Web Apps, DNS Settings, Web Configuration, **SSL**, **Hapus VS** (delete), and Logs & Reports.

- **Native provisioning** (default for new servers and for migrated domains) stores metadata in the
  `virtual_servers` table — including the per-server `webserver` (Apache/Nginx/Caddy) — and renders its config
  through `/usr/local/sbin/rustmin-vs`. Creation detects which web servers are installed/active and defaults to
  the active one; you may pick any installed server. Configs are *written* for the chosen server but a service
  is only reloaded when it is already active (never started implicitly — see the 80/443 conflict guard on the
  Services page).
- **Canonical-template rendering.** Native operations manipulate one canonical Nginx-shaped vhost internally,
  then render it to the row's web server format at write time using the converter. That keeps rename, IP change,
  SSL install, PHP version/mode, redirects, and proxies working identically no matter which server fronts the
  site. Manual edits made directly inside a Caddy/Apache file can therefore be overwritten by the next
  panel-driven write; use the Server Modules editors for format-native edits.
- **Legacy Virtualmin domains** keep working through the Virtualmin CLI (`rustmin-vservers` helper) until they
  are migrated. Every virtual-server operation dispatches native-first (by DB row), then legacy — see
  [Legacy Virtualmin coexistence](LEGACY-VIRTUALMIN.md).
- **Migration** (Migrasi tab) adopts a legacy domain in place: existing system user, home, website content,
  databases, mailbox data, and BIND zone file are preserved; the web config is converted to the target server
  (old file backed up by the writer), the certificate is copied to `/etc/ssl/rustmin/<domain>/`, and a native
  PHP-FPM pool is created when the domain had PHP. Dry-run shows the full plan and writes nothing. See
  [Migration from Virtualmin](MIGRATION.md).

## Webserver configuration converter

`src/services/webserver_convert.rs` converts site configuration between Apache, Nginx, and Caddy in both
directions through a shared intermediate model. When the installed Caddy binary provides the `caddyfile`
adapter, output is normalized with `caddy fmt`.

Carried across formats: server names/aliases, listen ports and IPs, document roots, index files, whole-site and
per-path reverse proxies, PHP-FPM sockets (emitted in each format's native form — `fastcgi_pass unix:…`,
`php_fastcgi unix//…`, `SetHandler proxy:unix:…|fcgi://localhost`), simple redirects, `try_files`, access logs,
response headers (`add_header` ⇄ `header` ⇄ `Header set`, including the `always` flag), CORS `OPTIONS`
preflight blocks (Nginx `if` ⇄ Caddy `@options`/`handle` + `respond "" 204` ⇄ Apache `<If>` + rewrite),
and SSL certificate/key paths (`ssl_certificate(_key)` ⇄ `tls <cert> <key>` ⇄
`SSLCertificateFile/KeyFile` + `SSLEngine on`).

Deliberately **not** invented: complex `RewriteRule`s, regex locations, `RedirectMatch`, static `respond`
bodies, `Options`/`<Directory>` blocks, error-log directives, and detailed TLS settings are dropped with an
explicit `# NOTE(RustMin): …` comment (also surfaced as parser notes in the UI) rather than being silently
approximated. Automatic-HTTPS certificates (e.g. Caddy's built-in provisioning) have no paths to convert —
outputs for Nginx/Apache then carry a note that certificate lines must be added manually.

## Privilege and sandbox model

- The panel process runs unprivileged as user `rustmin`. All root operations go through small shell helpers in
  `/usr/local/sbin/rustmin-*`, each allowing exactly one operation shape, with a matching per-helper sudoers
  entry (`NOPASSWD` for that exact path only — never `ALL`).
- Input is validated twice: in Rust (domains, IPs/CIDRs, ports, directive values, allowlisted config paths)
  and again inside each helper before touching the system.
- Config writers back up the previous file, install the new one, validate with the real binary
  (`nginx -t`, `caddy validate`, `apachectl configtest`, `sshd -t`, `php-fpm -t`, `named-checkconf`, …),
  reload the service only if it is active, and restore the backup on any failure.
- Destructive UI actions require explicit confirmation (domain deletion requires retyping the domain name) and
  every write/delete is audit-logged with the acting panel user.
- The systemd units run with `ProtectSystem=strict` and an explicit `ReadWritePaths` list. It deliberately
  includes `/usr` and `/var/cache` (on top of `/etc`, `/var/lib/{dpkg,apt,bind,awstats,…}`, `/var/log`, `/home`):
  without them, dpkg cannot unpack packages into `/usr` and apt hooks (etckeeper, debconf) fail with EROFS when
  upgrades are started from the panel. See [Deployment — Troubleshooting](DEPLOYMENT.md#troubleshooting).

## Performance notes

The expensive operations on a Virtualmin-backed server are Virtualmin CLI invocations (~1–3.5 s each), so the
panel caches aggressively and loads lazily. Measured before/after numbers are tabulated in
[Benchmarks](BENCHMARK.md):

- Domain list: 300 s. Domain info: 300 s. Per-domain details typically needed only on their own tab
  (SSL, DNS, redirects/proxies, installed scripts, PHP ini): **lazy-loaded** via JSON endpoints
  (`/virtualservers/{ssl,dns,apps,web}-data`) when the tab is first opened, backed by a 300 s service cache.
  Switching domains therefore only pays for the (cached) domain list + info on a warm system.
- A one-time background warmup right after the first page load fills the info cache for all legacy domains.
- Feature/scripts/PHP-version lists: 300 s. Package versions: 3600 s. Upgradable packages: 1800 s
  (invalidated when an upgrade starts).
- The dashboard reads service states with a single multi-unit `systemctl is-active` call, fetches the
  upgradable-package list once, samples CPU usage from the delta between polls (no artificial sleep), and
  polls `/metrics` every 3 seconds.
- Every cache above is invalidated by the corresponding in-panel mutation, so staleness only ever comes from
  changes made outside the panel, bounded by the TTL.
