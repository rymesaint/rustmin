# Integrasi Webmin/Virtualmin

Tujuan: panel baru dan Webmin/Virtualmin **tidak saling bertabrakan**. Webmin/Virtualmin tetap menjadi sumber kebenaran konfigurasi server.

## Prinsip: satu penulis, banyak pembaca

- **Tulis** hanya lewat Virtualmin CLI/API.
- **Baca** juga lewat CLI/API yang sama, dengan cache pendek.
- Panel tidak pernah mengedit `/etc/postfix`, `/etc/bind`, vhost Apache/Nginx, atau file konfigurasi service lain secara langsung.

## Akun panel dan login

- Akun panel disimpan di tabel `panel_users` pada database panel sendiri (bukan di file `/etc/webmin/miniserv.users`).
- Password dan 2FA **tetap** diverifikasi oleh Webmin di `https://127.0.0.1:8443`; panel tidak menyimpan password pengguna.
- Alur login: username + password → jika Webmin meminta 2FA, token diisi di halaman `/login/two-factor`.
- Kredensial sementara untuk langkah 2FA disimpan terenkripsi (APP_KEY) di sesi, maksimal 5 percobaan, lalu dihapus.
- Setelah login berhasil, baris `panel_users` dibuat/diperbarui dan `last_login_at` dicatat.

## Kondisi saat ini (PoC)

`src/services/virtualmin.rs` hanya melakukan:

```sh
virtualmin list-domains --name-only
```

Hasilnya ditampilkan read-only di dashboard. Kalau perintah gagal (tidak ada Virtualmin, butuh privilege, dsb.), dashboard menampilkan status "tidak tersedia" dan tidak error.

## Operasi tulis (tahap berikutnya)

1. Buat `sudoers` allowlist yang sempit, contoh:

   ```
   server-panel ALL=(root) NOPASSWD: /usr/sbin/virtualmin create-domain *, /usr/sbin/virtualmin delete-domain *
   ```

   Jangan beri `NOPASSWD: ALL`.

2. Jalankan setiap aksi tulis sebagai **queued job** Laravel Rust, bukan di request HTTP langsung.
3. Catat setiap aksi ke audit log (siapa, kapan, parameter, hasil).
4. Setelah aksi selesai, invalidasi cache dan refresh data dari Virtualmin.

## Kontrol layanan (systemd)

Panel mengizinkan start/stop/restart/reload untuk daftar layanan tetap:
`nginx`, `mariadb`, `postgresql`, `postfix`, `dovecot`,
`php7.4-fpm`, `php8.2-fpm`, `php8.3-fpm`, `php8.4-fpm`,
`named`, `redis-server`, `fail2ban`, `clamav-freshclam`, `firewalld`,
`cron`, `ssh`, `rsyslog`, `atd`, `milter-greylist`, `opendkim`,
`saslauthd`, `postgrey`.

- Endpoint: `POST /services/{service}/control` dengan body `{ action }` (`start|stop|restart|reload`).
- Nama layanan dan aksi divalidasi terhadap allowlist; di luar itu ditolak.
- Izin sudo dibatasi di `/etc/sudoers.d/server-panel`:

  ```
  server-panel ALL=(root) NOPASSWD: /bin/systemctl start nginx, /bin/systemctl stop nginx, ...
  ```

  Jangan pernah `NOPASSWD: ALL`.
- Setiap aksi dicatat di log aplikasi (`service control` dengan user, service, aksi, hasil) dan meminta konfirmasi di UI.
- Stop layanan bisa membuat panel tidak terjangkau (mis. nginx): lakukan dengan sadar.

## Akses Webmin API

- Webmin tetap di port 8443; dari panel panggil `https://127.0.0.1:8443`.
- Buat user Webmin khusus dengan ACL terbatas dan API token.
- Simpan token di environment (`/etc/rustmin/rustmin.env`), bukan di database atau repo.
- Verifikasi sertifikat TLS; jangan matikan verifikasi.

## Sinkronisasi

