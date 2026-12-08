use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use serde::Serialize;

use crate::models::VirtualServer;
use crate::services::accounts;
use crate::services::mysql;
use crate::services::postgres;
use crate::services::virtual_servers::{
    CertFields, DnsRecord, InstalledScript, ProxyInfo, RedirectInfo, VsInfo, valid_domain, valid_feature, valid_ip,
    valid_user,
};
use crate::services::webserver_convert;

const VS_HELPER: &str = "/usr/local/sbin/rustmin-vs";

pub async fn find_row(domain: &str) -> Option<VirtualServer> {
    VirtualServer::first_where(VirtualServer::domain.eq(domain))
        .await
        .ok()
        .flatten()
}

pub async fn native_domains() -> Vec<String> {
    VirtualServer::query()
        .get()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|row| row.domain)
        .collect()
}

#[derive(Serialize, Clone)]
pub struct WebServerStatus {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub installed: bool,
    pub active: bool,
}

const WEBSERVER_SPECS: [(&str, &str, &str, &str); 3] = [
    ("nginx", "Nginx", "nginx", "/usr/sbin/nginx"),
    ("caddy", "Caddy", "caddy", "/usr/bin/caddy"),
    ("apache", "Apache", "apache2", "/usr/sbin/apache2"),
];

pub fn webserver_statuses() -> Vec<WebServerStatus> {
    WEBSERVER_SPECS
        .iter()
        .map(|(id, label, unit, probe)| {
            let installed = std::path::Path::new(probe).exists();
            let active = std::process::Command::new("systemctl")
                .args(["is-active", unit])
                .output()
                .map(|out| out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "active")
                .unwrap_or(false);
            WebServerStatus {
                id: (*id).to_string(),
                label: (*label).to_string(),
                unit: (*unit).to_string(),
                installed,
                active,
            }
        })
        .collect()
}

/// Pilihan eksplisit harus terpasang; pilihan kosong memakai web server
/// aktif pertama dengan prioritas nginx, lalu caddy, lalu apache.
pub fn resolve_webserver(requested: &str, statuses: &[WebServerStatus]) -> Option<String> {
    let requested = requested.trim().to_lowercase();
    if !requested.is_empty() {
        return statuses
            .iter()
            .find(|status| status.id == requested && status.installed)
            .map(|status| status.id.clone());
    }
    for id in ["nginx", "caddy", "apache"] {
        if let Some(status) = statuses
            .iter()
            .find(|status| status.id == id && status.installed && status.active)
        {
            return Some(status.id.clone());
        }
    }
    None
}

pub fn active_webserver() -> Option<String> {
    resolve_webserver("", &webserver_statuses())
}

pub fn valid_webserver_id(id: &str) -> bool {
    matches!(id, "nginx" | "caddy" | "apache")
}

fn webserver_of(row: &VirtualServer) -> String {
    if valid_webserver_id(&row.webserver) {
        row.webserver.clone()
    } else {
        "nginx".to_string()
    }
}

pub fn row_info(row: &VirtualServer) -> VsInfo {
    VsInfo {
        domain: row.domain.clone(),
        id: row.id.to_string(),
        server_type: match row.server_type.as_str() {
            "subserver" => "Sub-server".to_string(),
            "subdomain" => "Subdomain".to_string(),
            "alias" => "Alias server".to_string(),
            _ => "Top-level server".to_string(),
        },
        url: format!("http://{}/", row.domain),
        username: row.username.clone(),
        home: row.home.clone(),
        html_dir: row.html_dir.clone(),
        created_on: format!("{}", row.created_at),
        ip_address: if row.ip_address.is_empty() {
            format!("{} (Shared)", primary_ipv4())
        } else {
            row.ip_address.clone()
        },
        features: row.features.split_whitespace().map(str::to_string).collect(),
        webserver: webserver_of(row),
        php_mode: row.php_mode.clone(),
        php_version: row.php_version.clone(),
        php_error_log: if row.php_log_enabled {
            format!("{}/logs/php_log", row.home)
        } else {
            String::new()
        },
        access_log: format!("/var/log/virtualmin/{}_access_log", row.domain),
        error_log: format!("/var/log/virtualmin/{}_error_log", row.domain),
        ssl_expiry: row.ssl_expiry.clone().unwrap_or_default(),
        ssl_candidates: format!("{} www.{}", row.domain, row.domain),
        disabled: row.disabled,
        native: true,
        legacy: false,
    }
}

pub fn primary_ipv4() -> String {
    match std::process::Command::new("hostname").arg("-I").output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .find(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok())
            .unwrap_or_default()
            .to_string(),
        Err(_) => String::new(),
    }
}

fn server_ip(row: &VirtualServer) -> String {
    if row.ip_address.is_empty() {
        primary_ipv4()
    } else {
        row.ip_address.clone()
    }
}

async fn vs_run(args: &[&str], stdin_data: Option<&str>) -> (bool, String) {
    exec(VS_HELPER, args, stdin_data).await
}

async fn exec(helper: &str, args: &[&str], stdin_data: Option<&str>) -> (bool, String) {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(helper);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return (false, String::new());
    };
    if let Some(mut stdin) = child.stdin.take()
        && let Some(data) = stdin_data
    {
        let _ = stdin.write_all(data.as_bytes()).await;
    }
    match child.wait_with_output().await {
        Ok(output) if output.status.success() => (true, String::from_utf8_lossy(&output.stdout).to_string()),
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            (false, format!("{stdout}{stderr}").trim().to_string())
        }
        Err(_) => (false, String::new()),
    }
}

fn socket_path(version: &str, pool_id: &str) -> String {
    format!("/run/php/php{version}-fpm-{pool_id}.sock")
}

pub fn zone_template(domain: &str, ip: &str, mail: bool) -> String {
    let serial = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        / 86_400)
        * 100
        + 1;
    let mut out = format!(
        "$TTL 3600\n{domain}. IN SOA ns1.{domain}. hostmaster.{domain}. (\n{serial} 7200 3600 1209600 3600 )\n{domain}. IN NS ns1.{domain}.\nns1 IN A {ip}\n{domain}. IN A {ip}\nwww IN A {ip}\n"
    );
    if mail {
        out.push_str(&format!(
            "{domain}. IN MX 10 mail.{domain}.\nmail IN A {ip}\n{domain}. IN TXT \"v=spf1 mx -all\"\n"
        ));
    }
    out
}

fn bump_serial(content: &str) -> String {
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    for line in lines.iter_mut() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() == 1
            && let Ok(serial) = tokens[0].parse::<u64>()
        {
            *line = (serial + 1).to_string();
            break;
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn vhost_template(row: &VirtualServer) -> String {
    let listen_ip = if row.ip_address.is_empty() {
        String::new()
    } else {
        format!("{}:", row.ip_address)
    };
    let mut out = String::new();
    out.push_str("server {\n");
    out.push_str(&format!("\tlisten {}80;\n", listen_ip));
    if row.ssl_enabled {
        out.push_str(&format!("\tlisten {}443 ssl http2;\n", listen_ip));
        out.push_str(&format!(
            "\tssl_certificate /etc/ssl/rustmin/{}/ssl.cert;\n\tssl_certificate_key /etc/ssl/rustmin/{}/ssl.key;\n\tssl_protocols TLSv1.2 TLSv1.3;\n",
            row.domain, row.domain
        ));
    }
    let names = if row.server_type == "alias" {
        row.domain.clone()
    } else {
        format!("{} www.{}", row.domain, row.domain)
    };
    out.push_str(&format!("\tserver_name {};\n", names));
    out.push_str(&format!("\troot {};\n", row.html_dir));
    out.push_str("\tindex index.php index.htm index.html;\n");
    out.push_str(&format!(
        "\taccess_log /var/log/virtualmin/{}_access_log;\n\terror_log /var/log/virtualmin/{}_error_log;\n",
        row.domain, row.domain
    ));
    out.push_str("\tlocation / {\n\t\ttry_files $uri $uri/ =404;\n\t}\n");
    out.push_str(&format!(
        "\tlocation ~ \\.php(/|$) {{\n\t\ttry_files $uri =404;\n\t\tfastcgi_pass unix:{};\n\t\tinclude fastcgi_params;\n\t\tfastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n\t}}\n",
        socket_path(&row.php_version, &row.pool_id)
    ));
    out.push_str("}\n");
    out
}

pub fn pool_template(row: &VirtualServer) -> String {
    let mut out = format!(
        "[{}]\nuser = {}\ngroup = {}\nlisten = {}\nlisten.owner = {}\nlisten.group = {}\npm = {}\npm.max_children = 5\npm.start_servers = 2\npm.min_spare_servers = 1\npm.max_spare_servers = 3\ncatch_workers_output = yes\n",
        row.pool_id,
        row.username,
        row.username,
        socket_path(&row.php_version, &row.pool_id),
        row.username,
        row.username,
        row.fpm_mode,
    );
    if row.php_log_enabled {
        out.push_str(&format!(
            "php_admin_value[error_log] = {}/logs/php_log\nphp_admin_flag[log_errors] = on\n",
            row.home
        ));
    }
    for line in row.php_ini.lines() {
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            if !key.is_empty() && !value.is_empty() {
                out.push_str(&format!("php_admin_value[{key}] = {value}\n"));
            }
        }
    }
    out
}

fn has_feature(row: &VirtualServer, feature: &str) -> bool {
    row.features.split_whitespace().any(|f| f == feature)
}

async fn write_pool(row: &VirtualServer) -> bool {
    vs_run(
        &["write-pool", &row.pool_id, &row.php_version],
        Some(&pool_template(row)),
    )
    .await
    .0
}

fn render_web_content(webserver: &str, ip: &str, nginx_content: &str) -> Result<String, String> {
    match webserver {
        "nginx" => Ok(nginx_content.to_string()),
        "caddy" => {
            let converted = webserver_convert::convert("nginx", "caddy", nginx_content)?;
            Ok(adjust_caddy_addresses(&converted, ip, nginx_content))
        }
        "apache" => webserver_convert::convert("nginx", "apache", nginx_content),
        _ => Err(format!("Web server tidak dikenal: {webserver}")),
    }
}

fn adjust_caddy_addresses(converted: &str, ip: &str, nginx_content: &str) -> String {
    let has_ssl = nginx_content
        .lines()
        .any(|line| line.trim().starts_with("listen") && line.contains("443"));
    let mut lines: Vec<String> = converted.lines().map(str::to_string).collect();
    if let Some(first) = lines.first_mut()
        && first.trim_end().ends_with('{')
    {
        let addresses_part = first.trim_end().trim_end_matches('{').trim();
        let addresses: Vec<String> = addresses_part
            .split(',')
            .map(|part| {
                let part = part.trim();
                if has_ssl || part.contains("://") {
                    part.to_string()
                } else {
                    format!("http://{part}")
                }
            })
            .collect();
        *first = format!("{} {{", addresses.join(", "));
        if !ip.is_empty() {
            lines.insert(1, format!("\tbind {ip}"));
        }
    }
    lines.join("\n") + "\n"
}

fn web_write_cmd(webserver: &str) -> &'static str {
    match webserver {
        "caddy" => "write-caddy",
        "apache" => "write-apache",
        _ => "write-nginx",
    }
}

async fn write_web_rendered(row: &VirtualServer, rendered: &str) -> (bool, String) {
    let cmd = web_write_cmd(&webserver_of(row));
    vs_run(&[cmd, &row.domain], Some(rendered)).await
}

async fn write_web_content(row: &VirtualServer, nginx_content: &str) -> bool {
    let webserver = webserver_of(row);
    let rendered = match render_web_content(&webserver, &row.ip_address, nginx_content) {
        Ok(rendered) => rendered,
        Err(_) => return false,
    };
    write_web_rendered(row, &rendered).await.0
}

async fn write_web(row: &VirtualServer) -> bool {
    write_web_content(row, &vhost_template(row)).await
}

async fn remove_web(row: &VirtualServer) -> bool {
    let cmd = match webserver_of(row).as_str() {
        "caddy" => "remove-caddy",
        "apache" => "remove-apache",
        _ => "remove-nginx",
    };
    vs_run(&[cmd, &row.domain], None).await.0
}

/// Konten kanonis (template Nginx) untuk operasi yang memanipulasi string
/// konfigurasi; baris native non-Nginx memakai template sebagai titik awal.
async fn managed_content(row: &VirtualServer) -> String {
    if webserver_of(row) == "nginx" {
        crate::services::virtual_servers::nginx_content(&row.domain).await
    } else {
        vhost_template(row)
    }
}

async fn write_zone_row(row: &VirtualServer) -> bool {
    let content = zone_template(&row.domain, &server_ip(row), has_feature(row, "mail"));
    vs_run(&["write-zone", &row.domain], Some(&content)).await.0
}

