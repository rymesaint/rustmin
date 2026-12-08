# RustMin

**RustMin — Modern, lightweight Linux & Webmin/Virtualmin server control panel built with Laravel, Rust, and Vue.**

[![CI](https://github.com/rymesaint/rustmin/actions/workflows/ci.yml/badge.svg)](https://github.com/rymesaint/rustmin/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/rymesaint/rustmin)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-1.99%2B-orange)
![Vue](https://img.shields.io/badge/Vue-3-42d392)

RustMin is a single-binary server administration panel with a glassmorphism web UI. It is built with Laravel for
Rust + Inertia + Vue 3 + TypeScript + Tailwind CSS, stores its own metadata in PostgreSQL, and administers the host
through narrow, single-purpose sudo helpers — so it can run a modern Linux server with or without Webmin/Virtualmin
installed.

> RustMin is an independent open-source project and is not affiliated with Webmin or Virtualmin.

## Highlights

- **Virtual Servers** — guided creation wizard (top-level, sub-server, subdomain, alias) with **native RustMin
  provisioning** on the detected active web server (Apache, Nginx, or Caddy — your choice, defaulting to whichever
  is active), plus dedicated **SSL** and **Delete** tabs, cloning, renaming, IP changes, DNS management, redirects,
  proxies, PHP-FPM versions/modes, and detailed live progress logs for every background operation.
- **Migration from Virtualmin** — a dedicated **Migrasi** tab adopts existing Virtualmin domains in place
  (user, home, content, databases, DNS zone, and mailbox data are preserved), with a read-only dry-run preview,
  config conversion with backup/rollback, and certificate copying. See
  [`docs/MIGRATION.md`](docs/MIGRATION.md).
- **Webserver configuration converter** — converts site config between **Apache, Nginx, and Caddy** in both
  directions, including server names, listen ports/IPs, document roots, index files, reverse proxies, PHP-FPM
  sockets, redirects, response headers and CORS preflight blocks, access logs, and SSL certificate paths.
  Unsupported constructs are reported as parser notes instead of being silently dropped.
- **Independent authentication** — panel accounts are local (bcrypt hashes in PostgreSQL) with independent TOTP
  enrollment and recovery codes. Panel passwords are deliberately separate from Linux system/SSH passwords.
  A first-run setup wizard detects existing installations, can adopt/reset, and includes a VPS hardening checklist
  (NTP, Fail2Ban, firewall, unattended security updates, swap, SSH password policy).
- **Websites & server modules** — configuration editing for Apache, Nginx, Caddy, BIND, Dovecot, Postfix,
  ProFTPD, SpamAssassin, Procmail, MariaDB, PostgreSQL, and SSH, always validated before saving with automatic
  rollback; plus a dedicated tabbed SSH Server page.
- **Databases** — full MariaDB/MySQL and multi-cluster PostgreSQL administration: databases, tables, data editing,
  users and grants, logs/connections/SSL, admin passwords, backups, and `pg_hba.conf` host rules.
- **System** — live dashboard (CPU/memory/swap/disk, processes, network, disks, services), services control with
  web-server port-conflict protection, running processes, system log streaming, logrotate, cron, disk quotas,
  filesystems, hardware information, system time, GRUB2, and a built-in terminal.
- **Network & security** — network interfaces/routes/DNS client, bandwidth monitoring, Firewalld, Linux Firewall
  (iptables **and** ip6tables), tabbed Fail2Ban management, and TCP wrappers.
- **Storage & files** — Linux RAID (mdadm), LVM, local-disk partitioning, a full file manager (hidden-file toggle,
  editor, upload/download from browser, web, and server), AWStats reporting, and filesystem backups.
- **Packages** — update checking/installation with live progress logs, repository management, and update scheduling
  (conffile prompts are handled safely so background upgrades never stall).

## Screenshots

| Login | Dashboard |
|---|---|
| ![RustMin login page](docs/screenshots/login.png) | ![RustMin dashboard](docs/screenshots/dashboard.png) |

| Virtual Servers |
|---|
| ![RustMin virtual servers](docs/screenshots/virtualservers.png) |

## Architecture

```
Browser ──► HTTPS reverse proxy (Nginx / Caddy / Cloudflare Tunnel)
                    │
                    ▼
        RustMin on 127.0.0.1:8444 ──► narrow sudo helpers (/usr/local/sbin/rustmin-*) ──► OS services & configs
                    │
        PostgreSQL (panel users, sessions, cache, jobs, native virtual-server metadata)

        Webmin/Virtualmin (optional, untouched) ──► Virtualmin CLI, only for legacy domains
```

- **Authentication is local and independent.** Panel sign-in (password + optional TOTP) is verified against
  RustMin's own accounts; Webmin credentials are never consulted. Changing your panel password does **not** change
  your Linux/SSH password — system passwords are managed per-user under Users & Groups.
- **Native-first virtual servers.** New virtual servers are provisioned natively (DB row + rendered web-server
  config + PHP-FPM pool + BIND zone). Domains that still live in Virtualmin keep working through the Virtualmin CLI
  until you migrate them (see [`docs/MIGRATION.md`](docs/MIGRATION.md)).
- **Writes go through narrow root helpers** (`/usr/local/sbin/rustmin-*`, shipped in
  [`deploy/helpers/`](deploy/helpers/)) with per-command sudoers allowlists — never `NOPASSWD: ALL`. Every config
  write is backed up, validated (`nginx -t`, `caddy validate`, `apachectl configtest`, `sshd -t`, …), and rolled
  back automatically on failure. Destructive UI actions ask for confirmation (some require retyping the resource
  name) and are audit-logged.
- **The panel service is sandboxed** (systemd `ProtectSystem=strict` with an explicit writable-paths list that
  includes `/usr` and `/var/cache` so package upgrades and their dpkg hooks can work). Long operations stream
  detailed progress over SSE instead of a websocket server.

## Requirements

- Linux server (developed and tested on Ubuntu 22.04+; Webmin/Virtualmin optional — only needed if you keep legacy
  domains there)
- Rust 1.99+ (edition 2024) and Node.js `^22.18 || ^24.11 || >=26` for building the frontend
- PostgreSQL 16 or 17 (panel metadata, sessions, cache, and job queues)
- systemd (service units are provided in [`deploy/systemd/`](deploy/systemd/))

## Quick start

```sh
git clone https://github.com/rymesaint/rustmin.git
cd rustmin

# Frontend assets
npm ci
npm run build

# Backend binary
cargo build --release

# Configure (see docs/INSTALLATION.md for the full production walkthrough)
cp deploy/env/rustmin.env.example .env
# Edit .env: set APP_KEY (`./rustmin key:generate --show` after building),
# APP_URL, and DATABASE_URL

cargo run   # serves the panel on 127.0.0.1:8444 by default
```

Then open the panel through your reverse proxy and complete the first-run setup wizard at `/setup`.

For production installation (system user, helpers, sudoers, systemd units, reverse proxy, first-run hardening),
see [`docs/INSTALLATION.md`](docs/INSTALLATION.md) and [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md).

## Documentation

- [Installation](docs/INSTALLATION.md) — building from source and installing on a fresh server
- [Deployment](docs/DEPLOYMENT.md) — reverse proxy setup, updates, operations, and troubleshooting
- [Architecture](docs/ARCHITECTURE.md) — how the panel fits together (auth model, native vs. legacy virtual
  servers, helper/sandbox security model, converter scope, caching)
- [Migration from Virtualmin](docs/MIGRATION.md) — adopting existing Virtualmin domains into RustMin, step by step
- [Legacy Virtualmin coexistence](docs/LEGACY-VIRTUALMIN.md) — what still goes through the Virtualmin CLI and why
- [Development](docs/DEVELOPMENT.md) — local setup, test/lint commands, and contribution conventions
- [Benchmarks](docs/BENCHMARK.md) — measured RustMin vs Webmin/Virtualmin numbers and component timings

## Project structure

```
src/
  http/handlers/   Route handlers, organized by resource (virtual servers, databases, firewall, …)
  http/middleware/ Session guard, Inertia shared props
  services/        Host integrations (system metrics, sudo helpers, Virtualmin CLI, native provisioning, converter)
  routes/          Web route registration
  models/          Panel database models (panel users, settings, native virtual servers)
  config/          Application configuration
resources/js/
  pages/           Inertia Vue 3 pages (one per panel module)
  components/      AppLayout (sidebar/breadcrumbs/toasts), GlassCard, SearchableSelect, MetricGraph
deploy/            systemd units, environment template, and the /usr/local/sbin helper scripts
docs/              Installation, deployment, architecture, migration, and development guides
tests/             HTTP feature tests
```

## Security model

RustMin can administer a production server, so it is built defensively:

- **Local accounts only.** Panel passwords are bcrypt-hashed in PostgreSQL; TOTP secrets are encrypted at rest.
  Panel passwords and Linux system passwords are separate credentials (changing one never changes the other).
- **Least-privilege helpers.** Every privileged operation runs through a small, single-purpose helper script in
  `/usr/local/sbin/rustmin-*` with a matching sudoers allowlist entry. Input is validated in Rust *and* again in
  the helper (domains, IPs/CIDRs, ports, directive values, paths…).
- **Guard rails.** Sensitive paths (`/etc/shadow`, `/proc`, `/sys`, `/dev`, `/run`) are rejected; dangerous
  operations (deleting a virtual server, formatting a partition, stopping an array) require explicit confirmation in
  the UI, and some require retyping the resource name. Sensitive system-password changes (root / own account)
  additionally require re-entering your panel password.
- **Validation with rollback.** Config writers back up first, validate (`nginx -t`, `caddy validate`,
  `sshd -t`, `php-fpm -t`, …), and restore automatically on failure.
- **Audit logging.** Write/delete actions are logged with the acting panel user.

If you run RustMin, keep it behind HTTPS and restrict access (the panel ships an IP allowlist in Settings) —
it is an administrator tool, equivalent in power to a root shell through the browser.

## Contributing

Contributions are welcome! Please open an issue or pull request. Before submitting, run the checks in
[`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) (`cargo test`, `cargo clippy --all-targets -- -D warnings`,
`cargo fmt --check`, `npm run types:check`, `npm run check`, `npm run build`) and match the surrounding code
style — handlers stay lean and resource-oriented, services own the host integrations, helper scripts ship in
`deploy/helpers/`, and UI write actions always include confirmation, live progress where applicable, and audit
logging.

## License

RustMin is released under the [MIT License](LICENSE).

Built with Laravel for Rust (`laravel-rust` crate), Vue 3, and Inertia.js.