- Data Virtualmin di-cache singkat (mis. 15-30 detik) lalu dibaca ulang.
- Setelah aksi tulis dari panel, cache langsung dihapus.
- Perubahan dari UI Webmin akan terlihat pada refresh berikutnya; tidak perlu event bus.

## Hal yang mudah salah

- Dua UI menulis resource yang sama pada saat bersamaan.
- Panel dijalankan sebagai root karena "biar gampang".
- Webmin dan panel sama-sama terbuka ke internet tanpa Cloudflare Access/2FA.
- Mengubah port Webmin yang sudah dipakai Cloudflare.

## Software package updates

Halaman `/packages` menampilkan paket yang dapat diperbarui dari `apt list
--upgradable` (dengan filter Semua/Security/Updates dan pencarian), daftar
repository dari `/etc/apt/sources.list` dan `/etc/apt/sources.list.d/*.list`,
serta jadwal dari `/etc/apt/apt.conf.d/10periodic` dan `20auto-upgrades`.

Aksi tulis (enable/disable, hapus, tambah repository, ubah jadwal) meminta
konfirmasi di UI, dicatat di log aplikasi, dan hanya menulis melalui helper
root yang sempit:

```
/usr/local/sbin/rustmin-apt-install <nama-file>
```

Helper tersebut memetakan nama file ke tujuan yang tetap di bawah
`/etc/apt/...` dan menyalin dari staging `/opt/rustmin/apt/<nama-file>`.
Sudoers hanya mengizinkan helper itu untuk user `server-panel`. Jangan
pernah memberi `NOPASSWD: ALL` atau akses tulis langsung ke `/etc/apt`.

Catatan: mengubah repository atau jadwal apt adalah perubahan konfigurasi
produksi. Lakukan hanya bila memang diinginkan, dan verifikasi dengan
`apt update` / `apt list --upgradable` setelahnya.

Pembaruan paket yang dipilih dijalankan di background oleh helper
`/usr/local/sbin/rustmin-apt-upgrade` (sudoers hanya mengizinkan helper
itu untuk user panel). Helper memvalidasi setiap nama terhadap daftar
`apt list --upgradable`, mengunci dengan `flock` agar tidak ada dua
pembaruan bersamaan, lalu menjalankan `apt-get install -y --only-upgrade`.
Output disimpan di `/opt/rustmin/apt/upgrade.log`. Nama di luar daftar
upgradable ditolak.

## Pengguna, grup, dan password lokal

Halaman `/users` membaca `/etc/passwd` dan `/etc/group` secara langsung.
Pembuatan/penghapusan user dan grup serta perubahan password hanya berjalan
melalui helper root sempit `/usr/local/sbin/rustmin-accounts`:

```
server-panel-accounts change-password <user>   (password lewat stdin)
server-panel-accounts create-user <user> <gecos> <shell> <0|1>
server-panel-accounts delete-user <user> <0|1>
server-panel-accounts create-group <group>
server-panel-accounts delete-group <group>
```

Sudoers hanya mengizinkan subperintah tersebut untuk user panel. Nama
pengguna/grup divalidasi (huruf kecil, angka, `_`, `-`, maks. 32 karakter),
shell harus ada di `/etc/shells` (atau `/usr/sbin/nologin`), dan password
dikirim lewat stdin ke `chpasswd` — bukan lewat argv.

Pengaman tambahan:

- Pengguna/grup sistem (UID/GID < 1000) tidak dapat dihapus atau diubah
  passwordnya dari panel.
- Akun yang sedang login tidak dapat dihapus atau diubah lewat halaman
  pengguna; gunakan halaman Ganti Password (`/account/password`), yang
  memverifikasi password saat ini ke Webmin terlebih dahulu.
- Grup yang menjadi grup utama pengguna tidak dapat dihapus.
- Hapus pengguna dengan direktori home dicentang terpisah dan eksplisit.
- Setiap aksi meminta konfirmasi di UI dan dicatat di log aplikasi
  (password tidak pernah dicatat).

