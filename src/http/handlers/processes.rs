use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{processes, system};

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Processes",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            processes => processes::list().await,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct KillProcess {
    pub pid: u32,
    #[validate(required)]
    pub signal: String,
}

pub async fn kill(session: Session, Valid(form): Valid<KillProcess>) -> laravel::Result<Redirect> {
    let signal = form.signal.trim().to_uppercase();

    if form.pid <= 1 {
        invalid!(pid => "Proses tidak valid.");
    }

    if signal != "TERM" && signal != "KILL" {
        invalid!(signal => "Sinyal tidak valid.");
    }

    let ok = processes::kill(form.pid, &signal).await;

    let actor = session.get::<String>("panel_username").unwrap_or_default();
    tracing::info!(actor, pid = form.pid, signal, ok, "process kill");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Sinyal {signal} dikirim ke proses {}.", form.pid))),
        false => invalid!(pid => "Gagal mengirim sinyal ke proses."),
    }
}