async fn write_all_files(log: &mut OpLog, row: &VirtualServer) -> bool {
    let mut step = 0usize;

    if has_feature(row, "web") {
        step += 1;
        let socket = socket_path(&row.php_version, &row.pool_id);
        log_line(
            log,
            &format!(
                "[{step}] php-fpm: menulis pool {} (PHP {}, socket {socket})…",
                row.pool_id, row.php_version
            ),
        )
        .await;
        let (ok, out) = vs_run(
            &["write-pool", &row.pool_id, &row.php_version],
            Some(&pool_template(row)),
        )
        .await;
        log_result(
            log,
            ok,
            &format!("Pool PHP-FPM {} ditulis dan lolos validasi php-fpm -t.", row.pool_id),
            "Pool PHP-FPM gagal ditulis/divalidasi",
            &out,
        )
        .await;
        if !ok {
            return false;
        }
    }

    if has_feature(row, "dns") {
        step += 1;
        let ip = server_ip(row);
        log_line(
            log,
            &format!("[{step}] dns: menulis zone BIND {} (IP {ip})…", row.domain),
        )
        .await;
        let content = zone_template(&row.domain, &ip, has_feature(row, "mail"));
        let (ok, out) = vs_run(&["write-zone", &row.domain], Some(&content)).await;
        log_result(
            log,
            ok,
            &format!("Zone BIND {} ditulis dan lolos named-checkzone.", row.domain),
            "Zone BIND gagal ditulis/divalidasi",
            &out,
        )
        .await;
        if !ok {
            return false;
        }
    }

    if has_feature(row, "web") {
        step += 1;
        let webserver = webserver_of(row);
        let target_desc = match webserver.as_str() {
            "caddy" => "/etc/caddy/Caddyfile (section rustmin)".to_string(),
            "apache" => format!(
                "/etc/apache2/sites-available/{}.conf (+ symlink sites-enabled)",
                row.domain
            ),
            _ => format!(
                "/etc/nginx/sites-available/{}.conf (+ symlink sites-enabled)",
                row.domain
            ),
        };
        log_line(
            log,
            &format!("[{step}] web: memakai web server {webserver} untuk {}…", row.domain),
        )
        .await;
        log_line(log, &format!("[{step}] web: menulis konfigurasi ke {target_desc}…")).await;
        let rendered = match render_web_content(&webserver, &row.ip_address, &vhost_template(row)) {
            Ok(rendered) => rendered,
            Err(e) => {
                log_line(log, &format!("[GAGAL] Render konfigurasi {webserver} gagal: {e}")).await;
                return false;
            }
        };
        let cmd = match webserver.as_str() {
            "caddy" => "write-caddy",
            "apache" => "write-apache",
            _ => "write-nginx",
        };
        let (ok, out) = vs_run(&[cmd, &row.domain], Some(&rendered)).await;
        log_result(
            log,
            ok,
            &format!(
                "Konfigurasi {webserver} untuk {} ditulis dan lolos validasi.",
                row.domain
            ),
            &format!("Konfigurasi {webserver} gagal ditulis/divalidasi"),
            &out,
        )
        .await;
        if !ok {
            return false;
        }
        match webserver_statuses().into_iter().find(|s| s.id == webserver) {
            Some(status) if status.active => {
                log_line(
                    log,
                    &format!(
                        "[OK] Layanan {} aktif — konfigurasi dimuat ulang otomatis.",
                        status.unit
                    ),
                )
                .await;
            }
            Some(status) => {
                log_line(
                    log,
                    &format!(
                        "[INFO] Layanan {} tidak aktif — konfigurasi hanya ditulis dan tidak dinyalakan otomatis. Aktifkan lewat Server Modules bila ingin dipakai.",
                        status.unit
                    ),
                )
                .await;
            }
            None => {
                log_line(log, &format!("[INFO] Status layanan {webserver} tidak terbaca.")).await;
            }
        }
    }

    log_line(log, "[OK] Semua file konfigurasi selesai ditulis.").await;
    true
}

struct OpLog {
    file: tokio::fs::File,
    child: tokio::process::Child,
}

async fn begin_op(op: &str) -> Option<OpLog> {
    let log_path = crate::services::virtual_servers::log_path(op)?;
    let dir = log_path.parent()?;
    std::fs::create_dir_all(dir).ok()?;
    let file = match tokio::fs::File::create(&log_path).await {
        Ok(file) => file,
        Err(_) => {
            let _ = tokio::fs::remove_file(&log_path).await;
            tokio::fs::File::create(&log_path).await.ok()?
        }
    };
    let child = Command::new("sleep").arg("999999").spawn().ok()?;
    if let Some(id) = child.id()
        && let Some(pid_path) = crate::services::virtual_servers::pid_path(op)
    {
        let _ = std::fs::write(&pid_path, id.to_string());
    }
    Some(OpLog { file, child })
}

async fn log_line(log: &mut OpLog, message: &str) {
    let _ = log.file.write_all(format!("{message}\n").as_bytes()).await;
}

async fn finish_op(mut log: OpLog) {
    let _ = log.child.kill().await;
}

fn first_detail(output: &str) -> String {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("tanpa output dari helper");
    let mut text = line.to_string();
    if text.chars().count() > 300 {
        text = text.chars().take(300).collect();
    }
    text
}

async fn log_result(log: &mut OpLog, ok: bool, success: &str, failure: &str, output: &str) {
    if ok {
        log_line(log, &format!("[OK] {success}")).await;
    } else {
        log_line(log, &format!("[GAGAL] {failure}: {}", first_detail(output))).await;
    }
}

fn sanitize_ident(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    cleaned.trim_matches('_').to_string()
}

async fn maybe_create_databases(log: &mut OpLog, row: &VirtualServer, features: &[String], password: &str) {
    let ident = sanitize_ident(&row.username);
    if ident.is_empty() {
        log_line(log, "[db] Username tidak valid untuk nama database — dilewati.").await;
        return;
    }
    let mut any = false;
    if features.iter().any(|f| f == "mysql") {
        any = true;
        log_line(log, &format!("[db] Membuat database MariaDB {ident}…")).await;
        if mysql::create_database(&ident, "utf8mb4", "utf8mb4_general_ci").await {
            log_line(log, &format!("[OK] Database MariaDB {ident} dibuat.")).await;
            let privs = mysql::PRIVILEGES.join(",");
            let user_ok = mysql::create_user(&ident, "%", password, &privs).await;
            log_result(
                log,
                user_ok,
                &format!("User MariaDB {ident}@% dibuat dengan hak pada database {ident}."),
                "User MariaDB gagal dibuat",
                "",
            )
            .await;
        } else {
            log_line(log, &format!("[GAGAL] Database MariaDB {ident} tidak dapat dibuat.")).await;
        }
    }
    if features.iter().any(|f| f == "postgres") {
        any = true;
        log_line(log, &format!("[db] Membuat database PostgreSQL {ident}…")).await;
        let db_ok = postgres::create_database("5432", &ident).await;
        log_result(
            log,
            db_ok,
            &format!("Database PostgreSQL {ident} dibuat."),
            "Database PostgreSQL gagal dibuat",
            "",
        )
        .await;
        if db_ok {
            let user_ok = postgres::create_user("5432", &ident, password).await;
            log_result(
                log,
                user_ok,
                &format!("User PostgreSQL {ident} dibuat."),
                "User PostgreSQL gagal dibuat",
                "",
            )
            .await;
        }
    }
    if !any {
        log_line(
            log,
            "[db] Tidak ada fitur database yang diminta — pembuatan database dilewati.",
        )
        .await;
    }
}

async fn cleanup_partial(log: &mut OpLog, row: &VirtualServer, delete_user: bool) -> Vec<String> {
    let mut failures: Vec<String> = Vec::new();
    log_line(
        log,
        &format!(
            "[cleanup] Membersihkan sisa virtual server {} yang gagal dibuat…",
            row.domain
        ),
    )
    .await;
    let ok = remove_web(row).await;
    log_result(
        log,
        ok,
        "Konfigurasi web server dihapus.",
        "cleanup konfigurasi web server gagal",
        "",
    )
    .await;
    if !ok {
        failures.push("hapus konfigurasi web server".to_string());
    }
    if has_feature(row, "dns") {
        let (ok, out) = vs_run(&["remove-zone", &row.domain], None).await;
        log_result(
            log,
            ok,
            &format!("Zone BIND {} dihapus.", row.domain),
            "cleanup zone BIND gagal",
            &out,
        )
        .await;
        if !ok {
            failures.push("hapus zone BIND".to_string());
        }
    }
    if has_feature(row, "web") {
        let (ok, out) = vs_run(&["remove-pool", &row.pool_id, &row.php_version], None).await;
        log_result(
            log,
            ok,
            &format!("Pool PHP-FPM {} dihapus.", row.pool_id),
            "cleanup pool PHP-FPM gagal",
            &out,
        )
        .await;
        if !ok {
            failures.push("hapus pool PHP-FPM".to_string());
        }
    }
    let deleted = row.clone().delete().await;
    let ok = deleted.is_ok();
    log_result(
        log,
        ok,
        "Record database virtual_servers dihapus.",
        "cleanup record database gagal",
        "",
    )
    .await;
    if !ok {
        failures.push("hapus record database".to_string());
    }
    if delete_user {
        let ok = accounts::delete_user(&row.username, true).await;
        log_result(
            log,
            ok,
            &format!("User sistem {} dihapus beserta home-nya.", row.username),
            "cleanup user sistem gagal",
            "",
        )
        .await;
        if !ok {
            failures.push("hapus user sistem".to_string());
        }
    }
    failures
}

pub fn create_top(
    domain: &str,
    user: &str,
    password: &str,
    desc: &str,
    features: &[String],
    ip: &str,
    webserver: &str,
) -> bool {
    if !valid_domain(domain) || !valid_user(user) || features.iter().any(|f| !valid_feature(f)) {
        return false;
    }
    if !ip.is_empty() && !valid_ip(ip) {
        return false;
    }
    let wants_web = features.iter().any(|f| f == "web");
    let resolved_webserver = resolve_webserver(webserver, &webserver_statuses());
    if wants_web && resolved_webserver.is_none() {
        return false;
    }
    let webserver = resolved_webserver.unwrap_or_default();
    let domain = domain.to_string();
    let user = user.to_string();
    let password = password.to_string();
    let desc = desc.to_string();
    let features: Vec<String> = features.to_vec();
    let ip = ip.to_string();

    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("create").await else {
            return;
        };
        log_line(
            &mut log,
            &format!("[setup] Membuat virtual server {domain} untuk user {user}…"),
        )
        .await;
        if wants_web {
            log_line(&mut log, &format!("[setup] Web server {webserver}…")).await;
        }

        log_line(
            &mut log,
            &format!(
                "[setup] Fitur: {} | IP: {}",
                if features.is_empty() {
                    "(tidak ada)".to_string()
                } else {
                    features.join(", ")
                },
                if ip.is_empty() {
                    "shared".to_string()
                } else {
                    ip.clone()
                }
            ),
        )
        .await;
        log_line(&mut log, &format!("[setup] Memeriksa domain {domain}…")).await;
        if find_row(&domain).await.is_some() {
            log_line(&mut log, "[setup] GAGAL: Domain sudah ada di RustMin. Dibatalkan.").await;
            finish_op(log).await;
            return;
        }

        log_line(&mut log, &format!("[OK] Domain {domain} belum terdaftar.")).await;

        let home = format!("/home/{user}");
        let html_dir = format!("{home}/public_html");

        log_line(&mut log, &format!("[setup] Memeriksa user sistem {user}…")).await;
        if accounts::find_user(&user).is_some() {
            log_line(&mut log, "[setup] User sistem sudah ada. Dibatalkan.").await;
            finish_op(log).await;
            return;
        }
        log_line(
            &mut log,
            &format!("[user] Membuat user sistem {user} (home {home}, shell /usr/sbin/nologin)…"),
        )
        .await;
        if !accounts::create_user(&user, &domain, "/usr/sbin/nologin", true, Some(&password)).await {
            log_line(&mut log, "[setup] GAGAL: pembuatan user sistem gagal.").await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, &format!("[OK] User sistem {user} dibuat.")).await;

        let dirs = [
            html_dir.clone(),
            format!("{home}/logs"),
            format!("{home}/cgi-bin"),
            format!("{home}/etc"),
        ];
        let mut dir_args: Vec<&str> = vec!["mkdirs", &user];
        dir_args.extend(dirs.iter().map(|d| d.as_str()));
        log_line(&mut log, &format!("[setup] Membuat direktori: {}…", dirs.join(", "))).await;
        if !vs_run(&dir_args, None).await.0 {
            log_line(
                &mut log,
                "[setup] GAGAL: pembuatan direktori gagal. Membersihkan user yang baru dibuat…",
            )
            .await;
            let _ = accounts::delete_user(&user, true).await;
            finish_op(log).await;
            return;
        }

        let row = match laravel::model::create!(VirtualServer {
            domain: domain.clone(),
            username: user.clone(),
            server_type: "top".to_string(),
            parent_domain: None::<String>,
            target_domain: None::<String>,
            pool_id: user.clone(),
            home: home.clone(),
            html_dir: html_dir.clone(),
            ip_address: ip.clone(),
            features: features.join(" "),
            webserver,
            description: desc.clone(),
            php_version: "8.4".to_string(),
            php_mode: "fpm".to_string(),
            fpm_mode: "dynamic".to_string(),
            php_ini: String::new(),
            php_log_enabled: false,
            ssl_enabled: false,
            ssl_expiry: None::<String>,
            disabled: false,
        })
        .await
        {
            Ok(row) => row,
            Err(e) => {
                log_line(
                    &mut log,
                    &format!("[setup] GAGAL: simpan database gagal: {e}. Membersihkan user yang baru dibuat…"),
                )
                .await;
                let _ = accounts::delete_user(&user, true).await;
                finish_op(log).await;
                return;
            }
        };

        log_line(
            &mut log,
            &format!("[OK] Record virtual server disimpan (ID {}).", row.id),
        )
        .await;

        if !write_all_files(&mut log, &row).await {
            log_line(
                &mut log,
                "[setup] GAGAL: penulisan konfigurasi (pool/zone/web server) gagal. Membersihkan…",
            )
            .await;
            cleanup_partial(&mut log, &row, true).await;
            finish_op(log).await;
            return;
        }

        maybe_create_databases(&mut log, &row, &features, &password).await;
        log_line(
            &mut log,
            &format!(
                "[setup] BERHASIL: Virtual server {domain} selesai dibuat (user {user}, web server {}, fitur {}).",
                row.webserver,
                if features.is_empty() {
                    "(tidak ada)".to_string()
                } else {
                    features.join(", ")
                }
            ),
        )
        .await;
        log_line(
            &mut log,
            &format!("[setup] Selesai. Website: http://{domain}/ — arahkan DNS domain ke IP server ini."),
        )
        .await;
        finish_op(log).await;
    });

    true
}

// ---------- sub-server, subdomain, alias ----------

fn first_label(domain: &str) -> String {
    domain.split('.').next().unwrap_or_default().to_string()
}

