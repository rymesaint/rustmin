# RustMin

Panel server untuk `server.rumahmode.co.id`, dibangun dengan **Laravel Rust** (Axum/Tokio) dan **Vue 3 + Inertia**.

Panel ini adalah lapisan UI modern di atas Webmin/Virtualmin:

- Webmin/Virtualmin tetap berjalan di **port 8443** lewat Cloudflare dan tidak diubah.
- Panel berjalan di **127.0.0.1:8444** dan dipublikasikan lewat Cloudflare Tunnel.
- Virtualmin tetap menjadi sumber kebenaran konfigurasi server.

Dokumentasi:

- [Deployment](docs/DEPLOYMENT.md)
- [Integrasi Webmin/Virtualmin](docs/WEBMIN-INTEGRATION.md)

## Status

PoC:

- Login memakai akun Webmin (password + 2FA diverifikasi Webmin, akun panel disimpan di database).
- Dashboard metrik server (uptime, load, memori).
- Status service (nginx/apache, MariaDB/MySQL/PostgreSQL, Postfix, Dovecot, Webmin).
- Daftar domain dari `virtualmin list-domains --name-only`.

## Development

Butuh Rust 1.99+ dan Node.js 22+.

```sh
cp .env.example .env
# isi APP_KEY dan DATABASE_URL
cargo run
npm install
npm run dev
```

Atau jalankan semuanya: `npm run dev`.

Perintah berguna:

```sh
cargo test
cargo clippy --all-targets
npm run types:check
npm run build
```
