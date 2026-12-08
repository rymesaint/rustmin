use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{system, virtual_servers as vs, virtualmin};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

#[laravel::query]
#[derive(Serialize)]
pub struct VsFilters {
    pub domain: Option<String>,
}

pub async fn show(session: Session, Query(filters): Query<VsFilters>) -> Page {
    let requested = filters.domain.clone().filter(|domain| vs::valid_domain(domain));

    let (domains, native_names) = tokio::join!(virtualmin::domains(), vs::native_domains());

    let mut all_domains = native_names.clone();
    for name in &domains.names {
        if !all_domains.contains(name) {
            all_domains.push(name.clone());
        }
    }
    let selected = match &requested {
        Some(domain) if all_domains.contains(domain) => domain.clone(),
        _ => all_domains.first().cloned().unwrap_or_default(),
    };

    vs::spawn_info_warmup(domains.names.clone());

    // Hanya data esensial untuk render awal. Data per-tab (SSL/DNS/Web/Apps)
    // dimuat malas oleh frontend lewat endpoint *-data saat tab dibuka,
    // supaya pergantian domain tidak menunggu panggilan CLI per tab.
    let (info, features) = if selected.is_empty() {
        (None, vs::features().await)
    } else {
        tokio::join!(vs::info(&selected), vs::features())
    };

    let disk_usage = match &info {
        Some(info) if info.domain == selected => vs::disk_cached(&info.username).await,
        _ => None,
    };
    inertia::render(
        "VirtualServers",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            domains => all_domains,
            domainsAvailable => domains.available || !native_names.is_empty(),
            selected,
            info,
            features,
            watchedPhpIni => vs::WATCHED_PHP_INI,
            diskUsage => disk_usage,
            nginxPath => vs::nginx_path(&selected),
            webservers => vs::webserver_statuses(),
            activeWebserver => vs::active_webserver(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct MigrateLiveForm {
    #[validate(required)]
    pub domain: String,
    pub webserver: Option<String>,
    pub dry_run: Option<String>,
}

pub async fn migrate_live(
    session: Session,
    Valid(form): Valid<MigrateLiveForm>,
) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_lowercase();
    let webserver = form.webserver.unwrap_or_default().trim().to_lowercase();
    let dry_run = matches!(form.dry_run.as_deref(), Some("1" | "true" | "True"));

    if !vs::valid_domain(&domain) {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Nama domain tidak valid.".to_string(),
        }));
    }

    let started = vs::migrate_domain(&domain, &webserver, dry_run).await;
    tracing::info!(actor = %actor(&session), domain, webserver, dry_run, started, "vserver migrate");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            if dry_run {
                "Dry-run migrasi dimulai di background.".to_string()
            } else {
                "Migrasi dimulai di background.".to_string()
            }
        } else {
            "Migrasi gagal dimulai. Periksa domain lalu coba lagi.".to_string()
        },
    }))
}

