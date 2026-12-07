use std::time::Duration;

use laravel::http::{File, UploadedFile};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{files, system};

#[laravel::query]
#[derive(Serialize)]
pub struct FileFilters {
    pub path: Option<String>,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

fn default_dir(session: &Session) -> String {
    let user = actor(session);
    if user.is_empty() || user == "root" {
        "/root".to_string()
    } else {
        format!("/home/{user}")
    }
}

fn resolve_dir(session: &Session, requested: Option<String>) -> String {
    requested
        .filter(|path| files::read_allowed(path))
        .unwrap_or_else(|| default_dir(session))
}

pub async fn show(session: Session, Query(filters): Query<FileFilters>) -> Page {
    let path = resolve_dir(&session, filters.path.clone());
    let entries = files::list(&path).await.unwrap_or_default();
    let actual = if entries.is_empty() && !std::path::Path::new(&path).is_dir() {
        "/".to_string()
    } else {
        path.clone()
    };

    let parent = files::parent_of(&actual);

    inertia::render(
        "Files",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            path => actual,
            parent,
            entries,
        },
    )
}

pub async fn transfer_show(session: Session) -> Page {
    inertia::render(
        "Transfer",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            defaultDir => default_dir(&session),
        },
    )
}

#[derive(Serialize)]
pub struct ListResponse {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<files::Entry>,
}

pub async fn list_json(session: Session, Query(filters): Query<FileFilters>) -> Json<ListResponse> {
    let path = resolve_dir(&session, filters.path.clone());
    let entries = files::list(&path).await.unwrap_or_default();

    Json(ListResponse {
        parent: files::parent_of(&path),
        path,
        entries,
    })
}

#[derive(Serialize)]
pub struct ReadResponse {
    pub path: String,
    pub name: String,
    pub content: String,
    pub binary: bool,
    pub size: u64,
    pub exists: bool,
    pub message: String,
}