pub fn create_subserver(parent: &VirtualServer, domain: &str, features: &[String], webserver: &str) -> bool {
    if !valid_domain(domain) || features.iter().any(|f| !valid_feature(f)) {
        return false;
    }
    let statuses = webserver_statuses();
    let wants_web = features.iter().any(|f| f == "web");
    let resolved_webserver = resolve_webserver(webserver, &statuses).or_else(|| {
        statuses
            .iter()
            .find(|s| s.id == parent.webserver && s.installed)
            .map(|s| s.id.clone())
    });
    if wants_web && resolved_webserver.is_none() {
        return false;
    }
    let webserver = resolved_webserver.unwrap_or_default();
    let parent = parent.clone();
    let domain = domain.to_string();
    let features: Vec<String> = features.to_vec();

    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("create").await else {
            return;
        };
        log_line(
            &mut log,
            &format!("[setup] Membuat sub-server {domain} di bawah {}", parent.domain),
        )
        .await;
        if wants_web {
            log_line(&mut log, &format!("[setup] Web server {webserver}…")).await;
        }
        log_line(&mut log, &format!("[setup] Memeriksa domain {domain}…")).await;
        if find_row(&domain).await.is_some() {
            log_line(&mut log, "[setup] GAGAL: Domain sudah ada. Dibatalkan.").await;
            finish_op(log).await;
            return;
        }
        let slug = first_label(&domain);
        let home = format!("{}/{}", parent.home, slug);
        let html_dir = format!("{home}/public_html");
        let pool_id = format!("{}-{}", parent.pool_id, slug);

        let dirs = [html_dir.clone(), format!("{home}/logs"), format!("{home}/cgi-bin")];
        let mut dir_args: Vec<&str> = vec!["mkdirs", &parent.username];
        dir_args.extend(dirs.iter().map(|d| d.as_str()));
        log_line(&mut log, &format!("[setup] Membuat direktori: {}…", dirs.join(", "))).await;
        if !vs_run(&dir_args, None).await.0 {
            log_line(&mut log, "[setup] GAGAL: pembuatan direktori gagal.").await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, "[OK] Direktori dibuat.").await;

        let row = match laravel::model::create!(VirtualServer {
            domain: domain.clone(),
            username: parent.username.clone(),
            server_type: "subserver".to_string(),
            parent_domain: Some(parent.domain.clone()),
            target_domain: None::<String>,
            pool_id,
            home,
            html_dir,
            ip_address: parent.ip_address.clone(),
            features: features.join(" "),
            webserver,
            description: String::new(),
            php_version: parent.php_version.clone(),
            php_mode: "fpm".to_string(),
            fpm_mode: parent.fpm_mode.clone(),
            php_ini: parent.php_ini.clone(),
            php_log_enabled: parent.php_log_enabled,
            ssl_enabled: false,
            ssl_expiry: None::<String>,
            disabled: false,
        })
        .await
        {
            Ok(row) => row,
            Err(e) => {
                log_line(&mut log, &format!("[setup] GAGAL: simpan database gagal: {e}")).await;
                finish_op(log).await;
                return;
            }
        };

        log_line(
            &mut log,
            &format!("[OK] Record virtual server disimpan (ID {}).", row.id),
        )
        .await;

        if !write_all_files(&mut log, &row).await {
            log_line(&mut log, "[setup] GAGAL: penulisan konfigurasi gagal. Membersihkan…").await;
            cleanup_partial(&mut log, &row, false).await;
            finish_op(log).await;
            return;
        }
        log_line(
            &mut log,
            &format!("[setup] BERHASIL: Virtual server {domain} selesai dibuat."),
        )
        .await;
        log_line(&mut log, &format!("[setup] Selesai. Website: http://{domain}/")).await;
        finish_op(log).await;
    });
    true
}

pub fn create_subdomain(parent: &VirtualServer, domain: &str, features: &[String], webserver: &str) -> bool {
    if !valid_domain(domain) || domain == parent.domain || !domain.ends_with(&parent.domain) {
        return false;
    }
    if features.iter().any(|f| !valid_feature(f)) {
        return false;
    }
    let statuses = webserver_statuses();
    let wants_web = features.iter().any(|f| f == "web");
    let resolved_webserver = resolve_webserver(webserver, &statuses).or_else(|| {
        statuses
            .iter()
            .find(|s| s.id == parent.webserver && s.installed)
            .map(|s| s.id.clone())
    });
    if wants_web && resolved_webserver.is_none() {
        return false;
    }
    let webserver = resolved_webserver.unwrap_or_default();
    let parent = parent.clone();
    let domain = domain.to_string();
    let features: Vec<String> = features.to_vec();

    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("create").await else {
            return;
        };
        log_line(
            &mut log,
            &format!("[setup] Membuat subdomain {domain} di bawah {}", parent.domain),
        )
        .await;
        if wants_web {
            log_line(&mut log, &format!("[setup] Web server {webserver}…")).await;
        }
        log_line(&mut log, &format!("[setup] Memeriksa domain {domain}…")).await;
        if find_row(&domain).await.is_some() {
            log_line(&mut log, "[setup] GAGAL: Domain sudah ada. Dibatalkan.").await;
            finish_op(log).await;
            return;
        }
        let slug = first_label(&domain);
        let html_dir = format!("{}/public_html/{}", parent.home, slug);
        let pool_id = format!("{}-{}", parent.pool_id, slug);

        log_line(&mut log, &format!("[setup] Membuat direktori {html_dir}…")).await;
        let dir_args: Vec<&str> = vec!["mkdirs", &parent.username, &html_dir];
        if !vs_run(&dir_args, None).await.0 {
            log_line(&mut log, "[setup] GAGAL: pembuatan direktori gagal.").await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, "[OK] Direktori dibuat.").await;

        let row = match laravel::model::create!(VirtualServer {
            domain: domain.clone(),
            username: parent.username.clone(),
            server_type: "subdomain".to_string(),
            parent_domain: Some(parent.domain.clone()),
            target_domain: None::<String>,
            pool_id,
            home: parent.home.clone(),
            html_dir,
            ip_address: parent.ip_address.clone(),
            features: features.join(" "),
            webserver,
            description: String::new(),
            php_version: parent.php_version.clone(),
            php_mode: "fpm".to_string(),
            fpm_mode: parent.fpm_mode.clone(),
            php_ini: parent.php_ini.clone(),
            php_log_enabled: parent.php_log_enabled,
            ssl_enabled: false,
            ssl_expiry: None::<String>,
            disabled: false,
        })
        .await
        {
            Ok(row) => row,
            Err(e) => {
                log_line(&mut log, &format!("[setup] GAGAL: simpan database gagal: {e}")).await;
                finish_op(log).await;
                return;
            }
        };

        log_line(
            &mut log,
            &format!("[OK] Record virtual server disimpan (ID {}).", row.id),
        )
        .await;

        if !write_all_files(&mut log, &row).await {
            log_line(&mut log, "[setup] GAGAL: penulisan konfigurasi gagal. Membersihkan…").await;
            cleanup_partial(&mut log, &row, false).await;
            finish_op(log).await;
            return;
        }
        log_line(
            &mut log,
            &format!("[setup] BERHASIL: Virtual server {domain} selesai dibuat."),
        )
        .await;
        log_line(&mut log, &format!("[setup] Selesai. Website: http://{domain}/")).await;
        finish_op(log).await;
    });
    true
}

pub async fn create_alias(target: &VirtualServer, domain: &str, mode: &str) -> bool {
    if !valid_domain(domain) {
        return false;
    }
    if find_row(domain).await.is_some() {
        return false;
    }

    let row = match laravel::model::create!(VirtualServer {
        domain: domain.to_string(),
        username: target.username.clone(),
        server_type: "alias".to_string(),
        parent_domain: None::<String>,
        target_domain: Some(target.domain.clone()),
        pool_id: target.pool_id.clone(),
        home: target.home.clone(),
        html_dir: target.html_dir.clone(),
        ip_address: target.ip_address.clone(),
        features: mode.to_string(),
        webserver: webserver_of(target),
        description: String::new(),
        php_version: target.php_version.clone(),
        php_mode: "fpm".to_string(),
        fpm_mode: target.fpm_mode.clone(),
        php_ini: String::new(),
        php_log_enabled: false,
        ssl_enabled: false,
        ssl_expiry: None::<String>,
        disabled: false,
    })
    .await
    {
        Ok(row) => row,
        Err(_) => return false,
    };

    // Tambahkan alias ke server_name vhost target.
    let content = managed_content(target).await;
    if content.is_empty() {
        let _ = row.delete().await;
        return false;
    }
    let updated = add_server_name(&content, domain);
    if !write_web_content(target, &updated).await {
        let _ = row.delete().await;
        return false;
    }

    if mode == "dns" {
        let alias_row = row.clone();
        let _ = write_zone_row(&alias_row).await;
    }
    true
}