#[derive(Serialize)]
pub struct LiveResponse {
    pub started: bool,
    pub message: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateLiveForm {
    #[validate(required)]
    pub kind: String,
    #[validate(required)]
    pub domain: String,
    pub user: Option<String>,
    pub password: Option<String>,
    pub parent: Option<String>,
    pub target: Option<String>,
    pub alias_mode: Option<String>,
    pub desc: Option<String>,
    pub ip: Option<String>,
    pub webserver: Option<String>,
    pub features: Option<Vec<String>>,
}

pub async fn create_live(session: Session, Valid(form): Valid<CreateLiveForm>) -> laravel::Result<Json<LiveResponse>> {
    let kind = form.kind.trim().to_lowercase();
    let domain = form.domain.trim().to_lowercase();
    let user = form.user.unwrap_or_default().trim().to_string();
    let password = form.password.unwrap_or_default();
    let parent = form.parent.unwrap_or_default().trim().to_string();
    let target = form.target.unwrap_or_default().trim().to_string();
    let alias_mode = form.alias_mode.unwrap_or_default().trim().to_lowercase();
    let desc = form.desc.unwrap_or_default();
    let ip = form.ip.unwrap_or_default().trim().to_string();
    let webserver = form.webserver.unwrap_or_default().trim().to_lowercase();
    let features: Vec<String> = form
        .features
        .unwrap_or_default()
        .iter()
        .map(|f| f.trim().to_lowercase())
        .filter(|f| vs::valid_feature(f))
        .collect();

    if !vs::valid_domain(&domain) {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Nama domain tidak valid.".to_string(),
        }));
    }

    let started = match kind.as_str() {
        "top" => {
            if !vs::valid_user(&user) || password.len() < 8 {
                return Ok(Json(LiveResponse {
                    started: false,
                    message: "Username tidak valid atau password kurang dari 8 karakter.".to_string(),
                }));
            }
            vs::create_top(&domain, &user, &password, &desc, &features, &ip, &webserver).await
        }
        "subserver" => {
            let started = vs::create_subserver(&parent, &domain, &features, &webserver).await;
            if started {
                virtualmin::invalidate_cache();
                vs::invalidate_info(&[&domain]);
            }
            started
        }
        "subdomain" => {
            let started = vs::create_subdomain(&parent, &domain, &features, &webserver).await;
            if started {
                virtualmin::invalidate_cache();
                vs::invalidate_info(&[&domain]);
            }
            started
        }
        "alias" => {
            let started = vs::create_alias(&target, &domain, &alias_mode).await;
            if started {
                virtualmin::invalidate_cache();
                vs::invalidate_info(&[&domain]);
            }
            started
        }
        _ => false,
    };

    tracing::info!(actor = %actor(&session), kind, domain, started, "vserver create");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            "Pembuatan virtual server dimulai di background.".to_string()
        } else {
            "Pembuatan gagal dimulai. Periksa isian lalu coba lagi.".to_string()
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct CloneLiveForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub new_domain: String,
    #[validate(required)]
    pub new_user: String,
    pub password: Option<String>,
    pub ip: Option<String>,
}

pub async fn clone_live(session: Session, Valid(form): Valid<CloneLiveForm>) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_lowercase();
    let new_domain = form.new_domain.trim().to_lowercase();
    let new_user = form.new_user.trim().to_string();
    let password = form.password.unwrap_or_default();
    let ip = form.ip.unwrap_or_default().trim().to_string();

    if !vs::valid_domain(&domain) || !vs::valid_domain(&new_domain) || !vs::valid_user(&new_user) {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Domain atau user baru tidak valid.".to_string(),
        }));
    }

    let started = vs::clone(&domain, &new_domain, &new_user, &password, &ip).await;
    if started {
        virtualmin::invalidate_cache();
        vs::invalidate_info(&[&new_domain]);
    }
    tracing::info!(actor = %actor(&session), domain, new_domain, started, "vserver clone");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            "Clone dimulai di background.".to_string()
        } else {
            "Clone gagal dimulai.".to_string()
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct ServerActionForm {
    #[validate(required)]
    pub action: String,
    #[validate(required)]
    pub domain: String,
    pub new_domain: Option<String>,
    pub ip: Option<String>,
    pub confirm_domain: Option<String>,
}

pub async fn action(session: Session, Valid(form): Valid<ServerActionForm>) -> laravel::Result<Redirect> {
    let action = form.action.trim().to_lowercase();
    let domain = form.domain.trim().to_lowercase();
    let new_domain = form.new_domain.unwrap_or_default().trim().to_lowercase();
    let ip = form.ip.unwrap_or_default().trim().to_string();

    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = match action.as_str() {
        "rename" => vs::rename(&domain, &new_domain).await,
        "set-ip" => vs::set_ip(&domain, &ip).await,
        "enable" => vs::enable(&domain).await,
        "disable" => vs::disable(&domain).await,
        "selfsigned" => vs::self_signed(&domain).await,
        _ => false,
    };

    if ok {
        vs::invalidate_info(&[&domain, &new_domain]);
        if action == "rename" {
            virtualmin::invalidate_cache();
        }
    }
    tracing::info!(actor = %actor(&session), domain, action, ok, "vserver action");

    let message = if ok {
        match action.as_str() {
            "rename" => format!("Domain diganti menjadi {new_domain}."),
            "set-ip" => "Alamat IP virtual server diperbarui.".to_string(),
            "enable" => format!("Virtual server {domain} diaktifkan kembali."),
            "disable" => format!("Virtual server {domain} dinonaktifkan sementara."),
            "selfsigned" => "Sertifikat self-signed digenerate ulang.".to_string(),
            _ => "Berhasil.".to_string(),
        }
    } else {
        "Perintah gagal dijalankan. Lihat log Virtualmin untuk detailnya.".to_string()
    };

    match ok {
        true => Ok(Redirect::to(format!(
            "/virtualservers?domain={}",
            if action == "rename" { &new_domain } else { &domain }
        ))
        .with("status", message)),
        false => invalid!(domain => message),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteLiveForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub confirm_domain: String,
}

pub async fn delete_live(session: Session, Valid(form): Valid<DeleteLiveForm>) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_lowercase();
    if !vs::valid_domain(&domain) || form.confirm_domain.trim().to_lowercase() != domain {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Konfirmasi nama domain tidak cocok.".to_string(),
        }));
    }

    let started = vs::start_delete(&domain).await;
    if started {
        virtualmin::invalidate_cache();
        vs::invalidate_info(&[&domain]);
    }
    tracing::info!(actor = %actor(&session), domain, started, "vserver delete");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            "Penghapusan dimulai di background.".to_string()
        } else {
            "Penghapusan gagal dimulai.".to_string()
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct CertForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub cert: String,
    pub key: Option<String>,
    pub chain: Option<String>,
    pub use_newkey: Option<bool>,
}