pub async fn read_json(Query(filters): Query<FileFilters>) -> Json<ReadResponse> {
    let Some(path) = filters.path.clone().filter(|path| files::read_allowed(path)) else {
        return Json(ReadResponse {
            path: String::new(),
            name: String::new(),
            content: String::new(),
            binary: false,
            size: 0,
            exists: false,
            message: "Path tidak valid.".to_string(),
        });
    };

    match files::read_text(&path).await {
        Ok(result) => Json(ReadResponse {
            path: result.path,
            name: result.name,
            content: result.content,
            binary: result.binary,
            size: result.size,
            exists: true,
            message: String::new(),
        }),
        Err(message) => Json(ReadResponse {
            path: path.clone(),
            name: files::base_name(&path),
            content: String::new(),
            binary: false,
            size: 0,
            exists: false,
            message,
        }),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct WriteFile {
    #[validate(required)]
    pub path: String,
    #[validate(required)]
    pub content: String,
}

pub async fn write(session: Session, Valid(form): Valid<WriteFile>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    if !files::write_allowed(&path) {
        invalid!(path => "Path tidak diizinkan untuk ditulis.");
    }

    let ok = files::write_text(&path, &form.content).await;
    tracing::info!(actor = %actor(&session), path, ok, "file write");

    match ok {
        true => Ok(Redirect::back().with("status", format!("File {path} disimpan."))),
        false => invalid!(path => "Penyimpanan file gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PathForm {
    #[validate(required)]
    pub path: String,
}

pub async fn mkdir(session: Session, Valid(form): Valid<PathForm>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    if !files::write_allowed(&path) {
        invalid!(path => "Path direktori tidak valid.");
    }

    let ok = files::mkdir(&path).await;
    tracing::info!(actor = %actor(&session), path, ok, "file mkdir");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Direktori {path} dibuat."))),
        false => invalid!(path => "Pembuatan direktori gagal (mungkin sudah ada)."),
    }
}

pub async fn create(session: Session, Valid(form): Valid<PathForm>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    if !files::write_allowed(&path) {
        invalid!(path => "Path file tidak valid.");
    }

    let ok = files::create_file(&path).await;
    tracing::info!(actor = %actor(&session), path, ok, "file create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("File {path} dibuat."))),
        false => invalid!(path => "Pembuatan file gagal (mungkin sudah ada)."),
    }
}

pub async fn delete(session: Session, Valid(form): Valid<PathForm>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    if !files::write_allowed(&path) {
        invalid!(path => "Path tidak diizinkan untuk dihapus.");
    }

    let ok = files::delete(&path).await;
    tracing::info!(actor = %actor(&session), path, ok, "file delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{path} dihapus."))),
        false => invalid!(path => "Penghapusan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RenameFile {
    #[validate(required)]
    pub src: String,
    #[validate(required)]
    pub dst: String,
}

pub async fn rename(session: Session, Valid(form): Valid<RenameFile>) -> laravel::Result<Redirect> {
    let src = form.src.trim().to_string();
    let dst = form.dst.trim().to_string();
    if !files::write_allowed(&src) || !files::write_allowed(&dst) {
        invalid!(dst => "Path sumber atau tujuan tidak valid.");
    }

    let ok = files::rename(&src, &dst).await;
    tracing::info!(actor = %actor(&session), src, dst, ok, "file rename");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{src} diganti menjadi {dst}."))),
        false => invalid!(dst => "Penggantian nama gagal."),
    }
}

pub async fn copy(session: Session, Valid(form): Valid<RenameFile>) -> laravel::Result<Redirect> {
    let src = form.src.trim().to_string();
    let dst = form.dst.trim().to_string();
    if !files::read_allowed(&src) || !files::write_allowed(&dst) {
        invalid!(dst => "Path sumber atau tujuan tidak valid.");
    }

    let ok = files::copy(&src, &dst).await;
    tracing::info!(actor = %actor(&session), src, dst, ok, "file copy");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{src} disalin ke {dst}."))),
        false => invalid!(dst => "Penyalinan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ChmodFile {
    #[validate(required)]
    pub path: String,
    #[validate(required)]
    pub mode: String,
}

pub async fn chmod(session: Session, Valid(form): Valid<ChmodFile>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    let mode = form.mode.trim().to_string();
    if !files::write_allowed(&path) || !files::valid_mode(&mode) {
        invalid!(path => "Path atau mode tidak valid.");
    }

    let ok = files::chmod(&path, &mode).await;
    tracing::info!(actor = %actor(&session), path, mode, ok, "file chmod");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Mode {path} diubah ke {mode}."))),
        false => invalid!(path => "Perubahan mode gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ChownFile {
    #[validate(required)]
    pub path: String,
    #[validate(required)]
    pub owner: String,
    #[validate(required)]
    pub group: String,
}

pub async fn chown(session: Session, Valid(form): Valid<ChownFile>) -> laravel::Result<Redirect> {
    let path = form.path.trim().to_string();
    let owner = form.owner.trim().to_string();
    let group = form.group.trim().to_string();
    if !files::write_allowed(&path) || !files::valid_owner(&owner) || !files::valid_owner(&group) {
        invalid!(path => "Path, pemilik, atau grup tidak valid.");
    }

    let ok = files::chown(&path, &owner, &group).await;
    tracing::info!(actor = %actor(&session), path, owner, group, ok, "file chown");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Pemilik {path} diubah ke {owner}:{group}."))),
        false => invalid!(path => "Perubahan pemilik gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DownloadWeb {
    #[validate(required)]
    pub url: String,
    #[validate(required)]
    pub dir: String,
}

pub async fn download_web(session: Session, Valid(form): Valid<DownloadWeb>) -> laravel::Result<Redirect> {
    let url = form.url.trim().to_string();
    let dir = form.dir.trim().to_string();

    match files::download_web(&url, &dir).await {
        Ok(name) => {
            tracing::info!(actor = %actor(&session), url, dir, file = %name, ok = true, "file download web");
            Ok(Redirect::back().with("status", format!("Berhasil diunduh ke {dir}/{name}.")))
        }
        Err(message) => {
            tracing::info!(actor = %actor(&session), url, dir, ok = false, "file download web");
            invalid!(url => message)
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UploadToServer {
    #[validate(required)]
    pub dir: String,
    #[validate(required, max_kilobytes(102400))]
    pub file: UploadedFile,
}

pub async fn upload(session: Session, Valid(form): Valid<UploadToServer>) -> laravel::Result<Redirect> {
    let dir = form.dir.trim().to_string();
    let Some(name) = files::sanitize_file_name(form.file.client_name()) else {
        invalid!(dir => "Nama file tidak valid.");
    };
    let dest = files::join(&dir, &name);
    let temp = form.file.path().to_path_buf();

    if !files::write_allowed(&dir) && dir != "/" {
        invalid!(dir => "Direktori tujuan tidak valid.");
    }

    let ok = files::install_upload(&temp, &dest.clone()).await;
    tracing::info!(actor = %actor(&session), dest, size = form.file.size(), ok, "file upload");

    match ok {
        true => Ok(Redirect::back().with("status", format!("File {name} diunggah ke {dir}."))),
        false => invalid!(dir => "Unggahan gagal."),
    }
}

pub async fn download(session: Session, Query(filters): Query<FileFilters>) -> laravel::Result<File> {
    let Some(path) = filters.path.clone().filter(|path| files::read_allowed(path)) else {
        laravel::abort!(404);
    };

    match files::stage_download(&path).await {
        Ok(staged) => {
            let name = files::base_name(&path);
            tracing::info!(actor = %actor(&session), path, "file download");
            let cleanup = staged.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(900)).await;
                let _ = tokio::fs::remove_file(cleanup).await;
            });
            Ok(File::download(staged).name(name))
        }
        Err(_) => laravel::abort!(404),
    }
}