Untuk akun dengan hash eksplisit di `/etc/webmin/miniserv.users` (mis. root),
helper juga menyinkronkan hash login panel tersebut, selain `chpasswd`,
agar password login panel dan password sistem tetap sama.

## Modul sistem tambahan

Semua modul berikut membaca/beraksi hanya melalui helper sudo sempit,
meminta konfirmasi di UI, dan mencatat aksi di log aplikasi
(password/proses sensitif tidak pernah dicatat):

- **System Log** (`/logs`): journald via helper `server-panel-logs journal`
  (filter unit/prioritas/jumlah baris) dan file log via `... file <key>`
  (allowlist: syslog, auth, mail, kern, dpkg, fail2ban, nginx access/error).
- **Scheduled Cron Jobs** (`/cron`): lihat/install/hapus crontab pengguna via
  `server-panel-cron` (`show|install|remove`), plus kelola
  `/etc/cron.allow` dan `/etc/cron.deny` (`access-add|access-remove`).
- **Running Processes** (`/processes`): daftar proses (ps) dan kirim sinyal
  TERM/KILL via `server-panel-process kill` (PID > 1 saja).
- **Log File Rotation** (`/logrotate`): daftar/edit `/etc/logrotate.d/*`,
  rotasi sekarang, dan hapus via `server-panel-logrotate`. Simpan ditolak
  bila `logrotate -d` melaporkan error.
- **File System Backup** (`/backups`): buat arsip tar.gz di background via
  `server-panel-backup create <src> <nama>` ke
  `/opt/rustmin/backups/`, unduh, dan hapus. Path `/proc`, `/sys`,
  `/dev`, `/run`, dan `/` ditolak. Jadwalkan backup berkala lewat Cron Jobs.
- **Disk Quotas** (`/quotas`): laporan `repquota -a` dan atur kuota blok via
  `server-panel-quota set` (0 = tanpa batas; kuota inode tidak diubah).
- **Disk & Network File Systems** (`/filesystems`): daftar mount (`df -hT`,
  termasuk NFS/CIFS) dan entri `/etc/fstab`; mount/unmount hanya untuk
  mount point yang terdaftar di fstab dan bukan `/`, via
  `server-panel-mount`.

## Pengaturan panel (`/settings`)

Halaman Pengaturan meniru modul Webmin Configuration, tetapi hanya mengatur
panel ini sendiri — konfigurasi Webmin di port 8443 tidak pernah diubah.

- **IP Access Control**: allowlist IP/CIDR tersimpan di tabel
  `panel_settings` dan ditegakkan oleh middleware pada semua route web
  (kosong = semua boleh). IP klien adalah yang diteruskan nginx
  (`CF-Connecting-IP` bila lewat Cloudflare, lihat
  `/etc/nginx/conf.d/panel-client-ip.conf`).
- **Ports and Addresses**: port panel diubah lewat helper
  `server-panel-panelport` yang menolak port 8443, memeriksa port bebas,
  membackup env+vhost, memperbarui proxy nginx, memvalidasi dengan
  `nginx -t`, lalu me-restart panel.
- **Logging & Authentication (masa sesi, URL aplikasi)**: level log, masa
  sesi, dan APP_URL ditulis lewat `server-panel-env-set` (allowlist kunci
  dengan validasi, backup env otomatis, lalu restart panel).
- **Authentication (kebijakan password)**: panjang minimal password dan
  kewajiban password saat ini disimpan di `panel_settings` dan berlaku
  seketika pada fitur ganti password.
- **Two Factor Authentication**: status TOTP per pengguna dibaca lewat
  `server-panel-2fa-status`; bila kewajiban 2FA diaktifkan, login akun
  tanpa TOTP ditolak.
- **SSL Encryption**: protokol TLS vhost panel diatur lewat
  `server-panel-tls` (backup vhost, `nginx -t`, reload). Sertifikat dan
  masa berlakunya ditampilkan read-only.
- **Web Server Options**: `client_max_body_size` vhost panel diatur lewat
  `server-panel-vhost-size` dengan pola yang sama.

