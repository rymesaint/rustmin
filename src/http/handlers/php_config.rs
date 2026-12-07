use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{php_config, system};

#[laravel::query]
#[derive(Serialize)]
pub struct PhpFilters {
    pub version: Option<String>,
    pub sapi: Option<String>,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session, Query(filters): Query<PhpFilters>) -> Page {
    let versions = php_config::versions();
    let version = filters
        .version
        .clone()
        .filter(|version| versions.iter().any(|item| &item.version == version))
        .unwrap_or_else(|| {
            versions
                .iter()
                .find(|item| item.sapis.iter().any(|sapi| sapi == "fpm"))
                .or_else(|| versions.first())
                .map(|item| item.version.clone())
                .unwrap_or_else(|| "8.3".to_string())
        });

    let sapis = versions
        .iter()
        .find(|item| item.version == version)
        .map(|item| item.sapis.clone())
        .unwrap_or_default();
    let sapi = filters
        .sapi
        .clone()
        .filter(|sapi| sapis.contains(sapi))
        .unwrap_or_else(|| {
            if sapis.iter().any(|item| item == "fpm") {
                "fpm".to_string()
            } else {
                sapis.first().cloned().unwrap_or_else(|| "cli".to_string())
            }
        });

    let (effective, raw) = tokio::join!(
        php_config::effective(&version, &sapi),
        php_config::read_ini(&version, &sapi),
    );

    inertia::render(
        "PhpConfiguration",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            versions,
            schema => php_config::schema(),
            version,
            sapi,
            effective,
            rawContent => raw.unwrap_or_default(),
            extensions => php_config::extensions(&version, &sapi),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct SetPhpValue {
    #[validate(required)]
    pub version: String,
    #[validate(required)]
    pub sapi: String,
    #[validate(required)]
    pub directive: String,
    pub value: Option<String>,
}

pub async fn set_value(session: Session, Valid(form): Valid<SetPhpValue>) -> laravel::Result<Redirect> {
    let version = form.version.trim().to_string();
    let sapi = form.sapi.trim().to_string();
    let directive = form.directive.trim().to_string();
    let value = form.value.unwrap_or_default().trim().to_string();

    if !php_config::valid_combo(&version, &sapi) || !php_config::validate_value(&directive, &value) {
        invalid!(value => "Nilai tidak valid untuk pengaturan ini.");
    }

    let ok = php_config::set_value(&version, &sapi, &directive, &value).await;
    tracing::info!(actor = %actor(&session), version, sapi, directive, ok, "php ini set");

    match ok {
        true => Ok(Redirect::back().with("status", format!("{directive} disimpan untuk PHP {version} ({sapi})."))),
        false => invalid!(value => "Penyimpanan php.ini gagal (divalidasi php -c)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveRawPhp {
    #[validate(required)]
    pub version: String,
    #[validate(required)]
    pub sapi: String,
    #[validate(required)]
    pub content: String,
}

pub async fn save_raw(session: Session, Valid(form): Valid<SaveRawPhp>) -> laravel::Result<Redirect> {
    let version = form.version.trim().to_string();
    let sapi = form.sapi.trim().to_string();

    if !php_config::valid_combo(&version, &sapi) {
        invalid!(version => "Kombinasi versi dan SAPI tidak ditemukan.");
    }

    let ok = php_config::write_raw(&version, &sapi, &form.content).await;
    tracing::info!(actor = %actor(&session), version, sapi, ok, "php ini raw save");

    match ok {
        true => Ok(Redirect::back().with("status", format!("php.ini PHP {version} ({sapi}) disimpan."))),
        false => invalid!(content => "Penyimpanan php.ini gagal (divalidasi php -c)."),
    }
}
