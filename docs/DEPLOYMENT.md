# Deployment

Operational guide for running RustMin in production. For the initial install, follow
[Installation](INSTALLATION.md) first; this document covers topology, the reverse proxy, updates,
troubleshooting, and rollback.

## Topology

```
Internet ──► HTTPS reverse proxy (Nginx / Caddy / Cloudflare Tunnel)
                    │  panel.example.com
                    ▼
        RustMin on 127.0.0.1:8444  (loopback only — never exposed directly)
                    │
                    └─► sudo helpers ──► OS services & configs

        Webmin :8443 (optional, untouched) ── legacy domains only, via Virtualmin CLI
        PostgreSQL ── panel metadata/sessions/cache/queues
```

- The panel binds **loopback only** (`SERVER_HOST=127.0.0.1`, `SERVER_PORT=8444` by default).
- TLS is terminated by your reverse proxy (or a tunnel). Do not open the panel port to the internet.
- Webmin/Virtualmin, if present, keeps its own port and is only consulted for legacy domains (see
  [Legacy Virtualmin coexistence](LEGACY-VIRTUALMIN.md)).

## Reverse proxy

### Nginx (reference setup)

```nginx
server {
    listen 443 ssl;
    server_name panel.example.com;

    ssl_certificate     /etc/ssl/panel.example.com/fullchain.pem;
    ssl_certificate_key /etc/ssl/panel.example.com/privkey.pem;

    # File uploads through the panel (max upload size is enforced by the app too)
    client_max_body_size 100m;

    location / {
        proxy_pass http://127.0.0.1:8444;
        proxy_http_version 1.1;
        proxy_set_header Host              $host;
        proxy_set_header X-Real-IP         $remote_addr;
        proxy_set_header X-Forwarded-For   $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;

        # Live-progress endpoints are Server-Sent Events: never buffer them.
        proxy_buffering off;
        proxy_cache off;
        proxy_read_timeout 3600s;
    }
}
```

Notes:

- The panel's own **panel port** and **max upload size** settings (Settings page) rewrite the local vhost
  this example mirrors — helpers derive the vhost filename from `APP_URL` in the env file, so keep the
  vhost's `server_name` in sync with `APP_URL`.
- `proxy_buffering off` is required for the SSE live logs (package upgrades, virtual-server
  create/delete/migrate) to stream instead of arriving in one late flush.

### Caddy

```caddy
panel.example.com {
    reverse_proxy 127.0.0.1:8444
    request_body {
        max_size 100MB
    }
}
```

Caddy streams SSE by default. If Caddy is also your managed web server for hosted sites, remember only one
of Nginx/Caddy/Apache can own ports 80/443 at a time — the panel's Services page refuses to start a second
one while another is active.

### Cloudflare Tunnel (optional)

If you prefer no open HTTPS port, run `cloudflared` with an ingress rule forwarding
`panel.example.com` → `http://127.0.0.1:8444` (a template lives in `deploy/cloudflared/config.yml`).
SSE streaming works through tunnels; keep Cloudflare Access in front of the hostname as an extra gate.

## systemd sandbox

Both units (`deploy/systemd/rustmin.service`, `rustmin-queue.service`) run hardened:

- `ProtectSystem=strict`, `PrivateTmp`, unprivileged user `rustmin`, and an explicit `ReadWritePaths` list.
- The list deliberately includes **`/usr` and `/var/cache`** (plus `/etc`, `/var/lib/{dpkg,apt,bind,awstats,…}`,
  `/var/log`, `/home`, `/run`): package upgrades started by the panel run their dpkg hooks (etckeeper,
  debconf) and unpack into `/usr` from inside this sandbox. Narrowing these paths back breaks
  `apt` upgrades with `Read-only file system` errors — see Troubleshooting.

## Updating