pub async fn install_cert(session: Session, Valid(form): Valid<CertForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let chain = form.chain.unwrap_or_default();
    let key = form.key.unwrap_or_default();
    let use_newkey = form.use_newkey.unwrap_or(false);

    if !vs::valid_domain(&domain)
        || (!use_newkey && !vs::valid_pem_pair(&form.cert, &key))
        || (use_newkey && !vs::valid_cert_only(&form.cert))
    {
        invalid!(domain => "Domain atau pasangan sertifikat/kunci tidak valid.");
    }

    let ok = if use_newkey {
        vs::install_cert_newkey(&domain, &form.cert).await
    } else {
        vs::install_cert(&domain, &form.cert, &key, &chain).await
    };
    tracing::info!(actor = %actor(&session), domain, ok, "vserver install cert");

    match ok {
        true => Ok(Redirect::back().with("status", "Sertifikat SSL dipasang.")),
        false => invalid!(domain => "Pemasangan sertifikat gagal (format atau pasangan kunci tidak cocok)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CertPathsForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub cert_path: String,
    pub key_path: Option<String>,
    pub chain_path: Option<String>,
    pub use_newkey: Option<bool>,
}

pub async fn install_cert_paths(session: Session, Valid(form): Valid<CertPathsForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let cert_path = form.cert_path.trim().to_string();
    let key_path = form.key_path.unwrap_or_default().trim().to_string();
    let chain_path = form.chain_path.unwrap_or_default().trim().to_string();
    let use_newkey = form.use_newkey.unwrap_or(false);

    if !vs::valid_domain(&domain)
        || !vs::valid_cert_path(&cert_path)
        || (!use_newkey && !vs::valid_cert_path(&key_path))
        || (!chain_path.is_empty() && !vs::valid_cert_path(&chain_path))
    {
        invalid!(domain => "Domain atau path file sertifikat/kunci tidak valid.");
    }

    let ok = if use_newkey {
        vs::install_cert_path_newkey(&domain, &cert_path).await
    } else {
        vs::install_cert_paths(&domain, &cert_path, &key_path, &chain_path).await
    };
    tracing::info!(actor = %actor(&session), domain, ok, "vserver install cert paths");
    match ok {
        true => Ok(Redirect::back().with("status", "Sertifikat SSL dipasang dari file server.")),
        false => {
            invalid!(domain => "Pemasangan sertifikat dari file gagal (file tidak ditemukan atau format tidak cocok).")
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CertUploadForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required, max_kilobytes(256))]
    pub cert_file: laravel::http::UploadedFile,
    #[validate(max_kilobytes(256))]
    pub key_file: Option<laravel::http::UploadedFile>,
    #[validate(max_kilobytes(256))]
    pub chain_file: Option<laravel::http::UploadedFile>,
    pub use_newkey: Option<bool>,
}

pub async fn install_cert_upload(session: Session, Valid(form): Valid<CertUploadForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();

    let cert = match form.cert_file.bytes().await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(_) => {
            invalid!(domain => "File sertifikat tidak dapat dibaca.");
        }
    };
    let use_newkey = form.use_newkey.unwrap_or(false);
    let key = match &form.key_file {
        Some(file) => match file.bytes().await {
            Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Err(_) => String::new(),
        },
        None => String::new(),
    };
    let chain = match form.chain_file {
        Some(file) => match file.bytes().await {
            Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Err(_) => String::new(),
        },
        None => String::new(),
    };

    if !vs::valid_domain(&domain)
        || (!use_newkey && !vs::valid_pem_pair(&cert, &key))
        || (use_newkey && !vs::valid_cert_only(&cert))
    {
        invalid!(domain => "Domain atau pasangan sertifikat/kunci tidak valid.");
    }

    let ok = if use_newkey {
        vs::install_cert_newkey(&domain, &cert).await
    } else {
        vs::install_cert(&domain, &cert, &key, &chain).await
    };
    tracing::info!(actor = %actor(&session), domain, ok, "vserver install cert upload");
    match ok {
        true => Ok(Redirect::back().with("status", "Sertifikat SSL dipasang dari file yang diunggah.")),
        false => invalid!(domain => "Pemasangan sertifikat gagal (format atau pasangan kunci tidak cocok)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RemoveCertForm {
    #[validate(required)]
    pub domain: String,
}

pub async fn remove_cert(session: Session, Valid(form): Valid<RemoveCertForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = vs::remove_cert(&domain).await;
    tracing::info!(actor = %actor(&session), domain, ok, "vserver remove cert");
    match ok {
        true => Ok(Redirect::back().with("status", "Sertifikat SSL virtual server ini dihapus.")),
        false => invalid!(domain => "Penghapusan sertifikat gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GenerateCertForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub mode: String,
    pub org: Option<String>,
    pub unit: Option<String>,
    pub country: Option<String>,
    pub state: Option<String>,
    pub locality: Option<String>,
    pub email: Option<String>,
    pub cn: Option<String>,
    pub sha2: Option<bool>,
    pub ec: Option<bool>,
}

pub async fn generate_cert(session: Session, Valid(form): Valid<GenerateCertForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let csr = form.mode.trim().to_lowercase() == "csr";
    let fields = vs::CertFields {
        org: form.org.unwrap_or_default().trim().to_string(),
        unit: form.unit.unwrap_or_default().trim().to_string(),
        country: form.country.unwrap_or_default().trim().to_string(),
        state: form.state.unwrap_or_default().trim().to_string(),
        locality: form.locality.unwrap_or_default().trim().to_string(),
        email: form.email.unwrap_or_default().trim().to_string(),
        cn: form.cn.unwrap_or_default().trim().to_string(),
        sha2: form.sha2.unwrap_or(false),
        ec: form.ec.unwrap_or(false),
    };

    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = vs::generate_cert(&domain, csr, &fields).await;
    tracing::info!(actor = %actor(&session), domain, csr, ok, "vserver generate cert");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if csr {
                "CSR digenerate. Unduh CSR dari direktori home domain untuk dikirim ke CA."
            } else {
                "Sertifikat self-signed digenerate ulang."
            },
        )),
        false => invalid!(domain => "Pembuatan sertifikat/CSR gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct LetsEncryptForm {
    #[validate(required)]
    pub domain: String,
    pub check_first: Option<bool>,
}

pub async fn letsencrypt_live(
    session: Session,
    Valid(form): Valid<LetsEncryptForm>,
) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_lowercase();
    if !vs::valid_domain(&domain) {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Nama domain tidak valid.".to_string(),
        }));
    }

    let started = vs::start_letsencrypt(&domain, form.check_first.unwrap_or(false)).await;
    tracing::info!(actor = %actor(&session), domain, started, "vserver letsencrypt");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            "Permintaan sertifikat Let's Encrypt dimulai di background.".to_string()
        } else {
            "Permintaan sertifikat gagal dimulai.".to_string()
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct DnsRecordForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub record_type: String,
    pub value: Option<String>,
    pub ttl: Option<u32>,
}

