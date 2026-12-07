use std::path::{Path, PathBuf};

use laravel::http::File;
use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{server_modules, system, webserver_convert};

#[laravel::query]
pub struct ModuleFilters {
    pub file: Option<String>,
}

#[derive(Serialize)]
pub struct ConvertTargetModule {
    pub id: String,
    pub label: String,
    pub files: Vec<server_modules::ConfigFile>,
}

const WEBSERVER_FORMATS: [&str; 3] = ["apache", "nginx", "caddy"];

pub async fn index(session: Session) -> Page {
    inertia::render(
        "Servers",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            modules => server_modules::modules().await,
            awstats_domains => server_modules::awstats_domains(),
        },
    )
}

pub async fn show(
    session: Session,
    Params(module_id): Params<String>,
    Query(filters): Query<ModuleFilters>,
) -> laravel::Result<Page> {
    let Some(module) = server_modules::module(&module_id).await else {
        laravel::abort!(404);
    };

    let selected_file = filters
        .file
        .clone()
        .filter(|path| server_modules::path_allowed(path))
        .or_else(|| module.files.first().map(|file| file.path.clone()))
        .unwrap_or_default();

    let selected_file = if module.files.iter().any(|file| file.path == selected_file) {
        selected_file
    } else {
        module.files.first().map(|file| file.path.clone()).unwrap_or_default()
    };

    let exists = Path::new(&selected_file).exists();
    let content = if selected_file.is_empty() {
        String::new()
    } else {
        server_modules::read_config(&selected_file).await
    };

    let convert_targets: Vec<ConvertTargetModule> = if WEBSERVER_FORMATS.contains(&module_id.as_str()) {
        server_modules::modules()
            .await
            .into_iter()
            .filter(|candidate| WEBSERVER_FORMATS.contains(&candidate.id.as_str()))
            .map(|candidate| ConvertTargetModule {
                id: candidate.id,
                label: candidate.label,
                files: candidate.files,
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "ServerModule",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            module,
            setup_log_exists => server_modules::setup_log_path(&module_id)
                .is_some_and(|path| path.exists()),
            selected_file => selected_file,
            file_exists => exists,
            content,
            convert_targets,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveConfig {
    #[validate(required)]
    pub path: String,
    #[validate(required)]
    pub content: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

async fn known_config_path(path: &str) -> bool {
    for module in server_modules::modules().await {
        if module.files.iter().any(|file| file.path == path) {
            return true;
        }
    }

    false
}

pub async fn save_config(session: Session, Valid(form): Valid<SaveConfig>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();

    if !server_modules::path_allowed(&path) || !known_config_path(&path).await {
        invalid!(path => "File konfigurasi tidak dikenal.");
    }

    let ok = server_modules::write_config(&path, &form.content).await;
    tracing::info!(actor = %actor(&session), path, ok, "server config save");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("{path} disimpan setelah validasi. Backup konfigurasi lama disimpan otomatis."),
        )),
        false => invalid!(content => "Validasi konfigurasi gagal. Perubahan dibatalkan (rollback)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateVhost {
    #[validate(required)]
    pub server_name: String,
    #[validate(required)]
    pub kind: String,
    #[validate(required)]
    pub target: String,
}

pub async fn create_vhost(
    session: Session,
    Params(module_id): Params<String>,
    Valid(form): Valid<CreateVhost>,
) -> laravel::Result<Redirect> {
    let Some(module) = server_modules::module(&module_id).await else {
        laravel::abort!(404);
    };

    if !module.supports_vhost {
        invalid!(kind => "Modul ini tidak mendukung pembuatan vhost.");
    }

    let name = form.server_name.trim().to_lowercase();
    let kind = form.kind.trim().to_lowercase();
    let target = form.target.trim().to_string();

    if !server_modules::valid_server_name(&name) {
        invalid!(server_name => "Nama server/domain tidak valid.");
    }

    let actor_name = actor(&session);

    let result = match module.id.as_str() {
        "nginx" => create_nginx_vhost(&name, &kind, &target).await,
        "apache" => create_apache_vhost(&name, &kind, &target).await,
        "bind" => create_bind_zone(&name, &target).await,
        _ => Err("Modul tidak mendukung pembuatan vhost.".to_string()),
    };

    tracing::info!(actor = %actor_name, module = %module_id, server = %name, kind, ok = result.is_ok(), "vhost create");

    match result {
        Ok(message) => Ok(Redirect::back().with("status", message)),
        Err(message) => invalid!(server_name => message),
    }
}

fn valid_port(target: &str) -> bool {
    target.parse::<u16>().is_ok_and(|port| port >= 1)
}

fn valid_docroot(target: &str) -> bool {
    target.starts_with('/') && !target.contains("..") && !target.contains('\n')
}

async fn create_nginx_vhost(name: &str, kind: &str, target: &str) -> Result<String, String> {
    let path = format!("/etc/nginx/sites-available/{name}.conf");

    if Path::new(&path).exists() {
        return Err("File vhost sudah ada.".to_string());
    }

    let body = match kind {
        "proxy" => {
            if !valid_port(target) {
                return Err("Target proxy harus berupa nomor port yang valid.".to_string());
            }
            format!(
                "server {{\n    listen 80;\n    server_name {name};\n\n    location / {{\n        proxy_pass http://127.0.0.1:{target};\n        proxy_set_header Host $host;\n        proxy_set_header X-Real-IP $remote_addr;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n    }}\n}}\n"
            )
        }
        "static" => {
            if !valid_docroot(target) {
                return Err("Document root harus berupa path absolut yang valid.".to_string());
            }
            format!(
                "server {{\n    listen 80;\n    server_name {name};\n    root {target};\n    index index.html index.htm;\n\n    location / {{\n        try_files $uri $uri/ =404;\n    }}\n}}\n"
            )
        }
        "php" => {
            if !valid_docroot(target) {
                return Err("Document root harus berupa path absolut yang valid.".to_string());
            }
            format!(
                "server {{\n    listen 80;\n    server_name {name};\n    root {target};\n    index index.php index.html;\n\n    location / {{\n        try_files $uri $uri/ =404;\n    }}\n\n    location ~ \\.php$ {{\n        include fastcgi_params;\n        fastcgi_pass unix:/run/php/php8.3-fpm.sock;\n        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n    }}\n}}\n"
            )
        }
        _ => return Err("Jenis vhost tidak dikenal.".to_string()),
    };

    if server_modules::write_config(&path, &body).await {
        Ok(format!("Vhost {name} dibuat dan nginx divalidasi/dimuat ulang."))
    } else {
        Err("Validasi nginx gagal. Vhost tidak dibuat.".to_string())
    }
}

async fn create_apache_vhost(name: &str, kind: &str, target: &str) -> Result<String, String> {
    let path = format!("/etc/apache2/sites-available/{name}.conf");

    if Path::new(&path).exists() {
        return Err("File vhost sudah ada.".to_string());
    }

    let body = match kind {
        "proxy" => {
            if !valid_port(target) {
                return Err("Target proxy harus berupa nomor port yang valid.".to_string());
            }
            format!(
                "<VirtualHost *:80>\n    ServerName {name}\n    ProxyPreserveHost On\n    ProxyPass \"/\" \"http://127.0.0.1:{target}/\"\n    ProxyPassReverse \"/\" \"http://127.0.0.1:{target}/\"\n    ErrorLog ${{APACHE_LOG_DIR}}/{name}.error.log\n    CustomLog ${{APACHE_LOG_DIR}}/{name}.access.log combined\n</VirtualHost>\n"
            )
        }
        "static" | "php" => {
            if !valid_docroot(target) {
                return Err("Document root harus berupa path absolut yang valid.".to_string());
            }
            let php_block = if kind == "php" {
                "\n    <FilesMatch \\.php$>\n        SetHandler \"proxy:unix:/run/php/php8.3-fpm.sock|fcgi://localhost\"\n    </FilesMatch>\n"
            } else {
                ""
            };
            format!(
                "<VirtualHost *:80>\n    ServerName {name}\n    DocumentRoot {target}\n\n    <Directory {target}>\n        Options FollowSymLinks\n        AllowOverride None\n        Require all granted\n    </Directory>\n{php_block}\n    ErrorLog ${{APACHE_LOG_DIR}}/{name}.error.log\n    CustomLog ${{APACHE_LOG_DIR}}/{name}.access.log combined\n</VirtualHost>\n"
            )
        }
        _ => return Err("Jenis vhost tidak dikenal.".to_string()),
    };

    if server_modules::write_config(&path, &body).await {
        Ok(format!("Vhost {name} dibuat dan apachectl configtest lolos."))
    } else {
        Err("Validasi apache gagal. Vhost tidak dibuat.".to_string())
    }
}

async fn create_bind_zone(domain: &str, admin_email: &str) -> Result<String, String> {
    let zone_path = format!("/var/lib/bind/{domain}.zone");

    if Path::new(&zone_path).exists() {
        return Err("File zone sudah ada.".to_string());
    }

    let admin = if admin_email.trim().is_empty() {
        format!("hostmaster.{domain}.")
    } else {
        let contact = admin_email.trim().trim_end_matches('.').replace('@', ".");
        format!("{contact}.")
    };

    let body = format!(
        "$TTL 86400\n@   IN  SOA ns1.{domain}. {admin} (\n        2026120701 ; serial\n        3600       ; refresh\n        1800       ; retry\n        604800     ; expire\n        86400 )    ; minimum\n\n@       IN  NS  ns1.{domain}.\n@       IN  A   127.0.0.1\nns1     IN  A   127.0.0.1\nwww     IN  A   127.0.0.1\n"
    );

    if !server_modules::write_config(&zone_path, &body).await {
        return Err("Penulisan file zone gagal.".to_string());
    }

    const LOCAL: &str = "/etc/bind/named.conf.local";
    let current = server_modules::read_config(LOCAL).await;

    if current.contains(&format!("zone \"{domain}\"")) {
        return Ok(format!("Zone {domain} sudah terdaftar di named.conf.local."));
    }

    let updated = format!(
        "{}\nzone \"{domain}\" {{\n    type master;\n    file \"{domain}.zone\";\n}};\n",
        current.trim_end()
    );

    if server_modules::write_config(LOCAL, &updated).await {
        Ok(format!("Zone {domain} dibuat dan BIND divalidasi/dimuat ulang."))
    } else {
        Err("Validasi BIND gagal. Perubahan named.conf.local dibatalkan.".to_string())
    }
}

pub async fn awstats_show(session: Session) -> Page {
    inertia::render(
        "Awstats",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            domains => server_modules::awstats_domains(),
            reports => awstats_reports(),
        },
    )
}

#[derive(Serialize)]
struct AwstatsReport {
    domain: String,
    size: u64,
    modified: u64,
}

fn awstats_reports() -> Vec<AwstatsReport> {
    let Ok(entries) = std::fs::read_dir("/opt/rustmin/awstats") else {
        return Vec::new();
    };

    let mut reports: Vec<AwstatsReport> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let domain = name.strip_prefix("awstats.")?.strip_suffix(".html")?.to_string();
            let metadata = entry.metadata().ok()?;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            Some(AwstatsReport {
                domain,
                size: metadata.len(),
                modified,
            })
        })
        .collect();

    reports.sort_by_key(|item| std::cmp::Reverse(item.modified));
    reports
}

#[laravel::input]
#[validate(anyone)]
pub struct GenerateReport {
    #[validate(required)]
    pub domain: String,
}

pub async fn awstats_generate(session: Session, Valid(form): Valid<GenerateReport>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_string();

    if !server_modules::awstats_domains().contains(&domain) {
        invalid!(domain => "Domain tidak memiliki konfigurasi AWStats.");
    }

    let path = server_modules::awstats_report(&domain).await;

    let actor = actor(&session);
    tracing::info!(actor, domain, ok = path.is_some(), "awstats report generate");

    match path {
        Some(_) => Ok(Redirect::back().with("status", format!("Laporan AWStats {domain} dibuat."))),
        None => invalid!(domain => "Pembuatan laporan AWStats gagal."),
    }
}

pub async fn awstats_report_file(Params(domain): Params<String>) -> laravel::Result<File> {
    if !server_modules::valid_server_name(&domain) {
        laravel::abort!(404);
    }

    let path: PathBuf = Path::new("/opt/rustmin/awstats").join(format!("awstats.{domain}.html"));

    if !path.exists() {
        laravel::abort!(404);
    }

    Ok(File::new(path))
}

#[laravel::input]
#[validate(anyone)]
pub struct TestConfig {
    #[validate(required)]
    pub path: String,
}

pub async fn test_config(
    session: Session,
    Params(module_id): Params<String>,
    Valid(form): Valid<TestConfig>,
) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();

    if !server_modules::path_allowed(&path) || !known_config_path(&path).await {
        invalid!(path => "File konfigurasi tidak dikenal.");
    }

    let (outcome, output) = server_modules::test_config(&path).await;

    let actor = actor(&session);
    tracing::info!(actor, module = %module_id, path, outcome = ?outcome, "config test");

    match outcome {
        server_modules::TestOutcome::Valid => Ok(Redirect::back().with("status", format!("Konfigurasi {path} valid."))),
        server_modules::TestOutcome::Unavailable => {
            Ok(Redirect::back().with("status", "Tes konfigurasi tidak tersedia untuk modul ini."))
        }
        server_modules::TestOutcome::Invalid => {
            let detail = if output.is_empty() {
                "Tes konfigurasi gagal.".to_string()
            } else {
                format!("Tes gagal: {output}")
            };

            invalid!(path => detail)
        }
    }
}

