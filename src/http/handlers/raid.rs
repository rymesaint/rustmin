use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{raid, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let arrays = raid::arrays();
    let mut details = Vec::new();
    for array in &arrays {
        if let Some(detail) = raid::detail(&array.path).await {
            details.push(detail);
        }
    }
    let scan = raid::scan().await;

    inertia::render(
        "LinuxRaid",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            arrays,
            details,
            scan,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateRaidForm {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub level: String,
    pub devices: Vec<String>,
    pub spares: Vec<String>,
}

fn clean_devices(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|value| value.split(['\n', ',', ' ']))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

pub async fn create(session: Session, Valid(form): Valid<CreateRaidForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let level = form.level.trim().to_lowercase();
    let devices = clean_devices(&form.devices);
    let spares = clean_devices(&form.spares);

    if !raid::valid_array_name(&name)
        || !raid::valid_level(&level)
        || devices.len() < raid::min_devices(&level)
        || !devices.iter().chain(spares.iter()).all(|dev| raid::valid_device(dev))
    {
        invalid!(name => "Nama, level, atau daftar perangkat tidak valid.");
    }

    let ok = raid::create(&name, &level, &devices, &spares).await;
    tracing::info!(actor = %actor(&session), name, level, count = devices.len(), spares = spares.len(), ok, "raid create");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("Array {name} ({level}) dibuat dan mulai disinkronkan."),
        )),
        false => invalid!(name => "Pembuatan array gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ArrayForm {
    #[validate(required)]
    pub array: String,
}

pub async fn stop(session: Session, Valid(form): Valid<ArrayForm>) -> laravel::Result<Redirect> {
    let array = form.array.trim().to_string();
    if raid::array_path(&array).is_none() {
        invalid!(array => "Nama array tidak valid.");
    }

    let ok = raid::stop(&array).await;
    tracing::info!(actor = %actor(&session), array, ok, "raid stop");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Array {array} dihentikan."))),
        false => invalid!(array => "Penghentian array gagal."),
    }
}

pub async fn assemble(session: Session) -> laravel::Result<Redirect> {
    let ok = raid::assemble().await;
    tracing::info!(actor = %actor(&session), ok, "raid assemble");
    match ok {
        true => Ok(Redirect::back().with("status", "Array dari konfigurasi mdadm dirakit.")),
        false => Ok(Redirect::back().with("status", "Perakitan array gagal atau tidak ada yang ditemukan.")),
    }
}

pub async fn save_config(session: Session) -> laravel::Result<Redirect> {
    let ok = raid::save_config().await;
    tracing::info!(actor = %actor(&session), ok, "raid save config");
    match ok {
        true => Ok(Redirect::back().with("status", "/etc/mdadm/mdadm.conf diperbarui.")),
        false => Ok(Redirect::back().with("status", "Penyimpanan konfigurasi gagal (tidak ada array aktif).")),
    }
}
