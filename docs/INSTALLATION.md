# Installation

This guide installs RustMin from source on a fresh Linux server (Ubuntu 22.04+ is the tested target).
For day-2 operations (reverse proxy, updates, troubleshooting) see [Deployment](DEPLOYMENT.md).

## Prerequisites

| Component | Version / notes |
|---|---|
| Rust | 1.99+ (edition 2024; `cargo build --release`) |
| Node.js | `^22.18 \|\| ^24.11 \|\| >=26` (frontend build only) |
| PostgreSQL | 16 or 17 (panel database: users, sessions, cache, queues, native virtual-server metadata) |
| systemd | Service supervision and sandboxing |
| sudo | Narrowly-scoped root helpers (see step 3) |
| Webmin/Virtualmin | **Optional.** Only needed if you keep legacy domains there; RustMin itself is independent |

## 1. Build

```sh
git clone https://github.com/rymesaint/rustmin.git
cd rustmin

npm ci
npm run build          # production frontend assets into public/build/

cargo build --release  # binary at target/release/rustmin
```

## 2. System user and directories

```sh
sudo useradd --system --home /opt/rustmin --shell /usr/sbin/nologin rustmin
sudo mkdir -p /opt/rustmin /etc/rustmin
sudo chown -R rustmin:rustmin /opt/rustmin

# Binary + runtime assets
sudo install -m 0755 target/release/rustmin /opt/rustmin/rustmin
sudo cp -r public resources storage /opt/rustmin/
sudo chown -R rustmin:rustmin /opt/rustmin
```

Runtime state lives under `/opt/rustmin/{storage,backups,apt,awstats,vservers,…}`; keep it owned by the
`rustmin` user.

## 3. Root helpers and sudoers

Privileged operations run through small helper scripts installed to `/usr/local/sbin/rustmin-*`
(all shipped in [`deploy/helpers/`](../deploy/helpers/)):

```sh
sudo cp deploy/helpers/rustmin-* /usr/local/sbin/
sudo chmod 0755 /usr/local/sbin/rustmin-*
sudo bash -n /usr/local/sbin/rustmin-*   # syntax-check everything
```

Grant the panel user passwordless execution **per helper** (never `NOPASSWD: ALL`), plus the specific
`systemctl` verbs for the service units RustMin manages. A minimal `/etc/sudoers.d/rustmin` looks like:

```
rustmin ALL=(root) NOPASSWD: /usr/local/sbin/rustmin-config-read, /usr/local/sbin/rustmin-config-write, \
    /usr/local/sbin/rustmin-accounts, /usr/local/sbin/rustmin-vs, /usr/local/sbin/rustmin-vsfiles, \
    /usr/local/sbin/rustmin-vs-terminal, \
    /usr/local/sbin/rustmin-vservers, /usr/local/sbin/rustmin-awstats, \
    /usr/local/sbin/rustmin-apt-install, /usr/local/sbin/rustmin-apt-upgrade, …
rustmin ALL=(root) NOPASSWD: /bin/systemctl start nginx, /bin/systemctl stop nginx, \
    /bin/systemctl restart nginx, /bin/systemctl reload nginx, /bin/systemctl is-active nginx, …
```

Generate one entry per helper you actually install, and one `systemctl` line per managed unit
(`start/stop/restart/reload/is-active`). Validate with `sudo -l -U rustmin` afterwards. If you also keep
Virtualmin for legacy domains, allow the read-only domain-list call:

```
rustmin ALL=(root) NOPASSWD: /usr/sbin/virtualmin list-domains --name-only
```

> The panel service itself runs unprivileged (user `rustmin`, systemd sandbox — see
> [Deployment](DEPLOYMENT.md#systemd-sandbox)); the helpers are the only path to root.

## 4. Database

Create the panel database and role (use your own password):

```sh
sudo -u postgres psql -c "CREATE ROLE rustmin LOGIN PASSWORD '…';"
sudo -u postgres createdb -O rustmin rustmin
```

## 5. Environment

```sh
sudo cp deploy/env/rustmin.env.example /etc/rustmin/rustmin.env
sudo chmod 0600 /etc/rustmin/rustmin.env
```

Fill in at least:

| Variable | Purpose |
|---|---|
| `APP_KEY` | `base64:…` from `./rustmin key:generate --show` (run the built binary once from `/opt/rustmin`) |
| `APP_URL` | Public panel URL, e.g. `https://panel.example.com` |
| `DATABASE_URL` | `postgres://rustmin:<password>@127.0.0.1:5432/rustmin` |
| `SERVER_HOST` / `SERVER_PORT` | Bind address — keep `127.0.0.1:8444`; TLS is terminated by your reverse proxy |

Sessions, cache, and queues default to the PostgreSQL database (`SESSION_DRIVER=database`,
`CACHE_STORE=database`, `QUEUE_CONNECTION=database`); no Redis is required.

## 6. Migrations

Run pending migrations as the panel user with the production environment loaded:

```sh
systemd-run --wait --collect \
  -p User=rustmin -p Group=rustmin \
  -p EnvironmentFile=/etc/rustmin/rustmin.env \
  -p WorkingDirectory=/opt/rustmin \
  -- /opt/rustmin/rustmin migrate --force
```

## 7. systemd services

```sh
sudo cp deploy/systemd/rustmin.service deploy/systemd/rustmin-queue.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now rustmin rustmin-queue
```

Health check (bypasses the proxy by design — the panel only listens on loopback):

```sh
curl http://127.0.0.1:8444/up
```

## 8. Reverse proxy

RustMin serves plain HTTP on `127.0.0.1:8444` and expects TLS termination in front of it. Ready-to-use
Nginx and Caddy examples are in [Deployment](DEPLOYMENT.md#reverse-proxy). Do not expose port 8444 directly
to the internet.

## 9. First-run setup

Open the panel URL and complete the wizard at `/setup`:

- On a fresh install it offers creating the first local admin account.
- If a previous installation is detected it offers **use existing installation** or **reset** paths instead of
  blindly creating a new admin.
- After creating the admin, run the built-in **hardening checklist** (NTP, Fail2Ban, firewall, unattended
  security updates, swap, optional disabling SSH password authentication) and enroll TOTP under
  Settings → two-factor.

Panel accounts are local to RustMin (bcrypt + independent TOTP). They are intentionally **separate** from
Linux system passwords: changing your panel password never changes your SSH password, and vice versa
(system passwords are managed under Users & Groups). See
[Architecture](ARCHITECTURE.md#authentication-model) for details.

## Updating

See [Deployment — Updating](DEPLOYMENT.md#updating) for the rebuild/migrate/restart procedure and rollback.
