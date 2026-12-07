use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{perl, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (modules, version) = tokio::join!(perl::list(), perl::version());

    inertia::render(
        "PerlModules",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            modules,
            version,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct ModuleForm {
    #[validate(required)]
    pub module: String,
}

pub async fn install(session: Session, Valid(form): Valid<ModuleForm>) -> laravel::Result<Redirect> {
    let module = form.module.trim().to_string();
    if !perl::valid_module(&module) {
        invalid!(module => "Nama modul Perl tidak valid.");
    }

    let started = perl::start_install(&module).await;
    tracing::info!(actor = %actor(&session), module, started, "perl module install");

    match started {
        true => Ok(Redirect::back().with("status", format!("Instalasi modul {module} dimulai di background."))),
        false => invalid!(module => "Instalasi tidak dapat dimulai."),
    }
}

pub async fn uninstall(session: Session, Valid(form): Valid<ModuleForm>) -> laravel::Result<Redirect> {
    let module = form.module.trim().to_string();
    if !perl::valid_module(&module) {
        invalid!(module => "Nama modul Perl tidak valid.");
    }

    let started = perl::start_uninstall(&module).await;
    tracing::info!(actor = %actor(&session), module, started, "perl module uninstall");

    match started {
        true => Ok(Redirect::back().with("status", format!("Pencabutan modul {module} dimulai di background."))),
        false => invalid!(module => "Pencabutan gagal (modul mungkin tidak terpasang via CPAN)."),
    }
}

#[laravel::query]
pub struct OpFilters {
    pub op: Option<String>,
}

pub async fn op_log(Query(filters): Query<OpFilters>) -> EventStream {
    let op = filters.op.unwrap_or_else(|| "install".to_string());

    let Some(path) = perl::log_path(&op) else {
        return EventStream::channel(async move |_| Ok(()));
    };
    let pid = perl::pid_path(&op)
        .and_then(|path| crate::services::live_log::read_pid(&path))
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    crate::services::live_log::tail_stream(path, pid, || {
        perl::invalidate();
    })
}