Semua aksi meminta konfirmasi di UI, dicatat di log aplikasi, dan hanya
berjalan lewat helper sudo sempit di atas.

## Server modules (`/servers`)

Halaman Server Modules meniru modul Webmin per layanan: status unit+versi
paket, daftar file konfigurasi (global + vhost/zone existing), editor
konfigurasi, kontrol Start/Stop/Restart/Reload, dan pembuatan vhost/zone
baru (nginx, apache, bind).

Semua baca/tulis konfigurasi hanya melalui helper
`/usr/local/sbin/rustmin-config-read` dan
`server-panel-config-write` dengan allowlist path per kategori. Tulis selalu:
backup file lama ke `/opt/rustmin/backups/`, instal, validasi dengan
alat bawaan layanan (`nginx -t`, `apachectl configtest`, `named-checkconf`,
`doveconf -n`, `postfix check`, `proftpd -t`, `spamassassin --lint`,
`sshd -t`, `caddy validate`; khusus MariaDB: restart dan periksa aktif),
rollback otomatis bila validasi gagal, lalu reload/restart layanan.
Vhost nginx/apache yang ditulis ke `sites-available` otomatis ditautkan ke
`sites-enabled` sebelum validasi.

AWStats (`/awstats`) membuat laporan HTML per domain melalui helper
`server-panel-awstats` dan menyajikannya dari `/opt/rustmin/awstats/`.

Catatan produksi: vhost nginx/apache dan zone BIND di server ini juga
dikelola Virtualmin. Perubahan langsung di sini bisa ditimpa Virtualmin
pada operasi domain berikutnya — ini jalur darurat/kustom, bukan pengganti
pengelolaan domain Virtualmin.

Modul yang belum terpasang ditandai "Belum Setup" dan dapat dipasang dari
halaman detailnya: helper `server-panel-install <paket>` menjalankan
`apt-get install -y <paket>` di background (dengan flock yang sama seperti
upgrade paket) dan outputnya dialirkan live lewat SSE
`/servers/{module}/setup-log`. Nama paket berasal dari registry modul di
kode dan divalidasi ulang di helper.

Operasi panjang berikut memiliki progres live via SSE
(`services/live_log.rs`, tail file log + berhenti otomatis saat prosesnya
selesai): instalasi modul (`setup-<module>.log/.pid`), update paket terpilih
(`upgrade.log/.pid`, `GET /packages/upgrade-log`), pembuatan backup
(`<nama>.tar.gz.log/.pid` dengan `tar -v`, `GET /backups/create-log`), dan
generate laporan AWStats (`<domain>.log/.pid`,
`GET /awstats/generate-log`). Dashboard tetap memakai polling karena
payloadnya kecil dan berkala.

Unit systemd panel memakai `ProtectSystem=strict`, tetapi helper-belajar
membutuhkan tulis terbatas ke path sistem tertentu (config di `/etc`,
spool cron, direktori home, cache/dpkg apt, logrotate, /run, dan
`/opt/rustmin/{storage,backups,apt,awstats}`). Path-path itu didaftar
eksplisit di `ReadWritePaths` pada `deploy/systemd/server-panel.service`
serta unit queue-nya (disalin ke `/etc/systemd/system/`), dengan
`ProtectHome=false` (useradd/cron menulis ke /etc dan /home) dan
`PrivateMounts=false` (mount/unmount terlihat di host). Tanpa ini,
validator seperti `nginx -t` gagal dengan EROFS pada error log dan pid
file meski sintaks konfigurasinya benar.

## Manajemen database MariaDB (`/mysql`)

