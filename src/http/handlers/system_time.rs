use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{system, system_time};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let status = system_time::status().await;

    inertia::render(
        "SystemTime",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            status,
            timezones => system_time::timezones(),
            servers => system_time::read_servers(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct SetDatetimeForm {
    #[validate(required)]
    pub datetime: String,
}

pub async fn set_datetime(session: Session, Valid(form): Valid<SetDatetimeForm>) -> laravel::Result<Redirect> {
    let datetime = form.datetime.trim().to_string();
    if !system_time::valid_datetime(&datetime) {
        invalid!(datetime => "Format waktu tidak valid (YYYY-MM-DD HH:MM).");
    }

    let ok = system_time::set_datetime(&datetime).await;
    tracing::info!(actor = %actor(&session), datetime, ok, "time set datetime");
    match ok {
        true => Ok(Redirect::back().with("status", "Waktu sistem diubah.")),
        false => invalid!(datetime => "Perubahan waktu gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SetTimezoneForm {
    #[validate(required)]
    pub timezone: String,
}

pub async fn set_timezone(session: Session, Valid(form): Valid<SetTimezoneForm>) -> laravel::Result<Redirect> {
    let timezone = form.timezone.trim().to_string();
    if !system_time::valid_zone(&timezone) {
        invalid!(timezone => "Zona waktu tidak ditemukan.");
    }

    let ok = system_time::set_timezone(&timezone).await;
    tracing::info!(actor = %actor(&session), timezone, ok, "time set timezone");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Zona waktu diubah ke {timezone}."))),
        false => invalid!(timezone => "Perubahan zona waktu gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SetNtpForm {
    pub enabled: Option<bool>,
}

pub async fn set_ntp(session: Session, Valid(form): Valid<SetNtpForm>) -> laravel::Result<Redirect> {
    let enabled = form.enabled.unwrap_or(false);
    let ok = system_time::set_ntp(enabled).await;
    tracing::info!(actor = %actor(&session), enabled, ok, "time set ntp");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if enabled {
                "Sinkronisasi NTP diaktifkan."
            } else {
                "Sinkronisasi NTP dimatikan."
            },
        )),
        false => Ok(Redirect::back().with("status", "Perubahan NTP gagal.")),
    }
}

pub async fn sync_now(session: Session) -> laravel::Result<Redirect> {
    let output = system_time::sync_now().await;
    tracing::info!(actor = %actor(&session), "time sync now");

    Ok(Redirect::back().with(
        "status",
        if output.is_empty() {
            "Sinkronisasi diminta. Periksa status sinkronisasi di atas.".to_string()
        } else {
            format!("Sinkronisasi diminta: {output}")
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct ServersForm {
    pub servers: Vec<String>,
}

pub async fn apply_servers(session: Session, Valid(form): Valid<ServersForm>) -> laravel::Result<Redirect> {
    let servers: Vec<String> = form
        .servers
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();

    if servers.is_empty() || servers.iter().any(|server| !system_time::valid_server(server)) {
        invalid!(servers => "Daftar server waktu tidak valid.");
    }

    let ok = system_time::write_servers(&servers).await;
    tracing::info!(actor = %actor(&session), count = servers.len(), ok, "time servers apply");
    match ok {
        true => Ok(Redirect::back().with("status", "Server waktu disimpan dan systemd-timesyncd dimulai ulang.")),
        false => invalid!(servers => "Penyimpanan server waktu gagal."),
    }
}
