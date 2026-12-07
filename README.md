# RustMin

**RustMin — Modern, lightweight Linux & Webmin/Virtualmin server control panel built with Laravel, Rust, and Vue.**

[![CI](https://github.com/rymesaint/rustmin/actions/workflows/ci.yml/badge.svg)](https://github.com/rymesaint/rustmin/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/github/license/rymesaint/rustmin)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-1.99%2B-orange)
![Vue](https://img.shields.io/badge/Vue-3-42d392)

RustMin is a single-binary server administration panel with a glassmorphism web UI. It layers a fast, modern
frontend (Laravel for Rust + Inertia + Vue 3 + TypeScript + Tailwind CSS) on top of the tools already running your
server — Webmin/Virtualmin stays the source of truth for hosted websites, while RustMin gives you one comfortable
place to manage the system: virtual servers, DNS, certificates, databases, firewalls, storage, software, logs, and
day-to-day administration.

> RustMin is an independent open-source project and is not affiliated with Webmin or Virtualmin.

## Highlights

- **Virtual Servers** — create top-level servers, sub-servers, subdomains, and aliases through a guided wizard;
  change domain name or IP, clone servers, install SSL certificates (paste, upload, server file, CSR-matching key),
  Let's Encrypt and self-signed certificates, enable/disable/delete — all through the Virtualmin CLI.
- **Websites & web apps** — Nginx/Apache/BIND/Dovecot/Postfix/SSH configuration editing with validation and
  rollback, per-site PHP versions and FPM modes, PHP options, redirects, proxies, and one-click web app installs
  (WordPress, phpMyAdmin, …) via Virtualmin script installers.
- **Databases** — full MariaDB/MySQL and multi-cluster PostgreSQL administration: databases, tables, data editing,
  users and grants down to column level, binary/WAL logging, SSL status, connection info, and live backups.
- **System** — live dashboard (CPU/memory/swap/disk graphs, processes, disks, network, services), services control,
  running processes, system log with live streaming, logrotate, cron, disk quotas, filesystems, hardware
  information, system time, GRUB2 boot loader, and a built-in root terminal.
- **Network & security** — network interfaces, routes and gateways, hostname/DNS client, `/etc/hosts`, bandwidth
  monitoring, Firewalld and Linux Firewall (iptables **and** ip6tables), Fail2Ban intrusion detection, and TCP
  wrappers.
- **Storage** — Linux RAID (mdadm), Logical Volume Management, and local-disk partitioning, plus file
  administration with a file manager and upload/download (browser upload, download-from-web, download-from-server).
- **Server extras** — SSH server management, PHP configuration for every installed version/SAPI, Perl modules
  (CPAN), Ruby gems, printer administration (CUPS), NIS client/server, and AWStats reporting.
- **Packages & backup** — package updates with live progress, repository management, and filesystem backups with a
  directory browser and live creation logs.

## Architecture

```
Browser ──► HTTPS (nginx / Cloudflare Tunnel) ──► RustMin :8444 ──► narrow sudo helpers ──► system & Virtualmin CLI
                                                      │
Webmin/Virtualmin :8443 (unchanged) ◄── login/TOTP ────┘   (authentication source of truth)
PostgreSQL (panel metadata) · Redis (cache/queue)
```

- **Authentication is delegated.** Sign-in (password + TOTP) is verified by Webmin; RustMin never stores panel
  passwords. Only account metadata is kept in the panel database.
- **Writes go through narrow root helpers** (`/usr/local/sbin/rustmin-*`) with per-command sudoers allowlists —
  never `NOPASSWD: ALL`. Every destructive UI action asks for confirmation and writes an audit log entry.
- **The panel service is sandboxed** (systemd hardening: `ProtectSystem=strict`, private tmp, read-only FS outside
  an explicit writable list). Config edits are validated (e.g. `nginx -t`, `sshd -t`, `php -c`,
  `fail2ban-client -t`) with automatic rollback on failure; long operations stream progress over SSE.
- Webmin/Virtualmin keeps running untouched on port 8443; long-running jobs use Server-Sent Events instead of a
  websocket server.

## Requirements

- Linux server (developed and tested on Ubuntu; Webmin/Virtualmin installed for full functionality)
- Rust 1.99+ (edition 2024) and Node.js 22+
- PostgreSQL 16 or 17 (panel metadata database)
- Redis (cache/queue/session support, see `.env.example`)

## Quick start

```sh
git clone https://github.com/rymesaint/rustmin.git
cd rustmin

# Configure the panel
cp .env.example .env
# Edit .env: set APP_KEY, APP_BASE_PATH, and DATABASE_URL
#   e.g. DATABASE_URL=postgres://rustmin:secret@127.0.0.1:5432/rustmin

# Frontend
npm install
npm run build        # production assets (or `npm run dev` while developing)

# Run (serves the panel on 127.0.0.1:8444 by default)
cargo run
```

Useful checks:

```sh
cargo test                 # feature + unit tests (needs a reachable test database)
cargo clippy --all-targets # lint
npm run types:check        # Vue/TypeScript typecheck
npm run build              # production frontend build
```

### Production deployment

Production deployment (systemd units, environment file, reverse proxy, sandbox paths) is documented in
[`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md), with the environment template at
[`deploy/env/rustmin.env.example`](deploy/env/rustmin.env.example) and service units in
[`deploy/systemd/`](deploy/systemd/). Integration notes for living alongside Webmin/Virtualmin are in
[`docs/WEBMIN-INTEGRATION.md`](docs/WEBMIN-INTEGRATION.md).

## Project structure

```
src/
  http/handlers/   Route handlers, organized by resource (virtual servers, databases, firewall, …)
  services/        Host integrations (Virtualmin CLI, system metrics, sudo helpers)
  routes/          Web/API route registration
  config/          Application configuration
resources/js/
  pages/           Inertia Vue 3 pages (one per panel module)
  components/      AppLayout (sidebar/breadcrumbs/toasts), GlassCard, SearchableSelect, MetricGraph
deploy/            systemd units + environment examples
docs/              Deployment & Webmin/Virtualmin integration notes
tests/             HTTP feature tests
```

## Security model

RustMin can administer a production server, so it is built defensively:

- **No stored passwords.** Authentication is proxied to Webmin's session login (including TOTP); the panel keeps
  only account metadata.
- **Least-privilege helpers.** Every privileged operation runs through a small, single-purpose helper script in
  `/usr/local/sbin/rustmin-*` with a matching sudoers allowlist entry. Input is validated in Rust *and* again in
  the helper (domains, IPs/CIDRs, ports, directive values, paths…).
- **Guard rails.** Sensitive paths (`/etc/shadow`, `/proc`, `/sys`, `/dev`, `/run`) are rejected; dangerous
  operations (deleting a disk's partition table, formatting, stopping arrays) require explicit confirmation in the
  UI, and some require retyping the resource name.
- **Validation with rollback.** Config writers back up first, validate (`nginx -t`, `sshd -t`, `php -c`, …), and
  restore automatically on failure.
- **Audit logging.** Write/delete actions are logged with the acting user.

If you run RustMin, keep it behind HTTPS and restrict access (the panel ships IP allowlisting in Settings) —
it is an administrator tool, equivalent in power to a root shell through the browser.

## Documentation

- [Deployment guide](docs/DEPLOYMENT.md) — installing RustMin as a production service
- [Webmin/Virtualmin integration](docs/WEBMIN-INTEGRATION.md) — how RustMin cooperates with the existing stack

## Contributing

Contributions are welcome! Please open an issue or pull request. Before submitting, run the checks above
(`cargo test`, `npm run types:check`, `npm run build`) and match the surrounding code style — handlers stay lean
and resource-oriented, services own the host integrations, and UI write actions always include confirmation and
audit logging.

## License

RustMin is released under the [MIT License](LICENSE).

Built with Laravel for Rust (`laravel-rust` crate), Vue 3, and Inertia.js.
