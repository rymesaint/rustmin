use laravel::hash;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::PanelUser;
use crate::services::system;
use crate::services::{accounts, settings};

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Users",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            users => accounts::users(),
            groups => accounts::groups(),
            shells => accounts::shells(),
        },
    )
}

pub async fn show_change_password(session: Session) -> Page {
    inertia::render(
        "ChangePassword",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            password_min_length => settings::password_min_length().await,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateUser {
    #[validate(required, max_length(32))]
    pub username: String,
    pub gecos: Option<String>,
    #[validate(required)]
    pub shell: String,
    pub create_home: Option<String>,
    pub password: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteUser {
    #[validate(required)]
    pub username: String,
    pub delete_home: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateGroup {
    #[validate(required, max_length(32))]
    pub name: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteGroup {
    #[validate(required)]
    pub name: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct SetPassword {
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub password: String,
    #[validate(required)]
    pub password_confirmation: String,
    pub current_password: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ChangeOwnPassword {
    #[validate(required)]
    pub current_password: String,
    #[validate(required)]
    pub password: String,
    #[validate(required)]
    pub password_confirmation: String,
}

fn flag(value: &Option<String>) -> bool {
    matches!(value.as_deref(), Some("1" | "true" | "True"))
}

fn current_user(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn create_user(session: Session, Valid(form): Valid<CreateUser>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if !accounts::valid_name(&username) {
        invalid!(username => "Username tidak valid. Gunakan huruf kecil, angka, garis bawah, atau strip.");
    }

    if accounts::find_user(&username).is_some() {
        invalid!(username => "Pengguna sudah ada.");
    }

    if !accounts::shell_allowed(&form.shell) {
        invalid!(shell => "Shell tidak dikenal.");
    }

    let gecos = form.gecos.unwrap_or_default();

    if gecos.contains(':') || gecos.contains('\n') {
        invalid!(gecos => "Nama lengkap tidak boleh mengandung titik dua.");
    }

    if let Some(password) = form.password.as_deref().filter(|value| !value.is_empty()) {
        let min = settings::password_min_length().await;
        if password.len() < min {
            invalid!(password => format!("Password minimal {min} karakter."));
        }
    }

    let ok = accounts::create_user(
        &username,
        &gecos,
        &form.shell,
        flag(&form.create_home),
        form.password.as_deref(),
    )
    .await;

    let actor = current_user(&session);
    tracing::info!(actor, target = %username, ok, "user create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Pengguna {username} dibuat."))),
        false => invalid!(username => "Pembuatan pengguna gagal. Periksa nama pengguna dan coba lagi."),
    }
}

pub async fn delete_user(session: Session, Valid(form): Valid<DeleteUser>) -> laravel::Result<Redirect> {
    let actor = current_user(&session);
    let target = form.username.trim().to_string();

    let Some(user) = accounts::find_user(&target) else {
        invalid!(username => "Pengguna tidak ditemukan.");
    };

    if user.uid < 1000 || target == "root" {
        invalid!(username => "Pengguna sistem tidak dapat dihapus dari panel.");
    }

    if target == actor {
        invalid!(username => "Tidak dapat menghapus akun yang sedang digunakan.");
    }

    let delete_home = flag(&form.delete_home);
    let ok = accounts::delete_user(&target, delete_home).await;

    tracing::info!(actor, target = %target, delete_home, ok, "user delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Pengguna {target} dihapus."))),
        false => invalid!(username => "Penghapusan pengguna gagal."),
    }
}

pub async fn create_group(session: Session, Valid(form): Valid<CreateGroup>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !accounts::valid_name(&name) {
        invalid!(name => "Nama grup tidak valid.");
    }

    if accounts::find_group(&name).is_some() {
        invalid!(name => "Grup sudah ada.");
    }

    let ok = accounts::create_group(&name).await;
    let actor = current_user(&session);
    tracing::info!(actor, target = %name, ok, "group create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Grup {name} dibuat."))),
        false => invalid!(name => "Pembuatan grup gagal."),
    }
}

