use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{lvm, system};

fn actor(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (pvs, vgs, lvs) = tokio::join!(
        lvm::physical_volumes(),
        lvm::volume_groups(),
        lvm::logical_volumes(),
    );

    inertia::render(
        "Lvm",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            pvs,
            vgs,
            lvs,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct DevicesForm {
    pub devices: Vec<String>,
}

fn clean_devices(values: &[String]) -> Vec<String> {
    values
        .iter()
        .flat_map(|value| value.split(['\n', ',', ' ']))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

pub async fn pvcreate(session: Session, Valid(form): Valid<DevicesForm>) -> laravel::Result<Redirect> {
    let devices = clean_devices(&form.devices);
    if devices.is_empty() || devices.iter().any(|dev| !lvm::valid_device(dev)) {
        invalid!(devices => "Daftar perangkat tidak valid.");
    }

    let ok = lvm::pvcreate(&devices).await;
    tracing::info!(actor = %actor(&session), count = devices.len(), ok, "lvm pvcreate");
    match ok {
        true => Ok(Redirect::back().with("status", "Physical volume dibuat.")),
        false => invalid!(devices => "Pembuatan PV gagal (perangkat mungkin sudah ada tanda tangan filesystem, atau sedang dipakai)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct VgCreateForm {
    #[validate(required)]
    pub name: String,
    pub devices: Vec<String>,
}

pub async fn vgcreate(session: Session, Valid(form): Valid<VgCreateForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let devices = clean_devices(&form.devices);
    if !lvm::valid_name(&name) || devices.is_empty() || devices.iter().any(|dev| !lvm::valid_device(dev)) {
        invalid!(name => "Nama VG atau perangkat tidak valid.");
    }

    let ok = lvm::vgcreate(&name, &devices).await;
    tracing::info!(actor = %actor(&session), name, count = devices.len(), ok, "lvm vgcreate");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Volume group {name} dibuat."))),
        false => invalid!(name => "Pembuatan VG gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct LvCreateForm {
    #[validate(required)]
    pub vg: String,
    #[validate(required)]
    pub name: String,
    pub size_mb: Option<String>,
    pub percent: Option<String>,
}

pub async fn lvcreate(session: Session, Valid(form): Valid<LvCreateForm>) -> laravel::Result<Redirect> {
    let vg = form.vg.trim().to_string();
    let name = form.name.trim().to_string();
    let size_mb = form.size_mb.unwrap_or_default().trim().to_string();
    let percent = form.percent.unwrap_or_default().trim().to_string();

    if !lvm::valid_name(&vg) || !lvm::valid_name(&name) {
        invalid!(name => "Nama VG atau LV tidak valid.");
    }

    let ok = if !size_mb.is_empty() {
        lvm::lvcreate_size(&vg, &name, &size_mb).await
    } else if !percent.is_empty() {
        lvm::lvcreate_percent(&vg, &name, &percent).await
    } else {
        false
    };
    tracing::info!(actor = %actor(&session), vg, name, ok, "lvm lvcreate");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Logical volume /dev/{vg}/{name} dibuat."))),
        false => invalid!(name => "Pembuatan LV gagal (isi ukuran MB atau persen ruang bebas)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct LvForm {
    #[validate(required)]
    pub vg: String,
    #[validate(required)]
    pub name: String,
    pub size_mb: Option<String>,
}

pub async fn lvremove(session: Session, Valid(form): Valid<LvForm>) -> laravel::Result<Redirect> {
    let vg = form.vg.trim().to_string();
    let name = form.name.trim().to_string();
    if !lvm::valid_name(&vg) || !lvm::valid_name(&name) {
        invalid!(name => "Nama VG atau LV tidak valid.");
    }

    let ok = lvm::lvremove(&vg, &name).await;
    tracing::info!(actor = %actor(&session), vg, name, ok, "lvm lvremove");
    match ok {
        true => Ok(Redirect::back().with("status", format!("LV /dev/{vg}/{name} dihapus."))),
        false => invalid!(name => "Penghapusan LV gagal."),
    }
}

pub async fn lvextend(session: Session, Valid(form): Valid<LvForm>) -> laravel::Result<Redirect> {
    let vg = form.vg.trim().to_string();
    let name = form.name.trim().to_string();
    let size_mb = form.size_mb.unwrap_or_default().trim().to_string();
    if !lvm::valid_name(&vg) || !lvm::valid_name(&name) || lvm::parse_size_mb(&size_mb).is_none() {
        invalid!(size_mb => "Nama LV atau tambahan ukuran tidak valid.");
    }

    let ok = lvm::lvextend(&vg, &name, &size_mb).await;
    tracing::info!(actor = %actor(&session), vg, name, size_mb, ok, "lvm lvextend");
    match ok {
        true => Ok(Redirect::back().with("status", format!("LV /dev/{vg}/{name} diperbesar {size_mb} MB. Resize filesystem-nya secara manual (resize2fs/xfs_growfs)."))),
        false => invalid!(size_mb => "Perbesaran LV gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct VgForm {
    #[validate(required)]
    pub name: String,
}

pub async fn vgremove(session: Session, Valid(form): Valid<VgForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    if !lvm::valid_name(&name) {
        invalid!(name => "Nama VG tidak valid.");
    }

    let ok = lvm::vgremove(&name).await;
    tracing::info!(actor = %actor(&session), name, ok, "lvm vgremove");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Volume group {name} dihapus."))),
        false => invalid!(name => "Penghapusan VG gagal (masih ada LV?)."),
    }
}