Halaman-halaman Database (`/mysql` untuk daftar database, lalu `/mysql/tables`, `/mysql/data`, `/mysql/users`, `/mysql/grants`, `/mysql/binlog`, `/mysql/connection`, `/mysql/ssl`, dan `/mysql/admin-password` — satu halaman per kartu) mengelola MariaDB lewat helper sudo sempit
`/usr/local/sbin/rustmin-mysql` dengan subperintah khusus per operasi
(bukan SQL bebas): daftar database beserta jumlah tabel/views/index dan
ukuran, buat/alter charset/drop database (database sistem ditolak),
daftar tabel dan kolom, lihat data per halaman, edit sel dan hapus baris
berdasarkan primary key tunggal (nilai dilewatkan sebagai hex), daftar
pengguna database, buat/drop pengguna, lihat SHOW GRANTS, serta
grant/revoke pada ruang lingkup global, database, tabel, dan field
(privileges divalidasi terhadap allowlist di helper). Kartu Binary Logging
dan SSL Certificate menampilkan status server apa adanya (di server ini
log_bin OFF dan have_ssl DISABLED), kartu Koneksi menampilkan
`SHOW FULL PROCESSLIST` dengan tombol tes koneksi, dan ganti password
admin mengubah user root yang ada. Semua aksi tulis meminta konfirmasi dan
dicatat di log aplikasi; password tidak pernah dicatat.

Modul PostgreSQL (`/postgres`, grup sidebar PostgreSQL) memakai pola yang
sama melalui helper `/usr/local/sbin/rustmin-postgres` yang menjalankan
`psql` sebagai user `postgres` (cluster default). Halaman-halamannya
terpisah per kartu seperti MariaDB: Databases, Tabel, Data Tabel, Pengguna
& Izin, Grant Editor (ruang lingkup global/database/schema/tabel/field),
WAL/Binary Log, Koneksi (pg_stat_activity + tes koneksi), SSL (status +
masa berlaku sertifikat), dan Password Admin (ALTER ROLE postgres).

Halaman Allowed Hosts PostgreSQL (`/postgres/pg-hba`) membaca aturan dari
view `pg_hba_file_rules` dan menambah/menghapus baris melalui helper
`server-panel-postgres hba-add|hba-delete`, yang membackup file terlebih
dahulu, memuat ulang konfigurasi, dan membatalkan perubahan bila server
melaporkan error pada aturan mana pun.

Kedua halaman Databases (MariaDB dan PostgreSQL) memiliki tombol Backup
per database: dump terkompresi (mysqldump/pg_dump) dibuat di background ke
`/opt/rustmin/db-backups/` dengan log progres live via SSE, dan dapat
diunduh atau dihapus dari kartu Backup Database.

Modul SSH Server (`/ssh`) meniru modul Webmin SSH Server: kartu
Authentication, Networking, Access Control, dan Misc Options mengedit
direktif `sshd_config` melalui helper `server-panel-sshd-set` (allowlist
direktif+validasi nilai di helper dan di kode, backup otomatis, validasi
`sshd -t` dengan rollback, lalu reload — khusus Port memakai restart),
Client Host Options dikelola lewat file `ssh_config` pada kartu Edit Config
Files (divalidasi `ssh -G`), User SSH Key Setup mengelola
`authorized_keys` per pengguna (tambah/hapus/generate ed25519 dengan kunci
privat ditampilkan sekali), dan Host SSH Keys mengelola
`/etc/ssh/ssh_host_*_key` (generate per tipe, rotate dengan backup kunci
lama, hapus dengan perlindungan kunci terakhir) — semuanya melalui helper
`server-panel-sshkeys`.

Modul File Manager (`/files`), Perl Modules (`/perl`), PHP Configuration
(`/php`), Ruby Gems (`/ruby`), System & Server Status (`/status`), dan
Terminal (`/terminal`) melengkapi panel. File Manager, modul Perl, gem Ruby,
php.ini, dan terminal menulis melalui helper root khusus
(`server-panel-files`, `server-panel-perl`, `server-panel-ruby`,
`server-panel-phpini`, `server-panel-terminal`) dengan allowlist dan
validasi nilai di helper maupun di kode Rust: path sensitif seperti
/etc/shadow serta /proc, /sys, /dev, /run ditolak, direktif php.ini
divalidasi per jenis nilai, nama modul/gem diperiksa ketat, dan perintah
terminal dijalankan sebagai root dengan timeout 25 detik serta audit log.
Instalasi modul Perl dan gem berjalan di background dengan log SSE langsung
seperti pola backup yang ada; transfer file mencakup upload multipart,
unduhan dari web via curl (http/https saja, maks 500 MB), dan unduhan dari
server (direktori sebagai .tar.gz).