#[derive(Serialize)]
pub struct SetupResponse {
    pub started: bool,
    pub message: String,
}

pub async fn setup(session: Session, Params(module_id): Params<String>) -> laravel::Result<Json<SetupResponse>> {
    let Some(module) = server_modules::module(&module_id).await else {
        laravel::abort!(404);
    };

    let actor_name = actor(&session);

    if module.installed {
        tracing::info!(actor = %actor_name, module = %module_id, "setup skipped: already installed");

        return Ok(Json(SetupResponse {
            started: false,
            message: "Modul ini sudah terpasang.".to_string(),
        }));
    }

    let started = server_modules::install_module(&module_id).await;
    tracing::info!(actor = %actor_name, module = %module_id, package = %module.package, started, "module setup");

    Ok(Json(SetupResponse {
        started,
        message: if started {
            format!("Instalasi paket {} dimulai di background.", module.package)
        } else {
            "Instalasi tidak dapat dimulai.".to_string()
        },
    }))
}

pub async fn setup_log(Params(module_id): Params<String>) -> EventStream {
    let Some(path) = server_modules::setup_log_path(&module_id) else {
        return EventStream::channel(async move |_| Ok(()));
    };

    let pid_path = path.with_extension("pid");
    let pid = crate::services::live_log::read_pid(&pid_path);

    crate::services::live_log::tail_stream(path, pid, || {})
}

