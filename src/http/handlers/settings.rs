use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use serde::Serialize;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::config::services::{Panel, Webmin};
use crate::services::{settings, system};

pub async fn show(session: Session, panel: Section<Panel>, webmin: Section<Webmin>) -> Page {
    let vhost = settings::vhost_info().await;

    inertia::render(
        "Settings",
        props! {
            user => session.get::<String>("webmin_user").unwrap_or_default(),
            hostname => system::hostname(),
            panel => PanelProps {
                server_host: panel.server_host.clone(),
                server_port: panel.server_port.clone(),
                app_url: panel.app_url.clone(),
                log_level: panel.log_level.clone(),
                session_lifetime: panel.session_lifetime.clone(),
            },
            webmin_url => webmin.url.clone(),
            ip_allowlist => settings::ip_allowlist().await,
            password_min_length => settings::password_min_length().await,
            require_current_password => settings::require_current_password().await,
            require_2fa => settings::require_2fa().await,
            totp_users => settings::totp_users().await,
            vhost => VhostProps {
                cert_path: vhost.cert_path,
                cert_expiry: vhost.cert_expiry,
                protocols: vhost.protocols,
                max_body: vhost.max_body,
                server_name: vhost.server_name,
            },
        },
    )
}

#[derive(Serialize)]
struct PanelProps {
    server_host: String,
    server_port: String,
    app_url: String,
    log_level: String,
    session_lifetime: String,
}