pub async fn delete_group(session: Session, Valid(form): Valid<DeleteGroup>) -> laravel::Result<Redirect> {
    let actor = current_user(&session);
    let target = form.name.trim().to_string();

    let Some(group) = accounts::find_group(&target) else {
        invalid!(name => "Grup tidak ditemukan.");
    };

    if group.gid < 1000 {
        invalid!(name => "Grup sistem tidak dapat dihapus dari panel.");
    }

    if accounts::users().iter().any(|user| user.gid == group.gid) {
        invalid!(name => "Grup ini adalah grup utama pengguna, tidak dapat dihapus.");
    }

    let ok = accounts::delete_group(&target).await;
    tracing::info!(actor, target = %target, ok, "group delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Grup {target} dihapus."))),
        false => invalid!(name => "Penghapusan grup gagal."),
    }
}

pub async fn set_password(session: Session, Valid(form): Valid<SetPassword>) -> laravel::Result<Redirect> {
    let actor = current_user(&session);
    let target = form.username.trim().to_string();

    if form.password != form.password_confirmation {
        invalid!(password_confirmation => "Konfirmasi password tidak cocok.");
    }

    let min = settings::password_min_length().await;
    if form.password.len() < min {
        invalid!(password => format!("Password minimal {min} karakter."));
    }

    let Some(user) = accounts::find_user(&target) else {
        invalid!(username => "Pengguna tidak ditemukan.");
    };

    if !accounts::system_password_target_allowed(&target, user.uid) {
        invalid!(username => "Akun sistem ini tidak dapat diubah passwordnya dari panel.");
    }

    if accounts::system_password_is_sensitive(&target, &actor) {
        let panel_user = PanelUser::first_where(PanelUser::username.eq(&actor)).await?;
        let current_ok = match &panel_user {
            Some(user) => match &user.password_hash {
                Some(hash) => hash::check(form.current_password.as_deref().unwrap_or_default(), hash).await,
                None => false,
            },
            None => false,
        };
        if !current_ok {
            invalid!(current_password => "Password panel Anda salah.");
        }
    }

    let ok = accounts::change_password(&target, &form.password).await;
    tracing::info!(actor, target = %target, ok, "user password set");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("Password sistem {target} diubah. Password panel tidak ikut berubah."),
        )),
        false => invalid!(password => "Perubahan password gagal."),
    }
}

pub async fn change_own_password(session: Session, Valid(form): Valid<ChangeOwnPassword>) -> laravel::Result<Redirect> {
    let username = current_user(&session);

    if username.is_empty() {
        return Ok(Redirect::to("/login"));
    }

    if form.password != form.password_confirmation {
        invalid!(password_confirmation => "Konfirmasi password tidak cocok.");
    }

    let min = settings::password_min_length().await;
    if form.password.len() < min {
        invalid!(password => format!("Password baru minimal {min} karakter."));
    }

    let panel_user = PanelUser::first_where(PanelUser::username.eq(&username)).await?;

    if settings::require_current_password().await {
        let current_ok = match &panel_user {
            Some(user) => match &user.password_hash {
                Some(hash) => hash::check(form.current_password.as_str(), hash).await,
                None => false,
            },
            None => false,
        };
        if !current_ok {
            invalid!(current_password => "Password saat ini salah.");
        }
    }

    // Terpisah total dari password sistem: yang diubah hanya password
    // login panel (hash lokal). Password sistem/SSH hanya berubah lewat
    // halaman Users & Groups.
    let mut ok = false;
    if let Some(mut user) = panel_user {
        ok = update!(user {
            password_hash: form.password.as_str()
        })
        .await
        .is_ok();
    }
    tracing::info!(actor = %username, ok, "own password change");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            "Password panel berhasil diubah. Gunakan password baru saat login berikutnya. Password sistem/SSH tidak ikut berubah.",
        )),
        false => invalid!(password => "Perubahan password gagal."),
    }
}