Modul Bandwidth Monitoring (`/bandwidth`), Fail2Ban (`/fail2ban`), Firewalld
(`/firewalld`), Linux Firewall (`/firewall`), Network Configuration
(`/network`), NIS Client and Server (`/nis`), dan TCP Wrappers (`/wrappers`)
melengkapi panel. Bandwidth diukur dari counter /proc/net/dev (total sejak
boot + laju sampel 0,6 detik). Fail2Ban, Firewalld, iptables, jaringan
(hostname, resolv.conf, hosts, rute runtime), NIS (yp.conf, nsswitch,
/etc/default/nis, map sumber di /var/yp/src, securenets), dan TCP wrappers
menulis melalui helper root khusus (`server-panel-fail2ban`,
`server-panel-firewalld`, `server-panel-iptables`, `server-panel-network`,
`server-panel-nis`, `server-panel-wrappers`) dengan validasi berlapis di
helper dan kode: nama jail/zona/daemon, alamat IP/CIDR, port, nama host, dan
token rule diperiksa ketat; penonaktifan antarmuka pemilik rute default
ditolak. NIS mengikuti pola "Belum Setup" — paket `nis` dipasang lewat
tombol Setup dengan log SSE. Halaman Linux Firewall memberi peringatan
koeksistensi dengan firewalld yang terpasang.

Modul GRUB2 Boot Loader (`/grub`), Hardware Information (`/hardware`), Linux
RAID (`/raid`), Logical Volume Management (`/lvm`), Partition on Local Disks
(`/partitions`), Printer Administration (`/printers`), dan System Time
(`/time`) melengkapi panel. Semuanya menulis melalui helper root khusus
(`server-panel-grub`, `server-panel-hardware`, `server-panel-raid`,
`server-panel-lvm`, `server-panel-partition`, `server-panel-cups`,
`server-panel-time`) dengan validasi berlapis: nilai grub per direktif,
nama array/VG/LV, perangkat blok, posisi partisi (helper menolak disk
ter-mount), printer/URI, zona waktu, dan format tanggal-jam diperiksa ketat.
GRUB menyimpan ke /etc/default/grub lalu menjalankan update-grub dengan
rollback; CUPS mengikuti pola "Belum Setup" (install `cups` dengan log SSE)
karena belum terpasang; sinkronisasi waktu memakai systemd-timesyncd
(drop-in panel.conf) karena chrony tidak terpasang.

Modul Virtual Servers (`/virtualservers`) menyediakan alur Virtualmin dari
panel: wizard pembuatan (virtual server top-level, sub-server via
`--parent`, subdomain via `--subdom`, alias via `--alias*`) dengan langkah
jenis/domain → fitur → tinjauan, pengelolaan server terpilih (ganti nama
domain, ganti IP, clone, pasang sertifikat, Lets Encrypt/self-signed,
aktifkan/nonaktifkan, hapus dengan konfirmasi ketik-ulang), web apps
(install-script), DNS (options SPF/DMARC dan record via modify-dns), web
configuration (editor nginx existing, proxy website/direktori, opsi PHP via
modify-php-ini, versi/mode PHP-FPM via modify-web, redirects), serta logs
dan reports (AWStats existing, disk usage cache background, access/error/
PHP/action log viewer). Semua mutasi berjalan melalui helper
`server-panel-vservers` (allowlist perintah Virtualmin + penolakan flag
berbahaya seperti --skip-warnings) dan `server-panel-vsfiles`, dengan
operasi panjang (create/clone/delete/install script/LetsEncrypt) di
background berlog SSE. Field sensitif dari list-domains (hash password,
password database) tidak pernah diteruskan ke frontend.
