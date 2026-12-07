use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{accounts, server_modules, ssh, system};

#[laravel::query]
#[derive(Serialize)]
pub struct SshFilters {
    pub key_user: Option<String>,
    pub file: Option<String>,
}

pub async fn show(session: Session, Query(filters): Query<SshFilters>) -> Page {
    let actor_name = session.get::<String>("panel_username").unwrap_or_default();
    let key_user = filters
        .key_user
        .clone()
        .filter(|user| accounts::find_user(user).is_some())
        .unwrap_or_else(|| {
            if actor_name.is_empty() {
                "root".to_string()
            } else {
                actor_name.clone()
            }
        });

    let keys = ssh::list_keys(&key_user).await;
    let files = ssh::config_files();
    let selected_file = filters
        .file
        .clone()
        .filter(|path| files.iter().any(|f| &f.path == path))
        .unwrap_or_else(|| "/etc/ssh/sshd_config".to_string());
    let content = server_modules::read_config(&selected_file).await;
    let file_exists = std::path::Path::new(&selected_file).exists();

    let mut users: Vec<String> = vec!["root".to_string()];
    for user in accounts::users() {
        if user.uid >= 1000 && user.username != "root" {
            users.push(user.username);
        }
    }
    users.sort();
    users.dedup();

    inertia::render(
        "Ssh",
        props! {
            user => actor_name,
            hostname => system::hostname(),
            module => server_modules::module("ssh").await,
            schema => ssh::schema(),
            effective => ssh::effective().await,
            users,
            keyUser => key_user.clone(),
            keys,
            hostKeys => ssh::host_keys().await,
            configFiles => files,
            selectedFile => selected_file,
            fileExists => file_exists,
            content,
        },
    )
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

#[laravel::input]
#[validate(anyone)]
pub struct SetSetting {
    #[validate(required)]
    pub directive: String,
    pub value: Option<String>,
}

pub async fn set_setting(session: Session, Valid(form): Valid<SetSetting>) -> laravel::Result<Redirect> {
    let directive = form.directive.trim().to_string();
    let value = form.value.unwrap_or_default().trim().to_string();

    if !ssh::validate_value(&directive, &value) {
        invalid!(value => "Nilai tidak valid untuk pengaturan ini.");
    }

    let ok = ssh::set_setting(&directive, &value).await;
    tracing::info!(actor = %actor(&session), directive, ok, "sshd setting");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if directive == "Port" {
                "Pengaturan disimpan. SSH restart pada port baru.".to_string()
            } else {
                "Pengaturan disimpan dan SSH dimuat ulang.".to_string()
            },
        )),
        false => invalid!(value => "Penyimpanan pengaturan gagal (divalidasi sshd -t)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct AddKey {
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub key: String,
}

pub async fn add_key(session: Session, Valid(form): Valid<AddKey>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    if !ssh::valid_key_line(form.key.trim()) {
        invalid!(key => "Format kunci publik tidak valid.");
    }

    let ok = ssh::add_key(&username, form.key.trim()).await;
    tracing::info!(actor = %actor(&session), target = %username, ok, "ssh key add");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Kunci ditambahkan untuk {username}."))),
        false => invalid!(key => "Penambahan kunci gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteKey {
    #[validate(required)]
    pub username: String,
    pub line: u32,
}

pub async fn delete_key(session: Session, Valid(form): Valid<DeleteKey>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    let ok = ssh::delete_key(&username, form.line).await;
    tracing::info!(actor = %actor(&session), target = %username, line = form.line, ok, "ssh key delete");

    match ok {
        true => Ok(Redirect::back().with("status", "Kunci dihapus.")),
        false => invalid!(line => "Penghapusan kunci gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GenerateKey {
    #[validate(required)]
    pub username: String,
}

#[derive(Serialize)]
pub struct GenerateKeyResponse {
    pub ok: bool,
    pub private_key: Option<String>,
    pub public_key: Option<String>,
    pub message: String,
}

pub async fn generate_key(
    session: Session,
    Valid(form): Valid<GenerateKey>,
) -> laravel::Result<Json<GenerateKeyResponse>> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        return Ok(Json(GenerateKeyResponse {
            ok: false,
            private_key: None,
            public_key: None,
            message: "Pengguna tidak ditemukan.".to_string(),
        }));
    }

    let generated = ssh::generate_key(&username).await;
    tracing::info!(actor = %actor(&session), target = %username, ok = generated.is_some(), "ssh key generate");

    Ok(Json(match generated {
        Some((private, public)) => GenerateKeyResponse {
            ok: true,
            private_key: Some(private),
            public_key: Some(public),
            message: "Pasangan kunci dibuat. Simpan kunci privat sekarang — tidak akan ditampilkan lagi.".to_string(),
        },
        None => GenerateKeyResponse {
            ok: false,
            private_key: None,
            public_key: None,
            message: "Pembuatan kunci gagal. Mungkin id_ed25519 sudah ada untuk pengguna ini.".to_string(),
        },
    }))
}

#[laravel::input]
#[validate(anyone)]
pub struct HostKeyGenerate {
    #[validate(required)]
    pub kind: String,
}

pub async fn host_key_generate(session: Session, Valid(form): Valid<HostKeyGenerate>) -> laravel::Result<Redirect> {
    let kind = form.kind.trim().to_lowercase();
    let ok = ssh::generate_host_key(&kind).await;

    tracing::info!(actor = %actor(&session), kind, ok, "ssh host key generate");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("Kunci host {kind} dibuat. Restart SSH agar terpakai."),
        )),
        false => invalid!(kind => "Pembuatan kunci host gagal (mungkin sudah ada)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct HostKeyName {
    #[validate(required)]
    pub name: String,
}

pub async fn host_key_delete(session: Session, Valid(form): Valid<HostKeyName>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !ssh::valid_host_key_name(&name) {
        invalid!(name => "Nama kunci host tidak valid.");
    }

    let ok = ssh::delete_host_key(&name).await;
    tracing::info!(actor = %actor(&session), file = %name, ok, "ssh host key delete");

    match ok {
        true => Ok(Redirect::back().with("status", "Kunci host dihapus. Restart SSH agar perubahan berlaku.")),
        false => invalid!(name => "Penghapusan kunci gagal (kunci terakhir tidak boleh dihapus)."),
    }
}

pub async fn host_key_rotate(session: Session, Valid(form): Valid<HostKeyName>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !ssh::valid_host_key_name(&name) {
        invalid!(name => "Nama kunci host tidak valid.");
    }

    let ok = ssh::rotate_host_key(&name).await;
    tracing::info!(actor = %actor(&session), file = %name, ok, "ssh host key rotate");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            "Kunci host diganti. Restart SSH, dan semua klien akan melihat peringatan kunci host berubah.",
        )),
        false => invalid!(name => "Rotasi kunci host gagal."),
    }
}
