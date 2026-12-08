use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::PanelUser;
use crate::services::{live_log, settings, setup, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

#[laravel::query]
pub struct SetupFilters {
    pub rerun: Option<String>,
}

pub async fn show(session: Session, Query(filters): Query<SetupFilters>) -> laravel::Result<Page> {
    let stage = if filters.rerun.as_deref() == Some("1") && !actor(&session).is_empty() {
        "hardening"
    } else {
        setup::stage().await
    };
    let signed_in = !actor(&session).is_empty();

    if stage == "hardening" && !signed_in {
        return Ok(inertia::render(
            "Setup",
            props! {
                user => "",
                hostname => system::hostname(),
                stage => "done",
                passwordMinLength => settings::password_min_length().await,
                setupCompleted => true,
            },
        ));
    }

    Ok(inertia::render(
        "Setup",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            stage,
            passwordMinLength => settings::password_min_length().await,
            setupCompleted => stage == "done",
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateAdmin {
    #[validate(required, max_length(32))]
    pub username: String,
    #[validate(required)]
    pub password: String,
    #[validate(required)]
    pub password_confirmation: String,
}

pub async fn create_admin(session: Session, Valid(form): Valid<CreateAdmin>) -> laravel::Result<Redirect> {
    if setup::admin_count().await > 0 {
        invalid!(username => "Panel sudah memiliki akun admin. Gunakan halaman login.");
    }

    let username = form.username.trim().to_string();
    if !setup::valid_username(&username) {
        invalid!(username => "Username harus huruf kecil/angka/garis bawah, diawali huruf atau garis bawah.");
    }
    if form.password != form.password_confirmation {
        invalid!(password_confirmation => "Konfirmasi password tidak cocok.");
    }

    let min = settings::password_min_length().await.max(8);
    if form.password.len() < min {
        invalid!(password => format!("Password minimal {min} karakter."));
    }

    let user = setup::create_admin(&username, &form.password).await?;
    tracing::info!(actor = %username, "setup admin created");

    session.regenerate()?;
    session.put("panel_username", user.username.clone());
    session.put("panel_user_id", user.id);

    Ok(Redirect::to("/setup"))
}

#[laravel::input]
#[validate(anyone)]
pub struct HardeningForm {
    pub items: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct HardeningResponse {
    pub started: bool,
    pub message: String,
}

pub async fn hardening_start(
    session: Session,
    Valid(form): Valid<HardeningForm>,
) -> laravel::Result<Json<HardeningResponse>> {
    let username = actor(&session);
    if username.is_empty() {
        return Ok(Json(HardeningResponse {
            started: false,
            message: "Sesi berakhir. Login kembali untuk menjalankan checklist.".to_string(),
        }));
    }

    let items: Vec<String> = form
        .items
        .unwrap_or_default()
        .iter()
        .map(|item| item.trim().to_string())
        .filter(|item| setup::HARDENING_ITEMS.contains(&item.as_str()))
        .collect();

    if items.is_empty() {
        return Ok(Json(HardeningResponse {
            started: false,
            message: "Pilih minimal satu item checklist.".to_string(),
        }));
    }

    let started = setup::start_hardening(&items).await;
    if started {
        let _ = setup::mark_completed().await;
    }
    tracing::info!(actor = %username, count = items.len(), started, "setup hardening");

    Ok(Json(HardeningResponse {
        started,
        message: if started {
            "Checklist hardening dimulai di background.".to_string()
        } else {
            "Checklist tidak dapat dimulai.".to_string()
        },
    }))
}

pub async fn hardening_log() -> EventStream {
    let path = setup::log_path();
    let pid = live_log::read_pid(&setup::pid_path()).filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    live_log::tail_stream(path, pid, || {})
}

// Dipakai console command panel:set-password.
pub async fn set_password(username: &str, password: &str) -> laravel::Result<()> {
    match PanelUser::first_where(PanelUser::username.eq(username)).await? {
        Some(mut user) => {
            update!(user {
                password_hash: password
            })
            .await?;
        }
        None => {
            setup::create_admin(username, password).await?;
        }
    }
    Ok(())
}
