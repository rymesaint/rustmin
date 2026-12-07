# Deployment: server.rumahmode.co.id

Panel berjalan di `server.rumahmode.co.id`, **tanpa mengubah** Webmin/Virtualmin yang sudah ada di port 8443 lewat Cloudflare.

## Topologi

```
Cloudflare
 ├─ <hostname webmin> :8443 ──► Webmin/Virtualmin :8443   (tetap, jangan diubah)
 └─ server.rumahmode.co.id  ──► Cloudflare Tunnel
                                   └─► 127.0.0.1:8444  Panel (Laravel Rust)
                                           └─ Virtualmin CLI → 127.0.0.1:8443
```

- Panel **hanya listen di localhost:8444** (`SERVER_HOST`/`SERVER_PORT`).
- Cloudflare Tunnel menghubungkan `server.rumahmode.co.id` ke `http://127.0.0.1:8444`, jadi tidak ada port baru yang terbuka ke internet.
- Webmin/Virtualmin tetap di 8443 dengan hostname-nya sendiri. Jangan rebind, jangan matikan.

## 1. Build

Butuh Rust 1.99+ dan Node.js 22+.

```sh
cargo build --release
npm ci
npm run build
```

Hasil: `target/release/server-panel`, `public/build/`, dan `resources/views/`.

## 2. Siapkan user dan direktori

```sh
sudo useradd --system --home /opt/rustmin --shell /usr/sbin/nologin server-panel
sudo mkdir -p /opt/rustmin /etc/server-panel
sudo chown -R server-panel:server-panel /opt/rustmin

# Salin binary + aset
sudo install -m 755 target/release/server-panel /opt/rustmin/server-panel
sudo cp -r public resources storage /opt/rustmin/
sudo chown -R server-panel:server-panel /opt/rustmin
```

## 3. Database

Gunakan PostgreSQL yang sudah ada di server Virtualmin (jangan pasang instance baru):

```sh
sudo -u postgres createuser server_panel --pwprompt
sudo -u postgres createdb server_panel --owner server_panel
```

## 4. Environment

```sh
sudo cp deploy/env/server-panel.env.example /etc/rustmin/rustmin.env
sudo chmod 600 /etc/rustmin/rustmin.env
sudo -u server-panel /opt/rustmin/server-panel key:generate --show
# isi APP_KEY dan DATABASE_URL di /etc/rustmin/rustmin.env
```

## 5. Migrasi

```sh
cd /opt/rustmin
sudo -u server-panel env $(cat /etc/rustmin/rustmin.env | xargs) ./server-panel migrate --force
```

## 6. systemd

```sh
sudo cp deploy/systemd/server-panel.service deploy/systemd/server-panel-queue.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now server-panel server-panel-queue
```

Health check: `curl http://127.0.0.1:8444/up`.

## 7. Cloudflare Tunnel

```sh
cloudflared tunnel create rumah-mode-server
cloudflared tunnel route dns rumah-mode-server server.rumahmode.co.id
sudo mkdir -p /etc/cloudflared
sudo cp deploy/cloudflared/config.yml /etc/cloudflared/config.yml
# isi <TUNNEL-UUID>
sudo cloudflared service install
```

DNS `server.rumahmode.co.id` akan berupa CNAME ke `<TUNNEL-UUID>.cfargotunnel.com` (dibuat otomatis oleh perintah di atas).

## 8. Keamanan

- Pasang **Cloudflare Access** untuk `server.rumahmode.co.id` (dan untuk hostname Webmin), jangan hanya mengandalkan Cloudflare proxy.
- Aktifkan 2FA untuk akun panel.
- Jangan buka port 8444 ke internet.
- Webmin 8443 tetap di belakang Cloudflare seperti sekarang.

## Rollback

1. Matikan service panel: `sudo systemctl disable --now server-panel server-panel-queue`.
2. Hapus route DNS/tunnel untuk `server.rumahmode.co.id` jika perlu.
3. Webmin/Virtualmin tidak pernah disentuh, jadi selalu bisa dipakai sebagai jalan kembali.