fn add_server_name(content: &str, domain: &str) -> String {
    content
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("server_name ") {
                if rest.contains(domain) {
                    line.to_string()
                } else {
                    format!(
                        "{}server_name {} {};",
                        &line[..line.len() - trimmed.len()],
                        rest.trim_end_matches(';').trim(),
                        domain
                    )
                }
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn remove_server_name(content: &str, domain: &str) -> String {
    content
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("server_name ") {
                let names: Vec<&str> = rest
                    .trim_end_matches(';')
                    .split_whitespace()
                    .filter(|name| *name != domain)
                    .collect();
                format!(
                    "{}server_name {};",
                    &line[..line.len() - trimmed.len()],
                    names.join(" ")
                )
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

// ---------- clone / rename / ip / enable / delete ----------

pub fn clone_row(source: &VirtualServer, new_domain: &str, new_user: &str, password: &str, ip: &str) -> bool {
    if !valid_domain(new_domain) || !valid_user(new_user) {
        return false;
    }
    if !ip.is_empty() && !valid_ip(ip) {
        return false;
    }
    let source = source.clone();
    let new_domain = new_domain.to_string();
    let new_user = new_user.to_string();
    let password = password.to_string();
    let ip = if ip.is_empty() {
        source.ip_address.clone()
    } else {
        ip.to_string()
    };

    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("clone").await else {
            return;
        };
        log_line(
            &mut log,
            &format!(
                "[clone] Mengkloning {} menjadi {new_domain} (user {new_user})…",
                source.domain
            ),
        )
        .await;
        if find_row(&new_domain).await.is_some() || accounts::find_user(&new_user).is_some() {
            log_line(&mut log, "[clone] Domain atau user baru sudah ada. Dibatalkan.").await;
            finish_op(log).await;
            return;
        }

        let password = if password.is_empty() {
            let generated = crate::services::totp::generate_secret();
            log_line(
                &mut log,
                &format!("[clone] Password user baru (digenerate): {generated} — segera ganti via Ganti Password."),
            )
            .await;
            generated
        } else {
            password
        };

        log_line(
            &mut log,
            &format!("[clone] Membuat user sistem {new_user} (home /home/{new_user})…"),
        )
        .await;
        if !accounts::create_user(&new_user, &new_domain, "/usr/sbin/nologin", true, Some(&password)).await {
            log_line(&mut log, "[clone] GAGAL: pembuatan user gagal.").await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, &format!("[OK] User sistem {new_user} dibuat.")).await;

        let home = format!("/home/{new_user}");
        let html_dir = format!("{home}/public_html");
        let dirs = [
            html_dir.clone(),
            format!("{home}/logs"),
            format!("{home}/cgi-bin"),
            format!("{home}/etc"),
        ];
        let mut dir_args: Vec<&str> = vec!["mkdirs", &new_user];
        dir_args.extend(dirs.iter().map(|d| d.as_str()));
        log_line(&mut log, &format!("[clone] Membuat direktori: {}…", dirs.join(", "))).await;
        if !vs_run(&dir_args, None).await.0 {
            log_line(
                &mut log,
                "[clone] GAGAL: pembuatan direktori gagal. Membersihkan user yang baru dibuat…",
            )
            .await;
            let _ = accounts::delete_user(&new_user, true).await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, "[OK] Direktori dibuat.").await;

        log_line(
            &mut log,
            &format!("[clone] Menyalin isi website {} ke {html_dir}…", source.html_dir),
        )
        .await;
        let (copy_ok, copy_out) = vs_run(&["copy-home", &source.html_dir, &html_dir], None).await;
        if !copy_ok {
            log_line(
                &mut log,
                &format!(
                    "[clone] GAGAL: penyalinan isi website gagal: {}",
                    first_detail(&copy_out)
                ),
            )
            .await;
            let _ = accounts::delete_user(&new_user, true).await;
            finish_op(log).await;
            return;
        }
        log_line(&mut log, "[OK] Isi website berhasil disalin.").await;
        let row = match laravel::model::create!(VirtualServer {
            domain: new_domain.clone(),
            username: new_user.clone(),
            server_type: "top".to_string(),
            parent_domain: None::<String>,
            target_domain: None::<String>,
            pool_id: new_user.clone(),
            home: home.clone(),
            html_dir: html_dir.clone(),
            ip_address: ip.clone(),
            features: source.features.clone(),
            webserver: webserver_of(&source),
            description: source.description.clone(),
            php_version: source.php_version.clone(),
            php_mode: "fpm".to_string(),
            fpm_mode: source.fpm_mode.clone(),
            php_ini: source.php_ini.clone(),
            php_log_enabled: source.php_log_enabled,
            ssl_enabled: false,
            ssl_expiry: None::<String>,
            disabled: false,
        })
        .await
        {
            Ok(row) => row,
            Err(e) => {
                log_line(&mut log, &format!("[clone] GAGAL: simpan database gagal: {e}")).await;
                let _ = accounts::delete_user(&new_user, true).await;
                finish_op(log).await;
                return;
            }
        };

        log_line(
            &mut log,
            &format!("[OK] Record virtual server disimpan (ID {}).", row.id),
        )
        .await;

        if !write_all_files(&mut log, &row).await {
            log_line(&mut log, "[clone] GAGAL: penulisan konfigurasi gagal. Membersihkan…").await;
            cleanup_partial(&mut log, &row, true).await;
            finish_op(log).await;
            return;
        }
        log_line(
            &mut log,
            "[clone] Catatan: database dan sertifikat SSL tidak ikut disalin — buat sesudah ini bila perlu.",
        )
        .await;
        log_line(
            &mut log,
            &format!(
                "[clone] BERHASIL: Virtual server {new_domain} selesai dibuat dari clone {}.",
                source.domain
            ),
        )
        .await;
        log_line(&mut log, &format!("[clone] Selesai. Website: http://{new_domain}/")).await;
        finish_op(log).await;
    });
    true
}

pub async fn rename(row: &VirtualServer, new_domain: &str) -> bool {
    if !valid_domain(new_domain) || find_row(new_domain).await.is_some() {
        return false;
    }
    let old_domain = row.domain.clone();

    if row.server_type == "alias" {
        let Some(target_domain) = row.target_domain.clone() else {
            return false;
        };
        let Some(target_row) = find_row(&target_domain).await else {
            return false;
        };
        let content = managed_content(&target_row).await;
        if content.is_empty() {
            return false;
        }
        let updated = add_server_name(&remove_server_name(&content, &old_domain), new_domain);
        if !write_web_content(&target_row, &updated).await {
            return false;
        }
    } else {
        if has_feature(row, "web") {
            let content = managed_content(row).await;
            if content.is_empty() {
                return false;
            }
            let updated = content.replace(&old_domain, new_domain);
            let mut renamed = row.clone();
            renamed.domain = new_domain.to_string();
            if !write_web_content(&renamed, &updated).await {
                return false;
            }
            let _ = remove_web(row).await;
        }
        if has_feature(row, "dns") {
            let (zone_ok, zone) = vs_run(&["read-zone", &old_domain], None).await;
            if zone_ok {
                let updated = bump_serial(&zone.replace(&old_domain, new_domain));
                if vs_run(&["write-zone", new_domain], Some(&updated)).await.0 {
                    let _ = vs_run(&["remove-zone", &old_domain], None).await;
                }
            }
        }
        let _ = vs_run(
            &[
                "mv-path",
                &format!("/etc/ssl/rustmin/{old_domain}"),
                &format!("/etc/ssl/rustmin/{new_domain}"),
            ],
            None,
        )
        .await;
    }

    let mut row = row.clone();
    laravel::model::update!(row {
        domain: new_domain.to_string()
    })
    .await
    .is_ok()
}

pub async fn set_ip(row: &VirtualServer, ip: &str) -> bool {
    let new_ip = if ip == "default" {
        String::new()
    } else if valid_ip(ip) {
        ip.to_string()
    } else {
        return false;
    };

    let mut updated = row.clone();
    if has_feature(row, "dns") && row.server_type != "alias" {
        let (zone_ok, zone) = vs_run(&["read-zone", &row.domain], None).await;
        if zone_ok {
            let target_ip = if new_ip.is_empty() {
                primary_ipv4()
            } else {
                new_ip.clone()
            };
            let zoned = bump_serial(&replace_zone_a_values(&zone, &target_ip, &row.domain));
            if !vs_run(&["write-zone", &row.domain], Some(&zoned)).await.0 {
                return false;
            }
        }
    }
    if has_feature(row, "web") && row.server_type != "alias" {
        let content = managed_content(row).await;
        if !content.is_empty() {
            let updated_content = replace_listen_ip(&content, &new_ip);
            if !write_web_content(row, &updated_content).await {
                return false;
            }
        }
    }
    laravel::model::update!(updated { ip_address: new_ip }).await.is_ok()
}

fn replace_zone_a_values(zone: &str, ip: &str, domain: &str) -> String {
    zone.lines()
        .map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() >= 5 && tokens[2] == "IN" && tokens[3] == "A" {
                let name = tokens[0].trim_end_matches('.');
                if name == domain || name == "www" || name == format!("www.{domain}") {
                    let mut parts = tokens.clone();
                    parts[4] = ip;
                    return parts.join(" ");
                }
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn replace_listen_ip(content: &str, ip: &str) -> String {
    content
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("listen ") {
                let indent = &line[..line.len() - trimmed.len()];
                let value = rest.trim().trim_end_matches(';');
                let value = if ip.is_empty() {
                    // "<ip>:80" -> "80", "<ip>:443 ..." -> "443 ..."
                    match value.split_once(':') {
                        Some((_, tail)) => tail.to_string(),
                        None => value.to_string(),
                    }
                } else {
                    match value.split_once(':') {
                        Some((_, tail)) => format!("{ip}:{tail}"),
                        None => format!("{ip}:{value}"),
                    }
                };
                format!("{indent}listen {value};")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

pub async fn set_disabled(row: &VirtualServer, disabled: bool) -> bool {
    if row.server_type == "alias" {
        let Some(target_domain) = row.target_domain.clone() else {
            return false;
        };
        let Some(target_row) = find_row(&target_domain).await else {
            return false;
        };
        let content = managed_content(&target_row).await;
        if content.is_empty() {
            return false;
        }
        let updated = if disabled {
            remove_server_name(&content, &row.domain)
        } else {
            add_server_name(&content, &row.domain)
        };
        if !write_web_content(&target_row, &updated).await {
            return false;
        }
    } else if has_feature(row, "web") {
        let state = if disabled { "disable" } else { "enable" };
        let cmd = match webserver_of(row).as_str() {
            "caddy" => "toggle-caddy",
            "apache" => "toggle-apache",
            _ => "toggle-nginx",
        };
        if !vs_run(&[cmd, &row.domain, state], None).await.0 {
            return false;
        }
    }

    let mut row = row.clone();
    laravel::model::update!(row { disabled: disabled }).await.is_ok()
}

pub fn delete_row(row: &VirtualServer) -> bool {
    let row = row.clone();
    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("delete").await else {
            return;
        };
        let mut failures: Vec<String> = Vec::new();
        log_line(&mut log, &format!("[delete] Menghapus virtual server {}…", row.domain)).await;
        log_line(
            &mut log,
            &format!(
                "[delete] Tipe: {} | User: {} | Home: {} | Web server: {} | Fitur: {}",
                row.server_type,
                row.username,
                row.home,
                webserver_of(&row),
                if row.features.is_empty() {
                    "(tidak ada)".to_string()
                } else {
                    row.features.clone()
                }
            ),
        )
        .await;

        match row.server_type.as_str() {
            "alias" => {
                if let Some(target) = &row.target_domain {
                    log_line(
                        &mut log,
                        &format!(
                            "[delete] Mencabut alias {} dari konfigurasi target {target}…",
                            row.domain
                        ),
                    )
                    .await;
                    if let Some(target_row) = find_row(target).await {
                        let content = managed_content(&target_row).await;
                        if content.is_empty() {
                            log_line(
                                &mut log,
                                &format!(
                                    "[GAGAL] Konfigurasi target {target} kosong — alias tidak dapat dicabut darinya."
                                ),
                            )
                            .await;
                            failures.push("cabut alias dari konfigurasi target".to_string());
                        } else {
                            let updated = remove_server_name(&content, &row.domain);
                            let ok = write_web_content(&target_row, &updated).await;
                            log_result(
                                &mut log,
                                ok,
                                &format!("Alias {} dicabut dari konfigurasi {target}.", row.domain),
                                "Gagal mencabut alias dari konfigurasi target",
                                "",
                            )
                            .await;
                            if !ok {
                                failures.push("cabut alias dari konfigurasi target".to_string());
                            }
                        }
                    } else {
                        log_line(
                            &mut log,
                            &format!("[GAGAL] Server target {target} tidak ditemukan di RustMin — alias tidak dapat dicabut dari konfigurasinya."),
                        )
                        .await;
                        failures.push("cabut alias dari konfigurasi target".to_string());
                    }
                } else {
                    log_line(
                        &mut log,
                        "[INFO] Alias tidak memiliki target — melewati pencabutan dari konfigurasi target.",
                    )
                    .await;
                }
                if has_feature(&row, "dns") {
                    log_line(&mut log, &format!("[delete] Menghapus zone BIND {}…", row.domain)).await;
                    let (ok, out) = vs_run(&["remove-zone", &row.domain], None).await;
                    log_result(
                        &mut log,
                        ok,
                        &format!("Zone BIND {} dihapus.", row.domain),
                        "Penghapusan zone BIND gagal",
                        &out,
                    )
                    .await;
                    if !ok {
                        failures.push("hapus zone BIND".to_string());
                    }
                }
            }
            "subdomain" | "subserver" => {
                log_line(
                    &mut log,
                    &format!(
                        "[delete] Menghapus konfigurasi web server {} {}…",
                        webserver_of(&row),
                        row.domain
                    ),
                )
                .await;
                let ok = remove_web(&row).await;
                log_result(
                    &mut log,
                    ok,
                    "Konfigurasi web server dihapus.",
                    "Penghapusan konfigurasi web server gagal",
                    "",
                )
                .await;
                if !ok {
                    failures.push("hapus konfigurasi web server".to_string());
                }
                if has_feature(&row, "web") {
                    log_line(&mut log, &format!("[delete] Menghapus pool PHP-FPM {}…", row.pool_id)).await;
                    let (ok, out) = vs_run(&["remove-pool", &row.pool_id, &row.php_version], None).await;
                    log_result(
                        &mut log,
                        ok,
                        &format!("Pool PHP-FPM {} dihapus.", row.pool_id),
                        "Penghapusan pool PHP-FPM gagal",
                        &out,
                    )
                    .await;
                    if !ok {
                        failures.push("hapus pool PHP-FPM".to_string());
                    }
                }
                if has_feature(&row, "dns") {
                    log_line(&mut log, &format!("[delete] Menghapus zone BIND {}…", row.domain)).await;
                    let (ok, out) = vs_run(&["remove-zone", &row.domain], None).await;
                    log_result(
                        &mut log,
                        ok,
                        &format!("Zone BIND {} dihapus.", row.domain),
                        "Penghapusan zone BIND gagal",
                        &out,
                    )
                    .await;
                    if !ok {
                        failures.push("hapus zone BIND".to_string());
                    }
                }
                let path = if row.server_type == "subdomain" {
                    &row.html_dir
                } else {
                    &row.home
                };
                log_line(&mut log, &format!("[delete] Menghapus direktori {path}…")).await;
                let (ok, out) = vs_run(&["remove-path", path], None).await;
                log_result(
                    &mut log,
                    ok,
                    &format!("Direktori {path} dihapus."),
                    "Penghapusan direktori gagal",
                    &out,
                )
                .await;
                if !ok {
                    failures.push("hapus direktori".to_string());
                }
            }
            _ => {
                failures.extend(cleanup_partial(&mut log, &row, true).await);
            }
        }

        log_line(
            &mut log,
            &format!("[delete] Menghapus sertifikat SSL /etc/ssl/rustmin/{}…", row.domain),
        )
        .await;
        let (ok, out) = vs_run(&["ssl-remove", &row.domain], None).await;
        log_result(
            &mut log,
            ok,
            "Sertifikat SSL dihapus.",
            "Penghapusan sertifikat SSL gagal",
            &out,
        )
        .await;
        if !ok {
            failures.push("hapus sertifikat SSL".to_string());
        }

        if row.server_type == "top" {
            log_line(
                &mut log,
                "[delete] Record database sudah dihapus pada tahap cleanup di atas.",
            )
            .await;
        } else {
            let deleted = row.clone().delete().await;
            let ok = deleted.is_ok();
            log_result(
                &mut log,
                ok,
                "Record database virtual_servers dihapus.",
                "Penghapusan record database gagal",
                "",
            )
            .await;
            if !ok {
                failures.push("hapus record database".to_string());
            }
        }

        if failures.is_empty() {
            log_line(
                &mut log,
                &format!("[delete] BERHASIL: Virtual server {} telah dihapus.", row.domain),
            )
            .await;
        } else {
            log_line(
                &mut log,
                &format!(
                    "[delete] SELESAI DENGAN PERINGATAN: tahap yang gagal: {} — periksa rincian di atas.",
                    failures.join(", ")
                ),
            )
            .await;
        }
        finish_op(log).await;
    });
    true
}

// ---------- migrasi dari Virtualmin (adopt existing) ----------

fn migration_server_type(raw: &str) -> &'static str {
    let raw = raw.to_lowercase();
    if raw.contains("alias") {
        "alias"
    } else if raw.contains("subdomain") {
        "subdomain"
    } else if raw.contains("sub-server") || raw.contains("subserver") {
        "subserver"
    } else {
        "top"
    }
}

fn strip_shared_ip(raw: &str) -> String {
    let value = raw.trim();
    if value.to_lowercase().ends_with("(shared)") {
        return String::new();
    }
    if value.eq_ignore_ascii_case("shared") {
        String::new()
    } else {
        value.to_string()
    }
}

fn available_php_versions() -> Vec<String> {
    let mut versions: Vec<String> = std::fs::read_dir("/etc/php")
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().join("fpm").is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions
}

fn resolve_php_version(raw: &str, available: &[String]) -> Option<String> {
    let raw = raw.trim().to_lowercase();
    if raw.is_empty() || raw == "(none)" || raw == "none" {
        return None;
    }
    if available.iter().any(|version| version == &raw) {
        return Some(raw);
    }
    let mut token = String::new();
    let mut seen_digit = false;
    for c in raw.chars() {
        if c.is_ascii_digit() {
            seen_digit = true;
            token.push(c);
        } else if seen_digit && c == '.' {
            token.push(c);
        } else if seen_digit {
            break;
        }
    }
    available.iter().find(|version| *version == &token).cloned()
}

fn insert_before_final_close(content: &str, insertion: &str) -> String {
    if let Some(idx) = content.rfind("\n}") {
        let mut out = String::with_capacity(content.len() + insertion.len());
        out.push_str(&content[..idx + 1]);
        out.push_str(insertion);
        out.push_str(&content[idx + 1..]);
        out
    } else {
        format!("{content}{insertion}")
    }
}

fn ensure_php_socket(rendered: &str, webserver: &str, php_socket: &str) -> String {
    match webserver {
        "apache" => {
            if rendered.contains("proxy:unix:") {
                let mut out = String::new();
                let mut rest = rendered;
                while let Some(idx) = rest.find("proxy:unix:") {
                    let (head, tail) = rest.split_at(idx);
                    out.push_str(head);
                    out.push_str("proxy:unix:");
                    out.push_str(php_socket);
                    match tail.find('|') {
                        Some(pipe) => rest = &tail[pipe..],
                        None => {
                            rest = "";
                            break;
                        }
                    }
                }
                out.push_str(rest);
                out
            } else {
                let block = format!(
                    "    <FilesMatch \\.php$>\n        SetHandler \"proxy:unix:{php_socket}|fcgi://localhost\"\n    </FilesMatch>\n"
                );
                rendered.replace("</VirtualHost>", &format!("{block}</VirtualHost>"))
            }
        }
        "caddy" => {
            if rendered.contains("php_fastcgi") {
                rendered
                    .lines()
                    .map(|line| {
                        let trimmed = line.trim_start();
                        if trimmed.starts_with("php_fastcgi") {
                            let indent = &line[..line.len() - trimmed.len()];
                            format!("{indent}php_fastcgi unix/{php_socket}")
                        } else {
                            line.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                    + "\n"
            } else if rendered.contains("file_server") {
                rendered.replacen(
                    "file_server",
                    &format!("php_fastcgi unix/{php_socket}\n\tfile_server"),
                    1,
                )
            } else {
                insert_before_final_close(rendered, &format!("\tphp_fastcgi unix/{php_socket}\n"))
            }
        }
        _ => {
            if rendered.contains("fastcgi_pass") {
                rendered
                    .lines()
                    .map(|line| {
                        if let Some(idx) = line.find("fastcgi_pass ") {
                            let (head, tail) = line.split_at(idx + "fastcgi_pass ".len());
                            let rest = tail.find(';').map(|semi| &tail[semi..]).unwrap_or_default();
                            format!("{head}unix:{php_socket}{rest}")
                        } else {
                            line.to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
                    + "\n"
            } else {
                let block = format!(
                    "\tlocation ~ \\.php(/|$) {{\n\t\ttry_files $uri =404;\n\t\tfastcgi_pass unix:{php_socket};\n\t\tinclude fastcgi_params;\n\t\tfastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n\t}}\n"
                );
                insert_before_final_close(rendered, &block)
            }
        }
    }
}

async fn read_helper_file(path: &str) -> Option<String> {
    let (ok, out) = vs_run(&["cat-file", path], None).await;
    if ok && !out.trim().is_empty() { Some(out) } else { None }
}

struct MigrationPlan {
    server_type: String,
    parent_domain: Option<String>,
    pool_id: String,
    home: String,
    html_dir: String,
    ip_address: String,
    features: Vec<String>,
    php_version: Option<String>,
    php_raw: String,
    source_format: Option<String>,
    source_path: String,
    source_content: Option<String>,
    rendered: Option<String>,
    cert: Option<String>,
    cert_key: Option<String>,
    cert_chain: String,
    cert_source_dir: String,
    zone_exists: bool,
    warnings: Vec<String>,
    blockers: Vec<String>,
}

impl MigrationPlan {
    fn target_path_desc(&self, target: &str) -> String {
        match target {
            "caddy" => "/etc/caddy/Caddyfile (section rustmin)".to_string(),
            "apache" => "/etc/apache2/sites-available/<domain>.conf (+ symlink sites-enabled)".to_string(),
            _ => "/etc/nginx/sites-available/<domain>.conf (+ symlink sites-enabled)".to_string(),
        }
    }
}

fn render_migration_content(
    source_format: &str,
    target: &str,
    content: &str,
    cert_id: &str,
    domain: &str,
    cert_present: bool,
    php_socket: Option<&str>,
) -> Result<String, String> {
    let mut rendered = if source_format == target {
        content.to_string()
    } else {
        webserver_convert::convert(source_format, target, content)?
    };
    if cert_present && !cert_id.is_empty() {
        rendered = rendered.replace(
            &format!("/etc/ssl/virtualmin/{cert_id}/"),
            &format!("/etc/ssl/rustmin/{domain}/"),
        );
    }
    if let Some(socket) = php_socket {
        rendered = ensure_php_socket(&rendered, target, socket);
    }
    Ok(rendered)
}

async fn build_migration_plan(info: &VsInfo, target: &str) -> MigrationPlan {
    let server_type = migration_server_type(&info.server_type).to_string();
    let mut warnings: Vec<String> = Vec::new();
    let mut blockers: Vec<String> = Vec::new();

    let features: Vec<String> = info
        .features
        .iter()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| valid_feature(f))
        .collect();
    let dropped: Vec<String> = info
        .features
        .iter()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| !valid_feature(f))
        .collect();
    if !dropped.is_empty() {
        warnings.push(format!(
            "Fitur Virtualmin yang tidak dikenal RustMin dilewati: {}.",
            dropped.join(", ")
        ));
    }

    let ip_address = strip_shared_ip(&info.ip_address);
    let available = available_php_versions();
    let php_raw = info.php_version.trim().to_string();
    let php_version = resolve_php_version(&php_raw, &available);
    if php_raw.is_empty() || php_raw.eq_ignore_ascii_case("(none)") || php_raw.eq_ignore_ascii_case("none") {
        warnings.push("PHP terdeteksi kosong/(none) pada Virtualmin — tidak dibuat pool PHP-FPM native; handler PHP dari config lama (bila ada) dipertahankan apa adanya.".to_string());
    } else if php_version.is_none() {
        warnings.push(format!(
            "Versi PHP '{php_raw}' tidak ditemukan di /etc/php — migrasi tanpa pool native; periksa manual."
        ));
    } else if !info.php_mode.to_lowercase().contains("fpm") && !info.php_mode.trim().is_empty() {
        warnings.push(format!(
            "Mode PHP Virtualmin '{}' akan diganti FPM native (PHP {}).",
            info.php_mode,
            php_version.clone().unwrap_or_default()
        ));
    }

    let parent_domain = if server_type == "subserver" || server_type == "subdomain" {
        let domains = crate::services::virtualmin::domains().await;
        let parent = domains
            .names
            .iter()
            .filter(|name| **name != info.domain && info.domain.ends_with(&format!(".{name}")))
            .max_by_key(|name| name.len())
            .cloned();
        if parent.is_none() {
            warnings.push("Parent domain tidak terdeteksi otomatis — record dibuat tanpa parent.".to_string());
        }
        parent
    } else {
        None
    };
    if server_type == "alias" {
        blockers.push(
            "Tipe alias: target tidak terdeteksi dari data Virtualmin — migrasi alias belum didukung pada tahap ini."
                .to_string(),
        );
    }

    let pool_base = match &parent_domain {
        Some(parent) => find_row(parent)
            .await
            .map(|row| row.pool_id)
            .unwrap_or_else(|| info.username.clone()),
        None => info.username.clone(),
    };
    let pool_id = if server_type == "subserver" || server_type == "subdomain" {
        format!("{pool_base}-{}", first_label(&info.domain))
    } else {
        pool_base
    };

    let home = if info.home.trim().is_empty() {
        format!("/home/{}", info.username)
    } else {
        info.home.clone()
    };
    let html_dir = if info.html_dir.trim().is_empty() {
        format!("{home}/public_html")
    } else {
        info.html_dir.clone()
    };

    // Sertifikat dari direktori Virtualmin domain ini.
    let cert_id = info.id.trim().to_string();
    let cert_source_dir = if cert_id.is_empty() {
        String::new()
    } else {
        format!("/etc/ssl/virtualmin/{cert_id}")
    };
    let mut cert: Option<String> = None;
    let mut cert_key: Option<String> = None;
    let mut cert_chain = String::new();
    if cert_id.is_empty() {
        if !info.ssl_expiry.trim().is_empty() {
            warnings.push("ID Virtualmin kosong — sertifikat tidak dapat dicari/dicopy.".to_string());
        }
    } else {
        cert = read_helper_file(&format!("{cert_source_dir}/ssl.cert")).await;
        cert_key = read_helper_file(&format!("{cert_source_dir}/ssl.key")).await;
        for candidate in ["ssl.ca", "ssl.chain", "chain.pem", "ca.pem"] {
            if let Some(chain) = read_helper_file(&format!("{cert_source_dir}/{candidate}")).await {
                cert_chain = chain;
                break;
            }
        }
        if cert.is_some() && cert_key.is_some() {
            // lengkap
        } else if cert.is_some() || cert_key.is_some() {
            warnings.push(
                "Pasangan sertifikat/kunci Virtualmin tidak lengkap — tidak dicopy; ssl_enabled tetap false."
                    .to_string(),
            );
            cert = None;
            cert_key = None;
            cert_chain.clear();
        } else if !info.ssl_expiry.trim().is_empty() {
            warnings.push(
                "Info SSL ada tetapi file sertifikat Virtualmin tidak ditemukan/tidak terbaca — tidak dicopy."
                    .to_string(),
            );
        }
    }
    let cert_present = cert.is_some() && cert_key.is_some();

    // Config web sumber yang sudah ada.
    let nginx_path = format!("/etc/nginx/sites-available/{}.conf", info.domain);
    let apache_path = format!("/etc/apache2/sites-available/{}.conf", info.domain);
    let nginx_exists = std::path::Path::new(&nginx_path).exists();
    let apache_exists = std::path::Path::new(&apache_path).exists();
    let chosen: Option<(String, String, String)> = if target == "apache" && apache_exists {
        let content = crate::services::server_modules::read_config(&apache_path).await;
        Some(("apache".to_string(), apache_path.clone(), content))
    } else if nginx_exists {
        let content = crate::services::virtual_servers::nginx_content(&info.domain).await;
        Some(("nginx".to_string(), nginx_path.clone(), content))
    } else if apache_exists {
        let content = crate::services::server_modules::read_config(&apache_path).await;
        Some(("apache".to_string(), apache_path.clone(), content))
    } else {
        None
    };
    let (source_format, source_path, source_content) = match chosen {
        Some((format, path, content)) => {
            if content.trim().is_empty() {
                warnings.push(format!("File config sumber {path} ada tetapi kosong/tidak terbaca — saat eksekusi akan dibuat dari template native."));
                (Some(format), path, None)
            } else {
                (Some(format), path, Some(content))
            }
        }
        None => (None, String::new(), None),
    };

    let rendered = match &source_content {
        Some(content) => {
            let source_format = source_format.clone().unwrap_or_default();
            let php_socket = php_version.as_ref().map(|version| socket_path(version, &pool_id));
            match render_migration_content(
                &source_format,
                target,
                content,
                &cert_id,
                &info.domain,
                cert_present,
                php_socket.as_deref(),
            ) {
                Ok(converted) => Some(converted),
                Err(e) => {
                    blockers.push(format!("Konversi config {source_format} -> {target} gagal: {e}"));
                    None
                }
            }
        }
        None => None,
    };

    let zone_exists = read_helper_file(&format!("/var/lib/bind/{}.hosts", info.domain))
        .await
        .is_some()
        || std::path::Path::new(&format!("/var/lib/bind/{}.hosts", info.domain)).exists();
    if !zone_exists && features.iter().any(|f| f == "dns") {
        warnings.push("File zone BIND belum ada — saat eksekusi akan dibuat baru dari template native (record Virtualmin perlu diperiksa manual bila ada).".to_string());
    }

    MigrationPlan {
        server_type,
        parent_domain,
        pool_id,
        home,
        html_dir,
        ip_address,
        features,
        php_version,
        php_raw,
        source_format,
        source_path,
        source_content,
        rendered,
        cert,
        cert_key,
        cert_chain,
        cert_source_dir,
        zone_exists,
        warnings,
        blockers,
    }
}

fn verify_migrated_target(row: &VirtualServer, target: &str) -> bool {
    match target {
        "caddy" => std::fs::read_to_string("/etc/caddy/Caddyfile")
            .map(|content| content.contains(&format!("# BEGIN rustmin:{}", row.domain)))
            .unwrap_or(false),
        "apache" => std::path::Path::new(&format!("/etc/apache2/sites-available/{}.conf", row.domain)).exists(),
        _ => std::path::Path::new(&format!("/etc/nginx/sites-available/{}.conf", row.domain)).exists(),
    }
}

async fn rollback_migration(
    log: &mut OpLog,
    row: &VirtualServer,
    plan: &MigrationPlan,
    pool_created: bool,
    cert_copied: bool,
) {
    log_line(
        log,
        "[rollback] Mengembalikan konfigurasi lama dan menghapus record native…",
    )
    .await;
    let ok = remove_web(row).await;
    log_result(
        log,
        ok,
        "Konfigurasi hasil migrasi dihapus.",
        "rollback konfigurasi hasil migrasi gagal",
        "",
    )
    .await;
    if let (Some(source_format), Some(content)) = (&plan.source_format, &plan.source_content) {
        let cmd = web_write_cmd(source_format);
        let (ok, out) = vs_run(&[cmd, &row.domain], Some(content)).await;
        log_result(
            log,
            ok,
            &format!("Konfigurasi lama ({source_format}) dipulihkan ke {}.", plan.source_path),
            "rollback pemulihan konfigurasi lama gagal",
            &out,
        )
        .await;
    }
    if pool_created {
        let (ok, out) = vs_run(&["remove-pool", &row.pool_id, &row.php_version], None).await;
        log_result(
            log,
            ok,
            "Pool PHP-FPM hasil migrasi dihapus.",
            "rollback pool PHP-FPM gagal",
            &out,
        )
        .await;
    }
    if cert_copied {
        let (ok, out) = vs_run(&["ssl-remove", &row.domain], None).await;
        log_result(
            log,
            ok,
            "Sertifikat hasil migrasi dihapus.",
            "rollback sertifikat gagal",
            &out,
        )
        .await;
    }
    let deleted = row.clone().delete().await;
    log_result(
        log,
        deleted.is_ok(),
        "Record native hasil migrasi dihapus.",
        "rollback record database gagal",
        "",
    )
    .await;
}

pub fn migrate_existing(info: &VsInfo, requested: &str, dry_run: bool) -> bool {
    let info = info.clone();
    let requested = requested.to_string();
    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("migrate").await else {
            return;
        };
        let domain = info.domain.clone();
        log_line(
            &mut log,
            &format!(
                "[migrate] Migrasi virtual server {domain} (Virtualmin ID {}) ke RustMin native…",
                if info.id.trim().is_empty() { "-" } else { &info.id }
            ),
        )
        .await;
        log_line(
            &mut log,
            &format!(
                "[migrate] User: {} | Tipe Virtualmin: {} | Fitur: {}",
                info.username,
                info.server_type,
                info.features.join(", ")
            ),
        )
        .await;

        let statuses = webserver_statuses();
        let Some(target) = resolve_webserver(&requested, &statuses) else {
            log_line(&mut log, "[GAGAL] Tidak ada web server terpasang/aktif yang dapat dipilih (nginx/caddy/apache). Migrasi dibatalkan.").await;
            finish_op(log).await;
            return;
        };
        let target_status = statuses.iter().find(|status| status.id == target);
        let target_active = target_status.is_some_and(|status| status.active);
        if requested.trim().is_empty() {
            log_line(
                &mut log,
                &format!(
                    "[OK] Web server target terdeteksi otomatis: {target}{}.",
                    if target_active {
                        " (aktif)"
                    } else {
                        " (terpasang, tidak aktif)"
                    }
                ),
            )
            .await;
        } else {
            log_line(
                &mut log,
                &format!(
                    "[OK] Web server target dipilih manual: {target}{}.",
                    if target_active {
                        " (aktif)"
                    } else {
                        " (terpasang, tidak aktif — konfigurasi ditulis, service tidak dinyalakan otomatis)"
                    }
                ),
            )
            .await;
        }

        if find_row(&domain).await.is_some() {
            log_line(
                &mut log,
                "[INFO] Domain sudah terdaftar sebagai virtual server native RustMin — tidak ada yang dimigrasi.",
            )
            .await;
            finish_op(log).await;
            return;
        }
        if accounts::find_user(&info.username).is_none() {
            log_line(
                &mut log,
                &format!(
                    "[GAGAL] User sistem {} tidak ditemukan — migrasi dibatalkan.",
                    info.username
                ),
            )
            .await;
            finish_op(log).await;
            return;
        }

        let plan = build_migration_plan(&info, &target).await;

        log_line(&mut log, "[migrate] Rencana migrasi:").await;
        log_line(
            &mut log,
            &format!(
                "[OK] User sistem {} dan direktori {} dipertahankan apa adanya.",
                info.username, plan.home
            ),
        )
        .await;
        log_line(
            &mut log,
            &format!(
                "[OK] IP: {} | Tipe native: {} | Pool: {}",
                if plan.ip_address.is_empty() {
                    "shared".to_string()
                } else {
                    plan.ip_address.clone()
                },
                plan.server_type,
                plan.pool_id
            ),
        )
        .await;
        match &plan.source_format {
            Some(source_format) if plan.source_content.is_some() => {
                log_line(
                    &mut log,
                    &format!(
                        "[web] Sumber: {source_format} {} -> target {target} {}.",
                        plan.source_path,
                        plan.target_path_desc(&target)
                    ),
                )
                .await;
            }
            _ => {
                log_line(
                    &mut log,
                    "[INFO] Config web lama tidak ditemukan — saat eksekusi akan dibuat dari template native baru.",
                )
                .await;
            }
        }
        if let Some(rendered) = &plan.rendered {
            log_line(
                &mut log,
                &format!(
                    "[OK] Konversi config berhasil ({} baris hasil).",
                    rendered.lines().count()
                ),
            )
            .await;
        }
        match &plan.php_version {
            Some(version) => {
                log_line(
                    &mut log,
                    &format!(
                        "[php] Pool PHP-FPM native baru: {} (PHP {version}, socket {}).",
                        plan.pool_id,
                        socket_path(version, &plan.pool_id)
                    ),
                )
                .await;
            }
            None => {
                log_line(
                    &mut log,
                    &format!("[INFO] Tanpa pool PHP-FPM native (PHP Virtualmin: '{}').", plan.php_raw),
                )
                .await;
            }
        }
        if plan.cert.is_some() && plan.cert_key.is_some() {
            log_line(
                &mut log,
                &format!(
                    "[ssl] Sertifikat akan dicopy dari {} ke /etc/ssl/rustmin/{domain}/ (ssl.cert + ssl.key{}).",
                    plan.cert_source_dir,
                    if plan.cert_chain.is_empty() { "" } else { " + chain" }
                ),
            )
            .await;
        } else {
            log_line(
                &mut log,
                "[INFO] Tidak ada sertifikat yang dicopy (ssl_enabled tetap false).",
            )
            .await;
        }
        if plan.zone_exists {
            log_line(
                &mut log,
                &format!("[dns] Zone BIND /var/lib/bind/{domain}.hosts dipertahankan apa adanya."),
            )
            .await;
        } else if plan.features.iter().any(|f| f == "dns") {
            log_line(
                &mut log,
                "[dns] Zone belum ada — saat eksekusi akan dibuat baru dari template native.",
            )
            .await;
        }
        log_line(
            &mut log,
            "[db] Database MariaDB/PostgreSQL dan mailbox yang sudah ada tidak disentuh.",
        )
        .await;
        for warning in &plan.warnings {
            log_line(&mut log, &format!("[catatan] {warning}")).await;
        }
        for blocker in &plan.blockers {
            log_line(&mut log, &format!("[GAGAL] {blocker}")).await;
        }
        if !plan.blockers.is_empty() {
            log_line(
                &mut log,
                "[migrate] GAGAL: migrasi dibatalkan karena penghambat di atas. Tidak ada perubahan yang ditulis.",
            )
            .await;
            finish_op(log).await;
            return;
        }
        if dry_run {
            log_line(&mut log, "[migrate] DRY-RUN selesai — tidak ada perubahan yang ditulis (database, konfigurasi, sertifikat, dan pool tidak diubah).").await;
            finish_op(log).await;
            return;
        }

        log_line(
            &mut log,
            &format!("[migrate] Mulai eksekusi migrasi {domain} ke RustMin native (web server {target})…"),
        )
        .await;
        let row = match laravel::model::create!(VirtualServer {
            domain: domain.clone(),
            username: info.username.clone(),
            server_type: plan.server_type.clone(),
            parent_domain: plan.parent_domain.clone(),
            target_domain: None::<String>,
            pool_id: plan.pool_id.clone(),
            home: plan.home.clone(),
            html_dir: plan.html_dir.clone(),
            ip_address: plan.ip_address.clone(),
            features: plan.features.join(" "),
            webserver: target.clone(),
            description: String::new(),
            php_version: plan.php_version.clone().unwrap_or_default(),
            php_mode: "fpm".to_string(),
            fpm_mode: "dynamic".to_string(),
            php_ini: String::new(),
            php_log_enabled: false,
            ssl_enabled: false,
            ssl_expiry: None::<String>,
            disabled: info.disabled,
        })
        .await
        {
            Ok(row) => row,
            Err(e) => {
                log_line(&mut log, &format!("[GAGAL] Pembuatan record database gagal: {e}")).await;
                finish_op(log).await;
                return;
            }
        };
        log_line(
            &mut log,
            &format!("[OK] Record virtual server native disimpan (ID {}).", row.id),
        )
        .await;

        let mut cert_copied = false;
        if let (Some(cert), Some(key)) = (&plan.cert, &plan.cert_key) {
            log_line(
                &mut log,
                &format!("[ssl] Menyalin sertifikat ke /etc/ssl/rustmin/{domain}/…"),
            )
            .await;
            cert_copied = ssl_write_files(&row, cert, key, &plan.cert_chain).await;
            log_result(
                &mut log,
                cert_copied,
                "Sertifikat dan kunci tersalin.",
                "Penyalinan sertifikat gagal",
                "",
            )
            .await;
            if !cert_copied {
                rollback_migration(&mut log, &row, &plan, false, false).await;
                finish_op(log).await;
                return;
            }
        }

        let rendered_final = match &plan.rendered {
            Some(rendered) => rendered.clone(),
            None => {
                let mut template_row = row.clone();
                template_row.ssl_enabled = cert_copied;
                match render_web_content(&target, &template_row.ip_address, &vhost_template(&template_row)) {
                    Ok(rendered) => rendered,
                    Err(e) => {
                        log_line(
                            &mut log,
                            &format!("[GAGAL] Render template konfigurasi {target} gagal: {e}"),
                        )
                        .await;
                        rollback_migration(&mut log, &row, &plan, false, cert_copied).await;
                        finish_op(log).await;
                        return;
                    }
                }
            }
        };
        log_line(
            &mut log,
            &format!(
                "[web] Menulis konfigurasi {target} ke {}…",
                plan.target_path_desc(&target)
            ),
        )
        .await;
        let (ok, out) = write_web_rendered(&row, &rendered_final).await;
        log_result(
            &mut log,
            ok,
            &format!("Konfigurasi {target} untuk {domain} ditulis dan lolos validasi."),
            &format!("Konfigurasi {target} gagal ditulis/divalidasi"),
            &out,
        )
        .await;
        if !ok {
            rollback_migration(&mut log, &row, &plan, false, cert_copied).await;
            finish_op(log).await;
            return;
        }
        match target_status {
            Some(status) if status.active => {
                log_line(
                    &mut log,
                    &format!(
                        "[OK] Layanan {} aktif — konfigurasi dimuat ulang otomatis.",
                        status.unit
                    ),
                )
                .await;
            }
            Some(status) => {
                log_line(
                    &mut log,
                    &format!(
                        "[INFO] Layanan {} tidak aktif — konfigurasi hanya ditulis dan tidak dinyalakan otomatis.",
                        status.unit
                    ),
                )
                .await;
            }
            None => {}
        }

        let mut pool_created = false;
        if let Some(version) = &plan.php_version {
            log_line(
                &mut log,
                &format!("[php] Menulis pool PHP-FPM {} (PHP {version})…", plan.pool_id),
            )
            .await;
            let (ok, out) = vs_run(
                &["write-pool", &row.pool_id, &row.php_version],
                Some(&pool_template(&row)),
            )
            .await;
            log_result(
                &mut log,
                ok,
                &format!("Pool PHP-FPM {} ditulis dan lolos validasi php-fpm -t.", plan.pool_id),
                "Pool PHP-FPM gagal ditulis/divalidasi",
                &out,
            )
            .await;
            if !ok {
                rollback_migration(&mut log, &row, &plan, false, cert_copied).await;
                finish_op(log).await;
                return;
            }
            pool_created = true;
        }

        if !plan.zone_exists && has_feature(&row, "dns") {
            log_line(&mut log, &format!("[dns] Membuat zone BIND baru untuk {domain}…")).await;
            let ok = write_zone_row(&row).await;
            log_result(
                &mut log,
                ok,
                &format!("Zone BIND {domain} dibuat."),
                "Pembuatan zone BIND gagal",
                "",
            )
            .await;
            if !ok {
                rollback_migration(&mut log, &row, &plan, pool_created, cert_copied).await;
                finish_op(log).await;
                return;
            }
        }

        if cert_copied {
            let expiry = cert_expiry(&domain).await;
            let mut updated = row.clone();
            updated.ssl_enabled = true;
            updated.ssl_expiry = if expiry.is_empty() { None } else { Some(expiry) };
            let upd = laravel::model::update!(updated {
                ssl_enabled: true,
                ssl_expiry: updated.ssl_expiry.clone()
            })
            .await;
            log_result(
                &mut log,
                upd.is_ok(),
                "Flag SSL aktif pada record native.",
                "Update flag SSL gagal",
                "",
            )
            .await;
            if upd.is_err() {
                rollback_migration(&mut log, &row, &plan, pool_created, cert_copied).await;
                finish_op(log).await;
                return;
            }
        }

        if info.disabled {
            let toggle_cmd = match target.as_str() {
                "caddy" => "toggle-caddy",
                "apache" => "toggle-apache",
                _ => "toggle-nginx",
            };
            log_line(
                &mut log,
                "[migrate] Domain berstatus disabled di Virtualmin — menonaktifkan konfigurasi web hasil migrasi…",
            )
            .await;
            let (ok, out) = vs_run(&[toggle_cmd, &domain, "disable"], None).await;
            log_result(
                &mut log,
                ok,
                "Konfigurasi web dinonaktifkan sesuai status Virtualmin.",
                "Penonaktifan konfigurasi web gagal",
                &out,
            )
            .await;
            if !ok {
                rollback_migration(&mut log, &row, &plan, pool_created, cert_copied).await;
                finish_op(log).await;
                return;
            }
        }

        let verified = verify_migrated_target(&row, &target);
        log_result(
            &mut log,
            verified,
            &format!("Verifikasi file konfigurasi {target} untuk {domain} ada dan benar."),
            "Verifikasi file konfigurasi gagal",
            "",
        )
        .await;
        if !verified {
            rollback_migration(&mut log, &row, &plan, pool_created, cert_copied).await;
            finish_op(log).await;
            return;
        }

        log_line(
            &mut log,
            &format!(
                "[migrate] BERHASIL: Virtual server {domain} telah dimigrasi ke RustMin native (web server {target})."
            ),
        )
        .await;
        log_line(
            &mut log,
            "[migrate] Selesai. Data Virtualmin tidak dihapus; domain kini dikelola RustMin. Database, mailbox, dan konten tidak diubah.",
        )
        .await;
        finish_op(log).await;
    });
    true
}

// ---------- sertifikat SSL native ----------

async fn cert_expiry(domain: &str) -> String {
    let cert = format!("/etc/ssl/rustmin/{domain}/ssl.cert");
    let output = Command::new("openssl")
        .args(["x509", "-noout", "-enddate", "-in", &cert])
        .output()
        .await;
    match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .trim()
            .strip_prefix("notAfter=")
            .unwrap_or_default()
            .trim()
            .to_string(),
        Err(_) => String::new(),
    }
}

async fn enable_ssl(row: &VirtualServer) -> bool {
    let expiry = cert_expiry(&row.domain).await;
    let mut updated = row.clone();
    updated.ssl_enabled = true;
    updated.ssl_expiry = if expiry.is_empty() { None } else { Some(expiry) };
    if has_feature(row, "web") && !write_web(&updated).await {
        return false;
    }
    laravel::model::update!(updated {
        ssl_enabled: true,
        ssl_expiry: updated.ssl_expiry.clone()
    })
    .await
    .is_ok()
}

async fn ssl_write_files(row: &VirtualServer, cert: &str, key: &str, chain: &str) -> bool {
    let mut payload = format!("{cert}\n===KEY===\n{key}");
    if !chain.trim().is_empty() {
        payload.push_str(&format!("\n===CHAIN===\n{chain}"));
    }
    vs_run(&["ssl-write", &row.domain], Some(&payload)).await.0
}

pub async fn install_cert(row: &VirtualServer, cert: &str, key: &str, chain: &str) -> bool {
    if !ssl_write_files(row, cert, key, chain).await {
        return false;
    }
    enable_ssl(row).await
}

pub async fn install_cert_paths(row: &VirtualServer, cert_path: &str, key_path: &str, chain_path: &str) -> bool {
    let cert = if cert_path.is_empty() {
        String::new()
    } else {
        vs_run(&["cat-file", cert_path], None).await.1
    };
    let key = if key_path.is_empty() {
        String::new()
    } else {
        vs_run(&["cat-file", key_path], None).await.1
    };
    let chain = if chain_path.is_empty() {
        String::new()
    } else {
        vs_run(&["cat-file", chain_path], None).await.1
    };
    if cert.is_empty() || key.is_empty() {
        return false;
    }
    install_cert(row, &cert, &key, &chain).await
}

pub async fn self_signed(row: &VirtualServer, fields: &CertFields) -> bool {
    let cn = if fields.cn.trim().is_empty() {
        row.domain.clone()
    } else {
        fields.cn.trim().to_string()
    };
    let sans = if row.server_type == "subdomain" {
        row.domain.clone()
    } else {
        format!("DNS:{},DNS:www.{}", row.domain, row.domain)
    };
    let sans = if row.server_type == "subdomain" {
        format!("DNS:{}", row.domain)
    } else {
        sans
    };
    let ok = vs_run(
        &[
            "ssl-selfsigned",
            &row.domain,
            &cn,
            &fields.org,
            &fields.unit,
            &fields.country,
            &fields.state,
            &fields.locality,
            &fields.email,
            &sans,
        ],
        None,
    )
    .await
    .0;
    ok && enable_ssl(row).await
}

pub async fn generate_csr(row: &VirtualServer, fields: &CertFields) -> bool {
    let cn = if fields.cn.trim().is_empty() {
        row.domain.clone()
    } else {
        fields.cn.trim().to_string()
    };
    let sans = if row.server_type == "subdomain" {
        format!("DNS:{}", row.domain)
    } else {
        format!("DNS:{},DNS:www.{}", row.domain, row.domain)
    };
    vs_run(
        &[
            "ssl-csr",
            &row.domain,
            &cn,
            &fields.org,
            &fields.unit,
            &fields.country,
            &fields.state,
            &fields.locality,
            &fields.email,
            &sans,
        ],
        None,
    )
    .await
    .0
}

pub fn start_letsencrypt(row: &VirtualServer) -> bool {
    if row.server_type == "alias" {
        return false;
    }
    let row = row.clone();
    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("letsencrypt").await else {
            return;
        };
        let email_domain = row.parent_domain.clone().unwrap_or_else(|| row.domain.clone());
        let email = format!("webmaster@{email_domain}");
        let mut sans: Vec<String> = vec![row.domain.clone()];
        if row.server_type != "subdomain" {
            sans.push(format!("www.{}", row.domain));
        }
        log_line(
            &mut log,
            &format!("[acme] Meminta sertifikat Lets Encrypt untuk {}…", sans.join(", ")),
        )
        .await;
        let mut args: Vec<&str> = vec!["ssl-certbot", &row.domain, &row.username, &email];
        args.extend(sans.iter().map(|s| s.as_str()));
        let (ok, out) = vs_run(&args, None).await;
        if !out.trim().is_empty() {
            log_line(&mut log, &out).await;
        }
        if !ok {
            log_line(
                &mut log,
                "[acme] GAGAL: certbot gagal. Pastikan domain sudah mengarah ke server ini dan port 80 terbuka.",
            )
            .await;
            finish_op(log).await;
            return;
        }
        if enable_ssl(&row).await {
            log_line(&mut log, "[acme] Selesai. Sertifikat terpasang dan website SSL aktif.").await;
        } else {
            log_line(
                &mut log,
                "[acme] Sertifikat didapat, tetapi aktivasi SSL di nginx gagal.",
            )
            .await;
        }
        finish_op(log).await;
    });
    true
}

// ---------- DNS native (zone file) ----------

pub fn parse_zone_records(content: &str) -> Vec<DnsRecord> {
    let mut records = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() || line.starts_with(';') || line.starts_with('$') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(in_pos) = tokens.iter().position(|t| *t == "IN") else {
            continue;
        };
        if in_pos + 1 >= tokens.len() {
            continue;
        }
        let name = tokens[0].trim_end_matches('.').to_string();
        let record_type = tokens[in_pos + 1].to_uppercase();
        let mut value_tokens: Vec<&str> = tokens[in_pos + 2..].to_vec();
        if record_type == "SOA" {
            // Kumpulkan baris lanjutan sampai ")" untuk nilai lengkap.
            while i < lines.len() {
                let cont: Vec<&str> = lines[i].split_whitespace().collect();
                i += 1;
                let done = cont.contains(&")");
                value_tokens.extend(cont.iter().filter(|t| **t != "(" && **t != ")"));
                if done {
                    break;
                }
            }
        }
        records.push(DnsRecord {
            name,
            record_type,
            value: value_tokens.join(" "),
        });
    }
    records
}

async fn read_zone(domain: &str) -> Option<String> {
    let (ok, out) = vs_run(&["read-zone", domain], None).await;
    ok.then_some(out)
}

pub async fn dns_records(row: &VirtualServer) -> Vec<DnsRecord> {
    match read_zone(&row.domain).await {
        Some(content) => parse_zone_records(&content),
        None => Vec::new(),
    }
}

pub async fn dns_add(row: &VirtualServer, name: &str, record_type: &str, value: &str, ttl: u32) -> bool {
    let Some(content) = read_zone(&row.domain).await else {
        return false;
    };
    let name = if name == "@" {
        row.domain.clone()
    } else {
        name.to_string()
    };
    let mut updated = bump_serial(&content);
    if !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&format!("{} {} IN {} {}\n", name, ttl, record_type, value));
    vs_run(&["write-zone", &row.domain], Some(&updated)).await.0
}