#[derive(Serialize)]
pub struct LiveResponse {
    pub started: bool,
    pub message: String,
}

pub async fn awstats_generate_live(
    session: Session,
    Valid(form): Valid<GenerateReport>,
) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_string();

    if !server_modules::awstats_domains().contains(&domain) {
        tracing::info!(actor = %actor(&session), domain, started = false, "awstats generate live rejected");

        return Ok(Json(LiveResponse {
            started: false,
            message: "Domain tidak memiliki konfigurasi AWStats.".to_string(),
        }));
    }

    let started = server_modules::awstats_report_background(&domain).await;
    tracing::info!(actor = %actor(&session), domain, started, "awstats generate live");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            format!("Pembuatan laporan {domain} dimulai di background.")
        } else {
            "Pembuatan laporan tidak dapat dimulai.".to_string()
        },
    }))
}

#[laravel::query]
pub struct AwstatsLogFilters {
    pub domain: Option<String>,
}

pub async fn awstats_generate_log(Query(filters): Query<AwstatsLogFilters>) -> EventStream {
    let domain = filters.domain.unwrap_or_default();

    if !server_modules::awstats_domains().contains(&domain) {
        return EventStream::channel(async move |_| Ok(()));
    }

    let path = server_modules::awstats_log_path(&domain);
    let pid_path = std::path::Path::new("/opt/rustmin/awstats").join(format!("{domain}.pid"));
    let pid = crate::services::live_log::read_pid(&pid_path);

    crate::services::live_log::tail_stream(path, pid, || {})
}

