use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{grub, system};

fn actor(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (effective, entries, raw) = tokio::join!(
        grub::effective(),
        grub::entries(),
        grub::read_defaults(),
    );

    inertia::render(
        "Grub",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            installed => grub::installed(),
            schema => grub::schema(),
            effective,
            entries,
            rawContent => raw.unwrap_or_default(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct SetGrubValue {
    #[validate(required)]
    pub directive: String,
    pub value: Option<String>,
}

pub async fn set_value(session: Session, Valid(form): Valid<SetGrubValue>) -> laravel::Result<Redirect> {
    let directive = form.directive.trim().to_string();
    let value = form.value.unwrap_or_default().trim().to_string();

    if !grub::validate_value(&directive, &value) {
        invalid!(value => "Nilai tidak valid untuk pengaturan ini.");
    }

    let ok = grub::set_value(&directive, &value).await;
    tracing::info!(actor = %actor(&session), directive, ok, "grub set");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{directive} disimpan dan GRUB diperbarui."))),
        false => invalid!(value => "Penyimpanan gagal (update-grub gagal, perubahan dikembalikan)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveRawForm {
    #[validate(required)]
    pub content: String,
}

pub async fn save_raw(session: Session, Valid(form): Valid<SaveRawForm>) -> laravel::Result<Redirect> {
    let ok = grub::write_defaults(&form.content).await;
    tracing::info!(actor = %actor(&session), ok, "grub raw save");

    match ok {
        true => Ok(Redirect::back().with("status", "/etc/default/grub disimpan dan GRUB diperbarui.")),
        false => invalid!(content => "Penyimpanan gagal (update-grub gagal, perubahan dikembalikan)."),
    }
}

pub async fn regenerate(session: Session) -> laravel::Result<Redirect> {
    let ok = grub::regenerate().await;
    tracing::info!(actor = %actor(&session), ok, "grub regenerate");

    match ok {
        true => Ok(Redirect::back().with("status", "Konfigurasi GRUB dibuat ulang (update-grub).")),
        false => Ok(Redirect::back().with("status", "update-grub gagal.")),
    }
}