pub async fn dns_remove(row: &VirtualServer, name: &str, record_type: &str, value: &str) -> bool {
    let Some(content) = read_zone(&row.domain).await else {
        return false;
    };
    let target_name = name.trim_end_matches('.');
    let kept: Vec<String> = content
        .lines()
        .filter(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let Some(in_pos) = tokens.iter().position(|t| *t == "IN") else {
                return true;
            };
            if in_pos + 1 >= tokens.len() {
                return true;
            }
            let rec_name = tokens[0].trim_end_matches('.');
            let rec_type = tokens[in_pos + 1].to_uppercase();
            let rec_value = tokens[in_pos + 2..].join(" ");
            let name_match = rec_name == target_name;
            let type_match = rec_type == record_type;
            let value_match = value.trim().is_empty() || rec_value == value.trim();
            !(name_match && type_match && value_match)
        })
        .map(str::to_string)
        .collect();
    let updated = bump_serial(&(kept.join("\n") + "\n"));
    vs_run(&["write-zone", &row.domain], Some(&updated)).await.0
}

pub async fn dns_option(row: &VirtualServer, option: &str, enabled: bool) -> bool {
    let Some(content) = read_zone(&row.domain).await else {
        return false;
    };
    let records = parse_zone_records(&content);
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();

    let matches_option = |record: &DnsRecord| match option {
        "spf" => record.name == row.domain && record.record_type == "TXT" && record.value.contains("v=spf1"),
        "dmarc" => record.name.contains("_dmarc") && record.record_type == "TXT",
        _ => false,
    };
    let remove_names: Vec<String> = records
        .iter()
        .filter(|r| matches_option(r))
        .map(|r| format!("{} {}", r.name, r.record_type))
        .collect();

    lines.retain(|line| {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(in_pos) = tokens.iter().position(|t| *t == "IN") else {
            return true;
        };
        if in_pos + 1 >= tokens.len() {
            return true;
        }
        let key = format!(
            "{} {}",
            tokens[0].trim_end_matches('.'),
            tokens[in_pos + 1].to_uppercase()
        );
        !remove_names.contains(&key)
    });

    if enabled {
        let line = match option {
            "spf" => format!("{} 3600 IN TXT \"v=spf1 mx -all\"", row.domain),
            "dmarc" => "_dmarc 3600 IN TXT \"v=DMARC1; p=none;\"".to_string(),
            _ => return false,
        };
        lines.push(line);
    }

    let updated = bump_serial(&(lines.join("\n") + "\n"));
    vs_run(&["write-zone", &row.domain], Some(&updated)).await.0
}