fn validate_format_pair(from: &str, to: &str) -> Result<(), String> {
    if !WEBSERVER_FORMATS.contains(&from) {
        return Err(format!("Format sumber tidak dikenal: {from}"));
    }
    if !WEBSERVER_FORMATS.contains(&to) {
        return Err(format!("Format tujuan tidak dikenal: {to}"));
    }
    if from == to {
        return Err("Format asal dan tujuan sama.".to_string());
    }

    Ok(())
}

fn format_matches_target(format: &str, path: &str) -> bool {
    match format {
        "apache" => path.starts_with("/etc/apache2/"),
        "nginx" => path.starts_with("/etc/nginx/"),
        "caddy" => path == "/etc/Caddyfile" || path == "/etc/caddy/Caddyfile",
        _ => false,
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ConvertPreviewInput {
    #[validate(required)]
    pub from_format: String,
    #[validate(required)]
    pub to_format: String,
    #[validate(required)]
    pub content: String,
}

#[derive(Serialize)]
pub struct ConvertPreviewResponse {
    pub ok: bool,
    pub converted: String,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

pub async fn convert_preview(
    session: Session,
    Valid(form): Valid<ConvertPreviewInput>,
) -> laravel::Result<Json<ConvertPreviewResponse>> {
    let from = form.from_format.trim().to_lowercase();
    let to = form.to_format.trim().to_lowercase();

    let result =
        validate_format_pair(&from, &to).and_then(|()| webserver_convert::convert_detailed(&from, &to, &form.content));

    tracing::info!(actor = %actor(&session), from, to, ok = result.is_ok(), "webserver convert preview");

    Ok(Json(match result {
        Ok(conversion) => ConvertPreviewResponse {
            ok: true,
            converted: conversion.text,
            notes: conversion.notes,
            error: None,
        },
        Err(message) => ConvertPreviewResponse {
            ok: false,
            converted: String::new(),
            notes: Vec::new(),
            error: Some(message),
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct ConvertApplyInput {
    #[validate(required)]
    pub from_format: String,
    #[validate(required)]
    pub to_format: String,
    #[validate(required)]
    pub content: String,
    #[validate(required)]
    pub target_path: String,
    pub confirm: bool,
}

#[derive(Serialize)]
pub struct ConvertApplyResponse {
    pub ok: bool,
    pub message: String,
}

pub async fn convert_apply(
    session: Session,
    Valid(form): Valid<ConvertApplyInput>,
) -> laravel::Result<Json<ConvertApplyResponse>> {
    let from = form.from_format.trim().to_lowercase();
    let to = form.to_format.trim().to_lowercase();
    let target_path = form.target_path.trim().to_string();

    let failure = |message: String| Ok(Json(ConvertApplyResponse { ok: false, message }));

    if let Err(message) = validate_format_pair(&from, &to) {
        return failure(message);
    }

    if !form.confirm {
        return failure("Konfirmasi eksplisit diperlukan untuk menerapkan hasil konversi.".to_string());
    }

    if !server_modules::path_allowed(&target_path) || !known_config_path(&target_path).await {
        return failure("File tujuan tidak dikenal.".to_string());
    }

    if !format_matches_target(&to, &target_path) {
        return failure(format!(
            "File tujuan {target_path} tidak cocok dengan format tujuan {to}."
        ));
    }

    let converted = match webserver_convert::convert_detailed(&from, &to, &form.content) {
        Ok(conversion) => conversion.text,
        Err(message) => return failure(message),
    };

    let ok = server_modules::write_config(&target_path, &converted).await;
    tracing::info!(actor = %actor(&session), from, to, target_path, ok, "webserver convert apply");

    Ok(Json(ConvertApplyResponse {
        ok,
        message: if ok {
            format!(
                "Konversi {from} ke {to} tersimpan ke {target_path} setelah validasi. Backup konfigurasi lama disimpan otomatis."
            )
        } else {
            "Validasi konfigurasi tujuan gagal. Perubahan dibatalkan (rollback).".to_string()
        },
    }))
}
