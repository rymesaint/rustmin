use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{partition, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Partitions",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            disks => partition::disks().await,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct TableForm {
    #[validate(required)]
    pub disk: String,
    #[validate(required)]
    pub label: String,
}

pub async fn create_table(session: Session, Valid(form): Valid<TableForm>) -> laravel::Result<Redirect> {
    let disk = form.disk.trim().to_string();
    let label = form.label.trim().to_lowercase();
    if !partition::valid_disk(&disk) || !matches!(label.as_str(), "gpt" | "msdos") {
        invalid!(disk => "Disk atau label tidak valid.");
    }

    let ok = partition::create_table(&disk, &label).await;
    tracing::info!(actor = %actor(&session), disk, label, ok, "partition table create");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Tabel partisi {label} ditulis ke {disk}."))),
        false => invalid!(disk => "Pembuatan tabel partisi ditolak/gagal (disk berisi filesystem ter-mount?)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CreatePartForm {
    #[validate(required)]
    pub disk: String,
    #[validate(required)]
    pub fstype: String,
    #[validate(required)]
    pub start: String,
    #[validate(required)]
    pub end: String,
}

pub async fn create_partition(session: Session, Valid(form): Valid<CreatePartForm>) -> laravel::Result<Redirect> {
    let disk = form.disk.trim().to_string();
    let fstype = form.fstype.trim().to_lowercase();
    let start = form.start.trim().to_string();
    let end = form.end.trim().to_string();

    if !partition::valid_disk(&disk)
        || !partition::valid_fstype(&fstype)
        || !partition::valid_position(&start)
        || !partition::valid_position(&end)
    {
        invalid!(disk => "Disk, filesystem, atau posisi partisi tidak valid.");
    }

    let ok = partition::create_partition(&disk, &fstype, &start, &end).await;
    tracing::info!(actor = %actor(&session), disk, fstype, start, end, ok, "partition create");
    match ok {
        true => Ok(Redirect::back().with("status", "Partisi dibuat.")),
        false => invalid!(disk => "Pembuatan partisi gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeletePartForm {
    #[validate(required)]
    pub disk: String,
    pub number: u32,
}

pub async fn delete_partition(session: Session, Valid(form): Valid<DeletePartForm>) -> laravel::Result<Redirect> {
    let disk = form.disk.trim().to_string();
    if !partition::valid_disk(&disk) || form.number < 1 {
        invalid!(disk => "Disk atau nomor partisi tidak valid.");
    }

    let ok = partition::delete_partition(&disk, form.number).await;
    tracing::info!(actor = %actor(&session), disk, number = form.number, ok, "partition delete");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Partisi {} nomor {} dihapus.", disk, form.number))),
        false => invalid!(disk => "Penghapusan partisi ditolak/gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct FormatPartForm {
    #[validate(required)]
    pub partition: String,
    #[validate(required)]
    pub fstype: String,
}

pub async fn format_partition(session: Session, Valid(form): Valid<FormatPartForm>) -> laravel::Result<Redirect> {
    let part = form.partition.trim().to_string();
    let fstype = form.fstype.trim().to_lowercase();
    if !partition::valid_partition_dev(&part) || !partition::valid_format_fstype(&fstype) {
        invalid!(partition => "Partisi atau filesystem tidak valid.");
    }

    let ok = partition::format_partition(&part, &fstype).await;
    tracing::info!(actor = %actor(&session), part, fstype, ok, "partition format");
    match ok {
        true => Ok(Redirect::back().with("status", format!("{part} diformat {fstype}."))),
        false => invalid!(partition => "Format ditolak/gagal (partisi ter-mount?)."),
    }
}