pub async fn dns_add(session: Session, Valid(form): Valid<DnsRecordForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let name = form.name.trim().to_string();
    let record_type = form.record_type.trim().to_uppercase();
    let value = form.value.unwrap_or_default().trim().to_string();
    let ttl = form.ttl.unwrap_or(3600);

    if !vs::valid_domain(&domain)
        || !vs::valid_dns_name(&name)
        || !vs::valid_record_type(&record_type)
        || !vs::valid_record_value(&value)
    {
        invalid!(name => "Isian record DNS tidak valid.");
    }

    let ok = vs::dns_add(&domain, &name, &record_type, &value, ttl).await;
    tracing::info!(actor = %actor(&session), domain, name, record_type, ok, "vserver dns add");
    match ok {
        true => Ok(Redirect::back().with("status", "Record DNS ditambahkan.")),
        false => invalid!(name => "Penambahan record gagal."),
    }
}

pub async fn dns_remove(session: Session, Valid(form): Valid<DnsRecordForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let name = form.name.trim().to_string();
    let record_type = form.record_type.trim().to_uppercase();
    let value = form.value.unwrap_or_default().trim().to_string();

    if !vs::valid_domain(&domain) || !vs::valid_dns_name(&name) || !vs::valid_record_type(&record_type) {
        invalid!(name => "Isian record DNS tidak valid.");
    }

    let ok = vs::dns_remove(&domain, &name, &record_type, &value).await;
    tracing::info!(actor = %actor(&session), domain, name, record_type, ok, "vserver dns remove");
    match ok {
        true => Ok(Redirect::back().with("status", "Record DNS dihapus.")),
        false => invalid!(name => "Penghapusan record gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DnsOptionForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub option: String,
    pub enabled: Option<bool>,
}

pub async fn dns_option(session: Session, Valid(form): Valid<DnsOptionForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let option = form.option.trim().to_lowercase();
    let enabled = form.enabled.unwrap_or(false);

    if !vs::valid_domain(&domain) || !matches!(option.as_str(), "spf" | "dmarc") {
        invalid!(domain => "Opsi DNS tidak valid.");
    }

    let ok = vs::dns_option(&domain, &option, enabled).await;
    tracing::info!(actor = %actor(&session), domain, option, enabled, ok, "vserver dns option");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!(
                "DNS {} {} diterapkan.",
                option.to_uppercase(),
                if enabled { "diaktifkan" } else { "dimatikan" }
            ),
        )),
        false => invalid!(domain => "Perubahan opsi DNS gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ProxyForm {
    #[validate(required)]
    pub domain: String,
    pub url: Option<String>,
}

pub async fn web_proxy(session: Session, Valid(form): Valid<ProxyForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let url = form.url.unwrap_or_default().trim().to_string();
    if !vs::valid_domain(&domain) || (!url.is_empty() && !vs::valid_url(&url)) {
        invalid!(domain => "Domain atau URL proxy tidak valid.");
    }

    let ok = vs::web_proxy(&domain, &url).await;
    tracing::info!(actor = %actor(&session), domain, ok, "vserver web proxy");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if url.is_empty() {
                "Proxy website dimatikan (website lokal aktif).".to_string()
            } else {
                format!("Website memproxy semua request ke {url}.")
            },
        )),
        false => invalid!(domain => "Perubahan proxy gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PhpVersionForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub version: String,
}