// ---------- web (proxy/redirects) + PHP native ----------

fn insert_block(content: &str, block: &str) -> String {
    match content.rfind("\n}") {
        Some(idx) => format!("{}{}\n{}", &content[..idx], block, &content[idx..]),
        None => format!("{content}\n{block}\n"),
    }
}

pub async fn web_proxy(row: &VirtualServer, url: &str) -> bool {
    let content = managed_content(row).await;
    if content.is_empty() {
        return false;
    }
    let inner = if url.is_empty() {
        "\t\ttry_files $uri $uri/ =404;\n".to_string()
    } else {
        format!(
            "\t\tproxy_pass {};\n\t\tproxy_http_version 1.1;\n\t\tproxy_set_header Host $host;\n\t\tproxy_set_header X-Real-IP $remote_addr;\n\t\tproxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n\t\tproxy_set_header X-Forwarded-Proto $scheme;\n",
            url.trim_end_matches('/')
        )
    };
    let Some(start) = content.find("location / {") else {
        return false;
    };
    let block_start = content[start..].find('{').map(|o| start + o + 1).unwrap_or(start);
    let mut depth = 1i32;
    let mut idx = block_start;
    let bytes = content.as_bytes();
    while idx < bytes.len() && depth > 0 {
        match bytes[idx] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        idx += 1;
    }
    if depth != 0 {
        return false;
    }
    let updated = format!("{}\n{}{}", &content[..block_start], inner, &content[idx - 1..]);
    write_web_content(row, &updated).await
}