```sh
cd /path/to/checkout
git pull
npm ci && npm run build
./deploy/build-release.sh   # release build: deletes incremental dirs before/after, CARGO_INCREMENTAL=0, --locked, mold if installed; deps stay cached (do not cargo clean)

ts=$(date +%Y%m%d%H%M%S)
cp /opt/rustmin/rustmin /opt/rustmin/rustmin.bak.$ts     # keep a rollback binary
sudo install -m 0755 target/release/rustmin /opt/rustmin/rustmin.new
sudo mv /opt/rustmin/rustmin.new /opt/rustmin/rustmin
sudo cp -r public/build/. /opt/rustmin/public/build/
sudo chown -R rustmin:rustmin /opt/rustmin/public/build

# If helpers changed:
sudo cp deploy/helpers/rustmin-* /usr/local/sbin/
sudo chmod 0755 /usr/local/sbin/rustmin-*

# Migrations (when the release ships new ones), then restart:
systemd-run --wait --collect \
  -p User=rustmin -p Group=rustmin \
  -p EnvironmentFile=/etc/rustmin/rustmin.env \
  -p WorkingDirectory=/opt/rustmin \
  -- /opt/rustmin/rustmin migrate --force

sudo systemctl restart rustmin rustmin-queue
curl http://127.0.0.1:8444/up
```

## Logs and state to know

| What | Where |
|---|---|
| Panel service log | `journalctl -u rustmin rustmin-queue` |
| Live operation logs (create/clone/delete/migrate/script/letsencrypt/disk) | `/opt/rustmin/vservers/<op>.log` |
| Package upgrade log | `/opt/rustmin/apt/upgrade.log` |
| AWStats reports + generation logs | `/opt/rustmin/awstats/` |
| Config-edit backups | `/opt/rustmin/backups/` (`config-<ts>-…`, `*.bak.panel-<ts>`, env/vhost backups from Settings) |
| Per-domain logs (legacy convention, kept by native templates) | `/var/log/virtualmin/<domain>_access_log` / `_error_log` |

## Troubleshooting

| Symptom | Likely cause & fix |
|---|---|
| Package upgrade fails with `…Read-only file system` (etckeeper/debconf hooks, or dpkg cannot create `*.dpkg-new` under `/usr`) | The service sandbox is missing writable paths. Ensure `ReadWritePaths` includes `/usr` and `/var/cache`, then `systemctl daemon-reload && systemctl restart rustmin`. Verify inside the service namespace: `nsenter -t $(systemctl show -p MainPID --value rustmin) -m touch /usr/lib/cgi-bin/.wtest` should succeed as root. |
| Package upgrade stalls on a conffile prompt (`Y/I/N/O/D/Z`) and then fails with EOF | The apt helper already passes `--force-confold` (keep local version). If you customized the helper locally, re-apply that flag. |
| `dpkg --audit` shows a half-configured package after a failed run | Retry the upgrade from Packages; dpkg will unpack/configure over the partial state. For a manual repair: `dpkg --force-confold --configure <package>`. |
| A second web server refuses to start (“still running and using port 80/443”) | By design: only one of Nginx/Apache/Caddy may own 80/443. Stop the active one first (Services page), then start the other. |
| AWStats report generation fails immediately | The helper needs `/usr/lib/cgi-bin/awstats.pl` (Debian layout) and fills empty `SiteDomain` values itself via a temporary config. Check the live log in the AWStats page modal for the exact AWStats error. |
| Live progress modal shows old lines only / stream hangs | The operation log file was created by a root-run tool (e.g. a manual test) and could not be truncated by the panel user. `chown rustmin:rustmin /opt/rustmin/vservers/<op>.log` — the panel also recovers automatically by unlinking and recreating the file. |
| Panel returns 400 on direct loopback requests | The panel expects proxy headers (`Host` matching `APP_URL`, `X-Forwarded-Proto`). Always go through your reverse proxy; for loopback health checks use `curl http://127.0.0.1:8444/up`. |
| Virtual Servers page is slow right after a restart | Cold caches: the domain list (~1.4 s CLI call) and per-domain details are cached for 300 s and warmed in the background after first load. Subsequent opens are cache hits; switching domains only pays for that domain's info on first visit. |

## Rollback

1. Stop the panel: `systemctl disable --now rustmin rustmin-queue`.
2. Restore the previous binary: `install -m 0755 rustmin.bak.<ts> /opt/rustmin/rustmin` (and previous
   `public/build` assets if the release changed them), then start the services again.
3. Database migrations are forward-only; if a release's migration is incompatible with the old binary,
   restore the database from your backup taken before updating. Always back up PostgreSQL before upgrades.
4. Webmin/Virtualmin (if present) is never modified by a RustMin update and remains available throughout.
