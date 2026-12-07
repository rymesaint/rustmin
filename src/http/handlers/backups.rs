use laravel::http::File;
use laravel::http::sse::EventStream;
use std::path::Path;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{backups, system};

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Backups",
        props! {
            user => session.get::<String>("webmin_user").unwrap_or_default(),
            hostname => system::hostname(),
            backups => backups::list(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateBackup {
    #[validate(required)]
    pub source_path: String,
    pub label: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteBackup {
    #[validate(required)]
    pub name: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

async fn start_backup(src: &str, label: &str) -> Result<String, String> {
    if !backups::source_allowed(src) {
        return Err("Path sumber tidak valid atau tidak diizinkan.".to_string());
    }

    let name = backups::make_name(label, src);

    if backups::create(src, &name).await {
        Ok(name)
    } else {
        Err("Backup tidak dapat dimulai.".to_string())
    }
}

pub async fn create(session: Session, Valid(form): Valid<CreateBackup>) -> laravel::Result<Redirect> {
    let src = form.source_path.trim().to_string();
    let label = form.label.unwrap_or_default();

    match start_backup(&src, &label).await {
        Ok(name) => {
            tracing::info!(actor = %actor(&session), source = %src, file = %name, "backup create");
            Ok(Redirect::back().with(
                "status",
                format!("Backup {src} dimulai di background sebagai {name}."),
            ))
        }
        Err(message) => invalid!(source_path => message),
    }
}

#[derive(Serialize)]
pub struct CreateLiveResponse {
    pub started: bool,
    pub name: Option<String>,
    pub message: String,
}

pub async fn create_live(
    session: Session,
    Valid(form): Valid<CreateBackup>,
) -> laravel::Result<Json<CreateLiveResponse>> {
    let src = form.source_path.trim().to_string();
    let label = form.label.unwrap_or_default();

    match start_backup(&src, &label).await {
        Ok(name) => {
            tracing::info!(actor = %actor(&session), source = %src, file = %name, "backup create live");
            Ok(Json(CreateLiveResponse {
                started: true,
                name: Some(name),
                message: "Backup dimulai.".to_string(),
            }))
        }
        Err(message) => Ok(Json(CreateLiveResponse {
            started: false,
            name: None,
            message,
        })),
    }
}

#[laravel::query]
pub struct BackupLogFilters {
    pub name: Option<String>,
}

pub async fn create_log(Query(filters): Query<BackupLogFilters>) -> EventStream {
    let name = filters.name.unwrap_or_default();

    if !backups::valid_name(&name) {
        return EventStream::channel(async move |_| Ok(()));
    }

    let path = Path::new(backups::DIR).join(format!("{name}.log"));
    let pid_path = Path::new(backups::DIR).join(format!("{name}.pid"));
    let pid = crate::services::live_log::read_pid(&pid_path);

    crate::services::live_log::tail_stream(path, pid, || {})
}

pub async fn delete(session: Session, Valid(form): Valid<DeleteBackup>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !backups::valid_name(&name) {
        invalid!(name => "Nama backup tidak valid.");
    }

    let ok = backups::delete(&name);
    tracing::info!(actor = %actor(&session), file = %name, ok, "backup delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Backup {name} dihapus."))),
        false => invalid!(name => "Penghapusan backup gagal."),
    }
}

pub async fn download(Params(name): Params<String>) -> laravel::Result<File> {
    let Some(path) = backups::backup_path(&name) else {
        laravel::abort!(404);
    };

    if !path.exists() {
        laravel::abort!(404);
    }

    Ok(File::download(path))
}

#[laravel::query]
pub struct BrowseFilters {
    pub path: Option<String>,
}

#[derive(Serialize)]
pub struct BrowseResponse {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<backups::BrowseEntry>,
}

pub async fn browse(Query(filters): Query<BrowseFilters>) -> Json<BrowseResponse> {
    let requested = filters.path.unwrap_or_else(|| "/".to_string());
    let path = if backups::browse_allowed(&requested) {
        requested
    } else {
        "/".to_string()
    };

    let parent = if path == "/" {
        None
    } else {
        Some(
            std::path::Path::new(&path)
                .parent()
                .map(|parent| parent.to_string_lossy().to_string())
                .unwrap_or_else(|| "/".to_string()),
        )
    };

    Json(BrowseResponse {
        entries: backups::browse(&path).await,
        path,
        parent,
    })
}