#[derive(Serialize)]
struct VhostProps {
    cert_path: String,
    cert_expiry: String,
    protocols: Vec<String>,
    max_body: String,
    server_name: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

fn flag(value: &Option<String>) -> bool {
    matches!(value.as_deref(), Some("1" | "true" | "True"))
}

#[laravel::input]
#[validate(anyone)]
pub struct IpChange {
    #[validate(required)]
    pub entry: String,
}

pub async fn ip_add(session: Session, Valid(form): Valid<IpChange>) -> laravel::Result<Redirect> {
    let entry = form.entry.trim().to_string();

    if !settings::valid_ip_entry(&entry) {
        invalid!(entry => "Masukkan alamat IP atau CIDR yang valid, misalnya 203.0.113.8 atau 203.0.113.0/24.");
    }

    let mut list = settings::ip_allowlist().await;
    if !list.contains(&entry) {
        list.push(entry.clone());
    }

    settings::set_ip_allowlist(&list).await?;
    tracing::info!(actor = %actor(&session), entry, "ip allow add");

    Ok(Redirect::back().with("status", "IP ditambahkan ke allowlist."))
}

pub async fn ip_remove(session: Session, Valid(form): Valid<IpChange>) -> laravel::Result<Redirect> {
    let entry = form.entry.trim().to_string();
    let list: Vec<String> = settings::ip_allowlist()
        .await
        .into_iter()
        .filter(|item| item != &entry)
        .collect();

    settings::set_ip_allowlist(&list).await?;
    tracing::info!(actor = %actor(&session), entry, "ip allow remove");

    Ok(Redirect::back().with("status", "IP dihapus dari allowlist."))
}

#[laravel::input]
#[validate(anyone)]
pub struct PasswordPolicy {
    pub min_length: usize,
    pub require_current: Option<String>,
}

pub async fn password_policy(
    session: Session,
    Valid(form): Valid<PasswordPolicy>,
) -> laravel::Result<Redirect> {
    if !(6..=64).contains(&form.min_length) {
        invalid!(min_length => "Panjang minimal password harus antara 6 dan 64 karakter.");
    }

    settings::set_password_min_length(form.min_length).await?;
    settings::set_require_current(flag(&form.require_current)).await?;

    tracing::info!(actor = %actor(&session), min_length = form.min_length, "password policy");

    Ok(Redirect::back().with("status", "Kebijakan password diperbarui."))
}

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactor {
    pub enabled: Option<String>,
}

pub async fn two_factor(session: Session, Valid(form): Valid<TwoFactor>) -> laravel::Result<Redirect> {
    let enabled = flag(&form.enabled);
    let username = actor(&session);

    if enabled && !settings::user_has_totp(&username).await {
        invalid!(enabled => "Akun kamu belum mengaktifkan 2FA. Aktifkan dulu di pengaturan akun server, baru wajibkan untuk semua.");
    }

    settings::set_require_2fa(enabled).await?;
    tracing::info!(actor = %username, enabled, "require 2fa");

    Ok(Redirect::back().with(
        "status",
        if enabled {
            "Semua login kini wajib 2FA untuk akun yang memilikinya; akun tanpa 2FA akan ditolak."
        } else {
            "Kewajiban 2FA dimatikan."
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct EnvChange {
    #[validate(required)]
    pub key: String,
    #[validate(required)]
    pub value: String,
}

pub async fn env_set(session: Session, Valid(form): Valid<EnvChange>) -> laravel::Result<Redirect> {
    let key = form.key.trim().to_string();
    let value = form.value.trim().to_string();

    let valid = match key.as_str() {
        "LOG_LEVEL" => matches!(value.as_str(), "error" | "warn" | "info" | "debug" | "trace"),
        "SESSION_LIFETIME" => value
            .parse::<u32>()
            .is_ok_and(|minutes| (5..=10080).contains(&minutes)),
        "APP_URL" => {
            value.starts_with("https://")
                && !value.contains(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ';' || c == '$')
        }
        _ => false,
    };

    if !valid {
        invalid!(value => "Nilai tidak valid untuk pengaturan ini.");
    }

    let started = settings::env_set(&key, &value).await;
    tracing::info!(actor = %actor(&session), key, started, "env setting");

    match started {
        // The helper restarts the panel service, so this response may be cut short.
        true => Ok(Redirect::back().with("status", "Pengaturan disimpan. Panel restart.")),
        false => invalid!(value => "Penyimpanan pengaturan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PortChange {
    pub port: u16,
}

pub async fn panel_port(session: Session, Valid(form): Valid<PortChange>) -> laravel::Result<Redirect> {
    if !(1025..=65535).contains(&form.port) || form.port == 8443 {
        invalid!(port => "Port harus antara 1025 dan 65535, dan tidak boleh 8443 (panel sistem).");
    }

    let started = settings::panel_port(form.port).await;
    tracing::info!(actor = %actor(&session), port = form.port, started, "panel port");

    match started {
        true => Ok(Redirect::back().with(
            "status",
            format!("Port panel diubah ke {}. Nginx dan panel restart.", form.port),
        )),
        false => invalid!(port => "Perubahan port gagal (port mungkin sedang digunakan)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct TlsChange {
    #[validate(required)]
    pub protocols: String,
}

pub async fn tls(session: Session, Valid(form): Valid<TlsChange>) -> laravel::Result<Redirect> {
    let protocols: Vec<String> = form
        .protocols
        .split_whitespace()
        .map(str::to_string)
        .collect();

    if protocols.is_empty() || protocols.iter().any(|p| p != "TLSv1.2" && p != "TLSv1.3") {
        invalid!(protocols => "Pilih minimal satu protokol: TLSv1.2 dan/atau TLSv1.3.");
    }

    let ok = settings::tls_set(&protocols).await;
    tracing::info!(actor = %actor(&session), ok, "tls protocols");

    match ok {
        true => Ok(Redirect::back().with("status", "Protokol TLS diperbarui dan nginx dimuat ulang.")),
        false => invalid!(protocols => "Perubahan TLS gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct VhostChange {
    #[validate(required)]
    pub max_body: String,
}

pub async fn vhost(session: Session, Valid(form): Valid<VhostChange>) -> laravel::Result<Redirect> {
    let value = form.max_body.trim().to_lowercase();

    let valid = value.len() >= 2
        && value[..value.len() - 1].chars().all(|c| c.is_ascii_digit())
        && matches!(value.chars().last(), Some('k' | 'm' | 'g'));

    if !valid {
        invalid!(max_body => "Format tidak valid. Contoh: 1m, 10m, 100m.");
    }

    let ok = settings::vhost_body_size(&value).await;
    tracing::info!(actor = %actor(&session), max_body = value, ok, "vhost body size");

    match ok {
        true => Ok(Redirect::back().with("status", "Ukuran body maksimum diperbarui dan nginx dimuat ulang.")),
        false => invalid!(max_body => "Perubahan ukuran body gagal."),
    }
}