pub async fn php_version(session: Session, Valid(form): Valid<PhpVersionForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let version = form.version.trim().to_string();
    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = vs::php_version(&domain, &version).await;
    tracing::info!(actor = %actor(&session), domain, version, ok, "vserver php version");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Versi PHP virtual server menjadi {version}."))),
        false => invalid!(version => "Perubahan versi PHP gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PhpModeForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub mode: String,
    pub fpm_mode: Option<String>,
}

pub async fn php_mode(session: Session, Valid(form): Valid<PhpModeForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let mode = form.mode.trim().to_lowercase();
    let fpm_mode = form.fpm_mode.unwrap_or_default().trim().to_lowercase();
    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = vs::php_mode(&domain, &mode, &fpm_mode).await;
    tracing::info!(actor = %actor(&session), domain, mode, ok, "vserver php mode");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Mode eksekusi PHP menjadi {mode}."))),
        false => invalid!(mode => "Perubahan mode PHP gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PhpLogForm {
    #[validate(required)]
    pub domain: String,
    pub enabled: Option<bool>,
}

pub async fn php_log(session: Session, Valid(form): Valid<PhpLogForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let enabled = form.enabled.unwrap_or(false);
    if !vs::valid_domain(&domain) {
        invalid!(domain => "Nama domain tidak valid.");
    }

    let ok = vs::php_log(&domain, enabled).await;
    tracing::info!(actor = %actor(&session), domain, enabled, ok, "vserver php log");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if enabled {
                "PHP error logging diaktifkan.".to_string()
            } else {
                "PHP error logging dimatikan.".to_string()
            },
        )),
        false => invalid!(domain => "Perubahan PHP error logging gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PhpIniForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub directive: String,
    pub value: Option<String>,
}

pub async fn php_ini_set(session: Session, Valid(form): Valid<PhpIniForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let directive = form.directive.trim().to_string();
    let value = form.value.unwrap_or_default().trim().to_string();
    if !vs::valid_domain(&domain)
        || !vs::valid_php_directive(&directive)
        || (!value.is_empty() && !vs::valid_php_value(&value))
    {
        invalid!(directive => "Direktif atau nilai PHP tidak valid.");
    }

    let ok = vs::php_ini_set(&domain, &directive, &value).await;
    tracing::info!(actor = %actor(&session), domain, directive, ok, "vserver php ini");
    match ok {
        true => Ok(Redirect::back().with("status", format!("{directive} diperbarui."))),
        false => invalid!(directive => "Perubahan php.ini gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RedirectForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub path: String,
    pub dest: Option<String>,
    pub exact: Option<bool>,
}

pub async fn redirect_create(session: Session, Valid(form): Valid<RedirectForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let path = form.path.trim().to_string();
    let dest = form.dest.unwrap_or_default().trim().to_string();
    if !vs::valid_domain(&domain)
        || !vs::valid_redirect_path(&path)
        || !(vs::valid_url(&dest) || vs::valid_redirect_path(&dest))
    {
        invalid!(path => "Path atau tujuan redirect tidak valid.");
    }

    let ok = vs::redirect_create(&domain, &path, &dest, form.exact.unwrap_or(false)).await;
    tracing::info!(actor = %actor(&session), domain, path, ok, "vserver redirect create");
    match ok {
        true => Ok(Redirect::back().with("status", "Redirect ditambahkan.")),
        false => invalid!(path => "Pembuatan redirect gagal."),
    }
}

pub async fn redirect_delete(session: Session, Valid(form): Valid<RedirectForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let path = form.path.trim().to_string();
    if !vs::valid_domain(&domain) || !vs::valid_redirect_path(&path) {
        invalid!(path => "Path redirect tidak valid.");
    }

    let ok = vs::redirect_delete(&domain, &path).await;
    tracing::info!(actor = %actor(&session), domain, path, ok, "vserver redirect delete");
    match ok {
        true => Ok(Redirect::back().with("status", "Redirect dihapus.")),
        false => invalid!(path => "Penghapusan redirect gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DirProxyForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub path: String,
    pub url: Option<String>,
}

pub async fn proxy_create(session: Session, Valid(form): Valid<DirProxyForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let path = form.path.trim().to_string();
    let url = form.url.unwrap_or_default().trim().to_string();
    if !vs::valid_domain(&domain) || !vs::valid_redirect_path(&path) || !vs::valid_url(&url) {
        invalid!(path => "Path atau URL proxy tidak valid.");
    }

    let ok = vs::proxy_create(&domain, &path, &url).await;
    tracing::info!(actor = %actor(&session), domain, path, ok, "vserver dir proxy create");
    match ok {
        true => Ok(Redirect::back().with("status", "Proxy direktori ditambahkan.")),
        false => invalid!(path => "Pembuatan proxy gagal."),
    }
}

pub async fn proxy_delete(session: Session, Valid(form): Valid<DirProxyForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let path = form.path.trim().to_string();
    if !vs::valid_domain(&domain) || !vs::valid_redirect_path(&path) {
        invalid!(path => "Path proxy tidak valid.");
    }

    let ok = vs::proxy_delete(&domain, &path).await;
    tracing::info!(actor = %actor(&session), domain, path, ok, "vserver dir proxy delete");
    match ok {
        true => Ok(Redirect::back().with("status", "Proxy direktori dihapus.")),
        false => invalid!(path => "Penghapusan proxy gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ScriptLiveForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub script_type: String,
    pub path: Option<String>,
    pub db_type: Option<String>,
    pub db_name: Option<String>,
    pub new_db: Option<bool>,
}

pub async fn script_live(session: Session, Valid(form): Valid<ScriptLiveForm>) -> laravel::Result<Json<LiveResponse>> {
    let domain = form.domain.trim().to_lowercase();
    let script_type = form.script_type.trim().to_lowercase();
    let path = form.path.unwrap_or_default().trim().to_string();
    let path = if path.is_empty() { "/".to_string() } else { path };
    let db_type = form.db_type.unwrap_or_default().trim().to_lowercase();
    let db_name = form.db_name.unwrap_or_default().trim().to_string();

    if !vs::valid_domain(&domain) || !vs::valid_script_type(&script_type) || !vs::valid_redirect_path(&path) {
        return Ok(Json(LiveResponse {
            started: false,
            message: "Isian instalasi web app tidak valid.".to_string(),
        }));
    }

    let started = vs::start_script(
        &domain,
        &script_type,
        &path,
        &db_type,
        &db_name,
        form.new_db.unwrap_or(false),
    )
    .await;
    tracing::info!(actor = %actor(&session), domain, script_type, started, "vserver script install");

    Ok(Json(LiveResponse {
        started,
        message: if started {
            "Instalasi web app dimulai di background.".to_string()
        } else {
            "Instalasi gagal dimulai.".to_string()
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct DiskCalcForm {
    #[validate(required)]
    pub domain: String,
}

pub async fn disk_calc(session: Session, Valid(form): Valid<DiskCalcForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_lowercase();
    let Some(info) = vs::info(&domain).await else {
        invalid!(domain => "Virtual server tidak ditemukan.");
    };

    let started = vs::start_disk_calc(&info.username).await;
    tracing::info!(actor = %actor(&session), domain, started, "vserver disk calc");
    match started {
        true => Ok(Redirect::back().with(
            "status",
            "Perhitungan disk usage dimulai di background. Muat ulang halaman beberapa saat lagi.",
        )),
        false => invalid!(domain => "Perhitungan tidak dapat dimulai."),
    }
}

#[derive(Serialize)]
pub struct SslDataResponse {
    pub ssl_info: Option<vs::SslInfo>,
}

pub async fn ssl_data(Query(filters): Query<VsFilters>) -> Json<SslDataResponse> {
    let domain = filters.domain.unwrap_or_default();
    Json(SslDataResponse {
        ssl_info: vs::ssl_info(&domain).await,
    })
}

#[derive(Serialize)]
pub struct DnsDataResponse {
    pub records: Vec<vs::DnsRecord>,
}

pub async fn dns_data(Query(filters): Query<VsFilters>) -> Json<DnsDataResponse> {
    let domain = filters.domain.unwrap_or_default();
    Json(DnsDataResponse {
        records: vs::dns_records(&domain).await,
    })
}

#[derive(Serialize)]
pub struct AppsDataResponse {
    pub scripts: Vec<vs::InstalledScript>,
    pub available_scripts: Vec<vs::AvailableScript>,
}

pub async fn apps_data(Query(filters): Query<VsFilters>) -> Json<AppsDataResponse> {
    let domain = filters.domain.unwrap_or_default();
    let (scripts, available_scripts) = tokio::join!(vs::installed_scripts(&domain), vs::available_scripts());
    Json(AppsDataResponse {
        scripts,
        available_scripts,
    })
}

#[derive(Serialize)]
pub struct WebDataResponse {
    pub redirects: Vec<vs::RedirectInfo>,
    pub proxies: Vec<vs::ProxyInfo>,
    pub php_ini: Vec<(String, String)>,
    pub php_versions: Vec<String>,
    pub nginx_content: String,
}

pub async fn web_data(Query(filters): Query<VsFilters>) -> Json<WebDataResponse> {
    let domain = filters.domain.unwrap_or_default();
    let (redirects, proxies, php_ini, php_versions, nginx_content) = tokio::join!(
        vs::redirects(&domain),
        vs::proxies(&domain),
        vs::php_ini_values(&domain),
        vs::php_versions(&domain),
        vs::nginx_content(&domain),
    );
    Json(WebDataResponse {
        redirects,
        proxies,
        php_ini,
        php_versions,
        nginx_content,
    })
}

#[derive(Serialize)]
pub struct DiskUsageResponse {
    pub updated: u64,
    pub home_bytes: Option<u64>,
    pub public_html_bytes: Option<u64>,
}

pub async fn disk_usage_json(Query(filters): Query<VsFilters>) -> Json<DiskUsageResponse> {
    let domain = filters.domain.unwrap_or_default();
    let usage = match vs::info(&domain).await {
        Some(info) => vs::disk_cached(&info.username).await,
        None => None,
    };

    Json(match usage {
        Some(usage) => DiskUsageResponse {
            updated: usage.updated,
            home_bytes: usage.home_bytes,
            public_html_bytes: usage.public_html_bytes,
        },
        None => DiskUsageResponse {
            updated: 0,
            home_bytes: None,
            public_html_bytes: None,
        },
    })
}

#[laravel::query]
pub struct LogFilters {
    pub domain: Option<String>,
    pub kind: Option<String>,
}

#[derive(Serialize)]
pub struct LogResponse {
    pub kind: String,
    pub text: String,
}

pub async fn logs_json(Query(filters): Query<LogFilters>) -> Json<LogResponse> {
    let domain = filters.domain.unwrap_or_default();
    let kind = filters.kind.unwrap_or_else(|| "access".to_string());
    let text = if kind == "action" {
        vs::action_log(&domain).await
    } else {
        vs::tail_log(&domain, &kind).await
    };

    Json(LogResponse { kind, text })
}

#[laravel::query]
pub struct OpFilters {
    pub op: Option<String>,
}

pub async fn op_log(Query(filters): Query<OpFilters>) -> EventStream {
    let op = filters.op.unwrap_or_else(|| "create".to_string());

    let Some(path) = vs::log_path(&op) else {
        return EventStream::channel(async move |_| Ok(()));
    };
    let pid = vs::pid_path(&op)
        .and_then(|path| crate::services::live_log::read_pid(&path))
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    crate::services::live_log::tail_stream(path, pid, || {})
}