pub async fn php_version(row: &VirtualServer, version: &str) -> bool {
    let mut updated = row.clone();
    updated.php_version = version.to_string();
    if has_feature(row, "web") {
        if !write_pool(&updated).await {
            return false;
        }
        let content = managed_content(row).await;
        if !content.is_empty() {
            let old_socket = socket_path(&row.php_version, &row.pool_id);
            let new_socket = socket_path(version, &row.pool_id);
            let updated_content = content.replace(&old_socket, &new_socket);
            if !write_web_content(row, &updated_content).await {
                return false;
            }
        }
        let _ = vs_run(&["remove-pool", &row.pool_id, &row.php_version], None).await;
    }
    laravel::model::update!(updated {
        php_version: version.to_string()
    })
    .await
    .is_ok()
}

pub async fn php_mode(row: &VirtualServer, mode: &str, fpm_mode: &str) -> bool {
    if mode != "fpm" {
        return false;
    }
    let mut updated = row.clone();
    updated.fpm_mode = fpm_mode.to_string();
    if has_feature(row, "web") && !write_pool(&updated).await {
        return false;
    }
    laravel::model::update!(updated {
        php_mode: mode.to_string(),
        fpm_mode: fpm_mode.to_string()
    })
    .await
    .is_ok()
}

pub async fn php_log(row: &VirtualServer, enabled: bool) -> bool {
    let mut updated = row.clone();
    updated.php_log_enabled = enabled;
    if has_feature(row, "web") && !write_pool(&updated).await {
        return false;
    }
    laravel::model::update!(updated {
        php_log_enabled: enabled
    })
    .await
    .is_ok()
}

pub fn php_ini_map(row: &VirtualServer) -> Vec<(String, String)> {
    row.php_ini
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once('=')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect()
}

pub async fn php_ini_set(row: &VirtualServer, directive: &str, value: &str) -> bool {
    let mut pairs = php_ini_map(row);
    pairs.retain(|(key, _)| key != directive);
    if !value.is_empty() {
        pairs.push((directive.to_string(), value.to_string()));
    }
    let new_ini = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut updated = row.clone();
    updated.php_ini = new_ini.clone();
    if has_feature(row, "web") && !write_pool(&updated).await {
        return false;
    }
    laravel::model::update!(updated { php_ini: new_ini }).await.is_ok()
}

pub async fn redirects(row: &VirtualServer) -> Vec<RedirectInfo> {
    let content = managed_content(row).await;
    let mut result = Vec::new();
    for line in content.lines() {
        if let Some(path) = line.split("# rustmin-redirect-start").nth(1) {
            let path = path.trim().to_string();
            let dest = content
                .lines()
                .find(|l| l.contains("return 301 ") && l.contains(&path))
                .map(|l| {
                    l.split("return 301 ")
                        .nth(1)
                        .unwrap_or_default()
                        .trim()
                        .trim_end_matches(';')
                        .trim()
                        .to_string()
                })
                .unwrap_or_default();
            result.push(RedirectInfo {
                path,
                dest,
                raw: String::new(),
            });
        }
    }
    result
}

pub async fn redirect_create(row: &VirtualServer, path: &str, dest: &str, exact: bool) -> bool {
    let content = managed_content(row).await;
    if content.is_empty() {
        return false;
    }
    let location = if exact { "=" } else { "" };
    let block = format!(
        "\n\t# rustmin-redirect-start {path}\n\tlocation {location} {path} {{ return 301 {dest}; }}\n\t# rustmin-redirect-end"
    );
    let updated = insert_block(&content, &block);
    write_web_content(row, &updated).await
}

pub async fn redirect_delete(row: &VirtualServer, path: &str) -> bool {
    let content = managed_content(row).await;
    if content.is_empty() {
        return false;
    }
    let cleaned = remove_block_for_path(&content, "redirect", path);
    write_web_content(row, &cleaned).await
}

fn remove_block_for_path(content: &str, kind: &str, path: &str) -> String {
    let start_marker = format!("# rustmin-{kind}-start {path}");
    let end_marker = format!("# rustmin-{kind}-end");
    let mut out: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in content.lines() {
        if line.contains(&start_marker) {
            skipping = true;
            continue;
        }
        if skipping {
            if line.contains(&end_marker) {
                skipping = false;
            }
            continue;
        }
        out.push(line);
    }
    out.join("\n") + "\n"
}

