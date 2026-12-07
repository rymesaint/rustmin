use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{logrotate, system};

#[laravel::query]
#[derive(Serialize)]
pub struct LogrotateFilters {
    pub file: Option<String>,
}

pub async fn show(session: Session, Query(filters): Query<LogrotateFilters>) -> Page {
    let configs = logrotate::list();
    let selected = filters
        .file
        .clone()
        .filter(|name| logrotate::valid_name(name) && configs.iter().any(|c| &c.name == name))
        .or_else(|| configs.first().map(|c| c.name.clone()));

    let content = selected.as_deref().map(logrotate::content).unwrap_or_default();

    inertia::render(
        "Logrotate",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            configs,
            selected,
            content,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveConfig {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub content: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NamedConfig {
    #[validate(required)]
    pub name: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn save(session: Session, Valid(form): Valid<SaveConfig>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !logrotate::valid_name(&name) {
        invalid!(name => "Nama file konfigurasi tidak valid.");
    }

    let ok = logrotate::save(&name, &form.content).await;
    tracing::info!(actor = %actor(&session), target = %name, ok, "logrotate save");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("Konfigurasi {name} disimpan setelah validasi logrotate."),
        )),
        false => invalid!(content => "Validasi logrotate gagal. Periksa isi konfigurasi."),
    }
}

pub async fn rotate(session: Session, Valid(form): Valid<NamedConfig>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !logrotate::valid_name(&name) {
        invalid!(name => "Nama file konfigurasi tidak valid.");
    }

    let ok = logrotate::rotate(&name).await;
    tracing::info!(actor = %actor(&session), target = %name, ok, "logrotate rotate");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Rotasi {name} dijalankan."))),
        false => invalid!(name => "Rotasi gagal dijalankan."),
    }
}

pub async fn remove(session: Session, Valid(form): Valid<NamedConfig>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !logrotate::valid_name(&name) {
        invalid!(name => "Nama file konfigurasi tidak valid.");
    }

    let ok = logrotate::remove(&name).await;
    tracing::info!(actor = %actor(&session), target = %name, ok, "logrotate remove");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Konfigurasi {name} dihapus."))),
        false => invalid!(name => "Penghapusan konfigurasi gagal."),
    }
}
