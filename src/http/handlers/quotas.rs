use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{accounts, quotas, system};

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Quotas",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            rows => quotas::report().await,
            users => accounts::users(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct SetQuota {
    #[validate(required)]
    pub username: String,
    pub soft_mb: u64,
    pub hard_mb: u64,
}

pub async fn set(session: Session, Valid(form): Valid<SetQuota>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    if form.hard_mb != 0 && form.hard_mb < form.soft_mb {
        invalid!(hard_mb => "Batas keras tidak boleh lebih kecil dari batas lunak.");
    }

    let ok = quotas::set(&username, form.soft_mb * 1024, form.hard_mb * 1024).await;

    let actor = session.get::<String>("panel_username").unwrap_or_default();
    tracing::info!(actor, target = %username, soft_mb = form.soft_mb, hard_mb = form.hard_mb, ok, "quota set");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Kuota {username} diperbarui."))),
        false => invalid!(username => "Perubahan kuota gagal."),
    }
}