pub async fn proxies_list(row: &VirtualServer) -> Vec<ProxyInfo> {
    let content = managed_content(row).await;
    let mut result = Vec::new();
    for line in content.lines() {
        if let Some(path) = line.split("# rustmin-proxy-start").nth(1) {
            let path = path.trim().to_string();
            let url = content
                .lines()
                .find(|l| l.contains("proxy_pass ") && l.contains(&path))
                .map(|l| {
                    l.split("proxy_pass ")
                        .nth(1)
                        .unwrap_or_default()
                        .trim()
                        .trim_end_matches(';')
                        .trim()
                        .to_string()
                })
                .unwrap_or_default();
            result.push(ProxyInfo {
                path,
                url,
                raw: String::new(),
            });
        }
    }
    result
}

pub async fn proxy_create(row: &VirtualServer, path: &str, url: &str) -> bool {
    let content = managed_content(row).await;
    if content.is_empty() {
        return false;
    }
    let block = format!(
        "\n\t# rustmin-proxy-start {path}\n\tlocation {path} {{ proxy_pass {}; proxy_set_header Host $host; proxy_set_header X-Real-IP $remote_addr; proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for; }}\n\t# rustmin-proxy-end",
        url.trim_end_matches('/')
    );
    let updated = insert_block(&content, &block);
    write_web_content(row, &updated).await
}

pub async fn proxy_delete(row: &VirtualServer, path: &str) -> bool {
    let content = managed_content(row).await;
    if content.is_empty() {
        return false;
    }
    let cleaned = remove_block_for_path(&content, "proxy", path);
    write_web_content(row, &cleaned).await
}

// ---------- web apps native (WordPress) ----------

pub async fn installed_scripts(row: &VirtualServer) -> Vec<InstalledScript> {
    let (_, out) = vs_run(&["ls-home", &row.username, "public_html"], None).await;
    let mut result = Vec::new();
    for path in out.lines() {
        let path = path.trim();
        if path.is_empty() {
            continue;
        }
        let rel_dir = match path.rsplit_once('/') {
            Some((dir, _)) => dir.trim_start_matches(&format!("/home/{}/", row.username)),
            None => continue,
        };
        let version_rel = if rel_dir.is_empty() || rel_dir == "." {
            "public_html/wp-includes/version.php".to_string()
        } else {
            format!("{rel_dir}/wp-includes/version.php")
        };
        let (_, version_content) = vs_run(&["read-home", &row.username, &version_rel], None).await;
        let version = version_content
            .lines()
            .find_map(|line| {
                let marker = "$wp_version = '";
                let start = line.find(marker)? + marker.len();
                let rest = &line[start..];
                Some(rest.split('\'').next().unwrap_or_default().to_string())
            })
            .unwrap_or_default();
        result.push(InstalledScript {
            script_type: "wordpress".to_string(),
            name: "WordPress".to_string(),
            version,
            path: if rel_dir.is_empty() || rel_dir == "." {
                "/".to_string()
            } else {
                format!(
                    "/{}",
                    rel_dir
                        .strip_prefix("public_html")
                        .unwrap_or(rel_dir)
                        .trim_start_matches('/')
                )
            },
            raw: path.to_string(),
        });
    }
    result
}

pub fn start_script(
    row: &VirtualServer,
    script_type: &str,
    path: &str,
    db_type: &str,
    db_name: &str,
    new_db: bool,
) -> bool {
    let row = row.clone();
    let script_type = script_type.to_string();
    let path = path.to_string();
    let db_type = db_type.to_string();
    let db_name = db_name.to_string();
    let _ = new_db;

    laravel::task::spawn(async move {
        let Some(mut log) = begin_op("script").await else {
            return;
        };
        if script_type != "wordpress" {
            log_line(
                &mut log,
                &format!(
                    "[script] Jenis aplikasi {script_type} belum didukung installer native. Saat ini hanya wordpress."
                ),
            )
            .await;
            finish_op(log).await;
            return;
        }

        let dbname = sanitize_ident(if db_name.trim().is_empty() {
            &row.username
        } else {
            &db_name
        });
        let dbuser = sanitize_ident(&row.username);
        let dbpass = crate::services::totp::generate_secret();

        log_line(&mut log, &format!("[script] Menyiapkan database {dbname}…")).await;
        if db_type == "postgres" {
            if !postgres::create_database("5432", &dbname).await {
                log_line(&mut log, "[script] GAGAL: pembuatan database PostgreSQL gagal.").await;
                finish_op(log).await;
                return;
            }
            let _ = postgres::create_user("5432", &dbuser, &dbpass).await;
        } else {
            if !mysql::create_database(&dbname, "utf8mb4", "utf8mb4_general_ci").await {
                log_line(&mut log, "[script] GAGAL: pembuatan database MariaDB gagal.").await;
                finish_op(log).await;
                return;
            }
            let privs = mysql::PRIVILEGES.join(",");
            let _ = mysql::create_user(&dbname, "localhost", &dbpass, &privs).await;
        }

        let target = if path == "/" {
            row.html_dir.clone()
        } else {
            format!("{}{}", row.html_dir, path.trim_end_matches('/'))
        };
        log_line(&mut log, &format!("[script] Menginstall WordPress ke {target}…")).await;
        let (ok, out) = {
            let payload = format!("{dbpass}\n");
            let mut cmd = Command::new("sudo");
            cmd.arg("-n")
                .arg(VS_HELPER)
                .arg("wp-install")
                .arg(&row.username)
                .arg(&target)
                .arg(&dbname)
                .arg(&dbuser);
            cmd.stdin(std::process::Stdio::piped());
            cmd.stdout(std::process::Stdio::piped());
            cmd.stderr(std::process::Stdio::piped());
            match cmd.spawn() {
                Ok(mut child) => {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(payload.as_bytes()).await;
                    }
                    match child.wait_with_output().await {
                        Ok(output) => (
                            output.status.success(),
                            String::from_utf8_lossy(&output.stdout).to_string(),
                        ),
                        Err(_) => (false, String::new()),
                    }
                }
                Err(_) => (false, String::new()),
            }
        };
        if !out.trim().is_empty() {
            log_line(&mut log, &out).await;
        }
        if ok {
            log_line(
                &mut log,
                "[script] Selesai. Buka situsnya untuk menyelesaikan instalasi WordPress.",
            )
            .await;
        } else {
            log_line(&mut log, "[script] GAGAL: instalasi WordPress gagal.").await;
        }
        finish_op(log).await;
    });
    true
}

#[cfg(test)]
mod tests {
    use super::{
        WebServerStatus, ensure_php_socket, migration_server_type, parse_zone_records, remove_block_for_path,
        render_migration_content, render_web_content, resolve_php_version, resolve_webserver, strip_shared_ip,
        zone_template,
    };

    #[test]
    fn parses_zone_records() {
        let zone = zone_template("example.com", "192.0.2.10", true);
        let records = parse_zone_records(&zone);
        assert!(records.iter().any(|r| r.record_type == "SOA"));
        assert!(records.iter().any(|r| r.record_type == "A" && r.value == "192.0.2.10"));
        assert!(records.iter().any(|r| r.record_type == "MX"));
        assert!(
            records
                .iter()
                .any(|r| r.record_type == "TXT" && r.value.contains("v=spf1"))
        );
    }

    fn status(id: &str, installed: bool, active: bool) -> WebServerStatus {
        WebServerStatus {
            id: id.to_string(),
            label: id.to_string(),
            unit: id.to_string(),
            installed,
            active,
        }
    }

    #[test]
    fn resolve_webserver_prefers_active_then_installed_choice() {
        let statuses = vec![
            status("nginx", true, false),
            status("caddy", true, true),
            status("apache", true, false),
        ];
        assert_eq!(resolve_webserver("", &statuses).as_deref(), Some("caddy"));
        assert_eq!(resolve_webserver("nginx", &statuses).as_deref(), Some("nginx"));
        assert_eq!(resolve_webserver("apache", &statuses).as_deref(), Some("apache"));

        let both_active = vec![status("nginx", true, true), status("caddy", true, true)];
        assert_eq!(resolve_webserver("", &both_active).as_deref(), Some("nginx"));

        let none_installed = vec![status("nginx", false, false), status("caddy", false, false)];
        assert_eq!(resolve_webserver("", &none_installed), None);
        assert_eq!(resolve_webserver("caddy", &none_installed), None);
        assert_eq!(resolve_webserver("bogus", &statuses), None);
    }

    #[test]
    fn render_web_content_per_server() {
        let nginx = "server {\n\tlisten 80;\n\tserver_name example.com www.example.com;\n\troot /home/example/public_html;\n\tlocation / { try_files $uri $uri/ =404; }\n\tlocation ~ \\.php(/|$) { fastcgi_pass unix:/run/php/php8.4-fpm-example.sock; }\n}\n";

        let caddy = render_web_content("caddy", "", nginx).expect("renders");
        assert!(caddy.contains("http://example.com"), "{caddy}");
        assert!(
            caddy.contains("php_fastcgi unix//run/php/php8.4-fpm-example.sock"),
            "{caddy}"
        );

        let caddy_ip = render_web_content("caddy", "192.0.2.10", nginx).expect("renders");
        assert!(caddy_ip.contains("\tbind 192.0.2.10"), "{caddy_ip}");

        let apache = render_web_content("apache", "", nginx).expect("renders");
        assert!(apache.contains("<VirtualHost *:80>"), "{apache}");
        assert!(apache.contains("DocumentRoot /home/example/public_html"), "{apache}");
        assert!(
            apache.contains("proxy:unix:/run/php/php8.4-fpm-example.sock"),
            "{apache}"
        );

        assert_eq!(render_web_content("nginx", "", nginx).expect("renders"), nginx);
        assert!(render_web_content("bogus", "", nginx).is_err());
    }

    #[test]
    fn migration_helpers_map_legacy_values() {
        assert_eq!(migration_server_type("Top-level server"), "top");
        assert_eq!(migration_server_type("Sub-server"), "subserver");
        assert_eq!(migration_server_type("Subdomain"), "subdomain");
        assert_eq!(migration_server_type("Alias server"), "alias");

        assert_eq!(strip_shared_ip("203.0.113.9 (Shared)"), "");
        assert_eq!(strip_shared_ip("203.0.113.9"), "203.0.113.9");
        assert_eq!(strip_shared_ip("Shared"), "");

        let available = vec!["8.2".to_string(), "8.4".to_string()];
        assert_eq!(resolve_php_version("8.4", &available).as_deref(), Some("8.4"));
        assert_eq!(resolve_php_version("(none)", &available), None);
        assert_eq!(resolve_php_version("", &available), None);
        assert_eq!(resolve_php_version("9.9", &available), None);
    }

    #[test]
    fn ensure_php_socket_inserts_and_replaces_per_format() {
        let socket = "/run/php/php8.4-fpm-uji.sock";

        let nginx = ensure_php_socket(
            "server {\n\tlisten 80;\n\tserver_name example.com;\n}\n",
            "nginx",
            socket,
        );
        assert!(
            nginx.contains("fastcgi_pass unix:/run/php/php8.4-fpm-uji.sock;"),
            "{nginx}"
        );

        let nginx_existing = ensure_php_socket(
            "server {\n\tlocation ~ \\.php(/|$) { fastcgi_pass unix:/run/php/old.sock; }\n}\n",
            "nginx",
            socket,
        );
        assert!(
            nginx_existing.contains("unix:/run/php/php8.4-fpm-uji.sock"),
            "{nginx_existing}"
        );
        assert!(!nginx_existing.contains("old.sock"), "{nginx_existing}");

        let apache = ensure_php_socket(
            "<VirtualHost *:80>\n    ServerName example.com\n</VirtualHost>\n",
            "apache",
            socket,
        );
        assert!(
            apache.contains("proxy:unix:/run/php/php8.4-fpm-uji.sock|fcgi://localhost"),
            "{apache}"
        );

        let caddy = ensure_php_socket(
            "example.com {\n\troot * /var/www/example\n\tfile_server\n}\n",
            "caddy",
            socket,
        );
        assert!(
            caddy.contains("php_fastcgi unix//run/php/php8.4-fpm-uji.sock"),
            "{caddy}"
        );

        let caddy_existing = ensure_php_socket(
            "example.com {\n\tphp_fastcgi unix//run/php/old.sock\n\tfile_server\n}\n",
            "caddy",
            socket,
        );
        assert!(
            caddy_existing.contains("php_fastcgi unix//run/php/php8.4-fpm-uji.sock"),
            "{caddy_existing}"
        );
        assert!(!caddy_existing.contains("old.sock"), "{caddy_existing}");
    }

    #[test]
    fn render_migration_content_same_format_and_cert_paths() {
        let same = render_migration_content(
            "nginx",
            "nginx",
            "server {\n\tssl_certificate /etc/ssl/virtualmin/123/ssl.cert;\n}\n",
            "123",
            "example.com",
            true,
            None,
        )
        .expect("same format passes through");
        assert!(same.contains("/etc/ssl/rustmin/example.com/ssl.cert"), "{same}");
        assert!(!same.contains("virtualmin/123"), "{same}");

        let converted = render_migration_content(
            "apache",
            "caddy",
            "<VirtualHost *:80>\n ServerName example.com\n DocumentRoot /var/www/example\n</VirtualHost>\n",
            "123",
            "example.com",
            false,
            None,
        )
        .expect("apache converts to caddy");
        assert!(converted.contains("example.com"), "{converted}");
        assert!(converted.contains("/var/www/example"), "{converted}");
    }

    #[test]
    fn removes_only_the_matching_marker_block() {
        let content = "server {\n\t# rustmin-redirect-start /old\n\tlocation = /old { return 301 https://example.com/new; }\n\t# rustmin-redirect-end\n\tlocation / { try_files $uri =404; }\n}\n";
        let cleaned = remove_block_for_path(content, "redirect", "/old");
        assert!(!cleaned.contains("return 301"));
        assert!(cleaned.contains("try_files"));
    }
}
