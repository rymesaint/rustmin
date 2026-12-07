use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{accounts, cron, system};

#[laravel::query]
#[derive(Serialize)]
pub struct CronFilters {
    pub user: Option<String>,
}

pub async fn show(session: Session, Query(filters): Query<CronFilters>) -> Page {
    let requested = filters.user.clone().unwrap_or_else(|| "root".to_string());
    let selected = if accounts::find_user(&requested).is_some() {
        requested
    } else {
        "root".to_string()
    };

    let content = cron::show(&selected).await;
    let access = cron::read_access();

    inertia::render(
        "Cron",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            users => accounts::users(),
            selectedUser => selected,
            content,
            allow => access.allow,
            deny => access.deny,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct InstallCron {
    #[validate(required)]
    pub username: String,
    pub content: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct RemoveCron {
    #[validate(required)]
    pub username: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct AccessChange {
    #[validate(required)]
    pub kind: String,
    #[validate(required)]
    pub username: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn install(session: Session, Valid(form): Valid<InstallCron>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    let content = form.content.unwrap_or_default();
    let ok = cron::install(&username, &content).await;

    tracing::info!(actor = %actor(&session), target = %username, ok, "cron install");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if content.trim().is_empty() {
                format!("Crontab {username} dihapus.")
            } else {
                format!("Crontab {username} disimpan.")
            },
        )),
        false => invalid!(content => "Penyimpanan crontab gagal."),
    }
}

pub async fn remove(session: Session, Valid(form): Valid<RemoveCron>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    let ok = cron::remove(&username).await;
    tracing::info!(actor = %actor(&session), target = %username, ok, "cron remove");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Crontab {username} dihapus."))),
        false => invalid!(username => "Penghapusan crontab gagal."),
    }
}

pub async fn access_add(session: Session, Valid(form): Valid<AccessChange>) -> laravel::Result<Redirect> {
    change_access(&session, &form, true).await
}

pub async fn access_remove(session: Session, Valid(form): Valid<AccessChange>) -> laravel::Result<Redirect> {
    change_access(&session, &form, false).await
}

async fn change_access(session: &Session, form: &AccessChange, add: bool) -> laravel::Result<Redirect> {
    let kind = form.kind.trim().to_string();
    let username = form.username.trim().to_string();

    if kind != "allow" && kind != "deny" {
        invalid!(kind => "Jenis akses tidak valid.");
    }

    if accounts::find_user(&username).is_none() {
        invalid!(username => "Pengguna tidak ditemukan.");
    }

    let ok = if add {
        cron::access_add(&kind, &username).await
    } else {
        cron::access_remove(&kind, &username).await
    };

    tracing::info!(actor = %actor(session), kind, target = %username, add, ok, "cron access");

    match ok {
        true => Ok(Redirect::back().with("status", "Akses cron diperbarui.")),
        false => invalid!(username => "Perubahan akses cron gagal."),
    }
}
