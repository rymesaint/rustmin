use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::services::system;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    All,
    Security,
    Updates,
}

pub async fn show(session: Session) -> Page {
    let (packages, packages_summary, repositories, schedule) = tokio::join!(
        system::upgradable_packages(),
        system::package_updates(),
        system::repositories(),
        system::schedule(),
    );

    inertia::render(
        "Packages",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            packages,
            summary => packages_summary,
            repositories,
            schedule,
            upgrade_log_exists => Path::new("/opt/rustmin/apt/upgrade.log").exists(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdatePackages {
    #[validate(required)]
    pub packages: Vec<String>,
}

pub async fn update_packages(session: Session, Valid(form): Valid<UpdatePackages>) -> laravel::Result<Redirect> {
    let available: std::collections::HashSet<String> = system::upgradable_packages()
        .await
        .into_iter()
        .map(|pkg| pkg.name)
        .collect();

    let mut selected: Vec<String> = Vec::new();

    for name in &form.packages {
        let name = name.trim().to_string();

        if !name.is_empty() && available.contains(&name) && !selected.contains(&name) {
            selected.push(name);
        }
    }

    let user = session.get::<String>("panel_username").unwrap_or_default();

    if selected.is_empty() {
        tracing::info!(user, requested = form.packages.len(), "package update rejected");
        invalid!(packages => "Tidak ada paket valid yang dipilih untuk diperbarui.");
    }

    let started = system::upgrade_packages(&selected).await;

    tracing::info!(user, count = selected.len(), started, "package update");

    match started {
        true => {
            system::invalidate_packages();
            Ok(Redirect::back().with(
                "status",
                format!(
                    "Pembaruan dimulai untuk {} paket di background. Muat ulang halaman setelah selesai.",
                    selected.len()
                ),
            ))
        }
        false => Ok(Redirect::back().with(
            "status",
            if system::upgrade_running() {
                "Pembaruan lain sedang berjalan. Tunggu sampai selesai atau lihat progresnya."
            } else {
                "Pembaruan tidak dapat dimulai."
            },
        )),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ToggleRepository {
    #[validate(required)]
    pub line: String,
    #[validate(required)]
    pub enabled: bool,
}

pub async fn toggle_repository(session: Session, Valid(form): Valid<ToggleRepository>) -> laravel::Result<Redirect> {
    let line = form.line.trim().to_string();
    let ok = system::set_repository_enabled(&line, form.enabled).await;

    let user = session.get::<String>("panel_username").unwrap_or_default();
    tracing::info!(line, enabled = form.enabled, user, ok, "repository toggle");

    match ok {
        true => {
            system::invalidate_packages();
            Ok(Redirect::back().with("status", "Repository diperbarui."))
        }
        false => Ok(Redirect::back().with("status", "Repository tidak ditemukan atau tidak dapat diubah.")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RemoveRepository {
    #[validate(required)]
    pub line: String,
}

pub async fn remove_repository(session: Session, Valid(form): Valid<RemoveRepository>) -> laravel::Result<Redirect> {
    let user = session.get::<String>("panel_username").unwrap_or_default();
    let ok = system::remove_repository(&form.line).await;

    tracing::info!(line = %form.line, user, ok, "repository remove");

    match ok {
        true => {
            system::invalidate_packages();
            Ok(Redirect::back().with("status", "Repository dihapus."))
        }
        false => Ok(Redirect::back().with("status", "Repository tidak ditemukan atau tidak dapat dihapus.")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct AddRepository {
    #[validate(required, max_length(500))]
    pub line: String,
}

pub async fn add_repository(session: Session, Valid(form): Valid<AddRepository>) -> laravel::Result<Redirect> {
    let user = session.get::<String>("panel_username").unwrap_or_default();
    let ok = system::add_repository(&form.line).await;

    tracing::info!(line = %form.line, user, ok, "repository add");

    match ok {
        true => {
            system::invalidate_packages();
            Ok(Redirect::back().with("status", "Repository ditambahkan."))
        }
        false => Ok(Redirect::back().with("status", "Baris repository tidak valid.")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateSchedule {
    pub update_lists: Option<bool>,
    pub unattended: Option<bool>,
    pub autoclean: Option<String>,
}

pub async fn update_schedule(session: Session, Valid(form): Valid<UpdateSchedule>) -> laravel::Result<Redirect> {
    let user = session.get::<String>("panel_username").unwrap_or_default();
    let ok = system::update_schedule(form.update_lists, form.unattended, form.autoclean.as_deref()).await;

    tracing::info!(user, ok, "schedule update");

    match ok {
        true => Ok(Redirect::back().with("status", "Jadwal diperbarui.")),
        false => Ok(Redirect::back().with("status", "Jadwal tidak dapat diperbarui.")),
    }
}

pub async fn upgrade_log() -> EventStream {
    let path = PathBuf::from("/opt/rustmin/apt/upgrade.log");
    let pid = crate::services::live_log::read_pid(Path::new("/opt/rustmin/apt/upgrade.pid"));

    crate::services::live_log::tail_stream(path, pid, || {
        system::invalidate_packages();
    })
}
