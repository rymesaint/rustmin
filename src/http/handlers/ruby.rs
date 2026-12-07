use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{ruby, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (gems, version) = tokio::join!(ruby::list(), ruby::version());

    inertia::render(
        "RubyGems",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            gems,
            version,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct InstallGem {
    #[validate(required)]
    pub name: String,
    pub version: Option<String>,
}

pub async fn install(session: Session, Valid(form): Valid<InstallGem>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let version = form.version.as_deref().map(str::trim).filter(|v| !v.is_empty());

    if !ruby::valid_name(&name) {
        invalid!(name => "Nama gem tidak valid.");
    }
    if let Some(version) = version
        && !ruby::valid_version(version)
    {
        invalid!(version => "Versi gem tidak valid.");
    }

    let started = ruby::start_install(&name, version).await;
    tracing::info!(actor = %actor(&session), name, version, started, "ruby gem install");

    match started {
        true => Ok(Redirect::back().with("status", format!("Instalasi gem {name} dimulai di background."))),
        false => invalid!(name => "Instalasi tidak dapat dimulai."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UninstallGem {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub version: String,
}

pub async fn uninstall(session: Session, Valid(form): Valid<UninstallGem>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let version = form.version.trim().to_string();

    if !ruby::valid_name(&name) || !ruby::valid_version(&version) {
        invalid!(name => "Nama atau versi gem tidak valid.");
    }

    let started = ruby::start_uninstall(&name, &version).await;
    tracing::info!(actor = %actor(&session), name, version, started, "ruby gem uninstall");

    match started {
        true => Ok(Redirect::back().with(
            "status",
            format!("Pencabutan gem {name} {version} dimulai di background."),
        )),
        false => invalid!(name => "Pencabutan tidak dapat dimulai."),
    }
}

#[laravel::query]
pub struct OpFilters {
    pub op: Option<String>,
}

pub async fn op_log(Query(filters): Query<OpFilters>) -> EventStream {
    let op = filters.op.unwrap_or_else(|| "install".to_string());

    let Some(path) = ruby::log_path(&op) else {
        return EventStream::channel(async move |_| Ok(()));
    };
    let pid = ruby::pid_path(&op)
        .and_then(|path| crate::services::live_log::read_pid(&path))
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    crate::services::live_log::tail_stream(path, pid, || {})
}
