use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{cups, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let installed = cups::installed().await;
    let (printers, service_status, status_text) = if installed {
        tokio::join!(cups::printers(), cups::service_status(), cups::status_text())
    } else {
        (Vec::new(), String::new(), String::new())
    };

    let mut jobs = Vec::new();
    for printer in &printers {
        let list = cups::jobs(&printer.name).await;
        jobs.push(serde_json::json!({
            "printer": printer.name,
            "jobs": list,
        }));
    }

    inertia::render(
        "Printers",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            installed,
            printers,
            serviceStatus => service_status,
            statusText => status_text,
            jobs,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct AddPrinterForm {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub uri: String,
    pub model: Option<String>,
}

pub async fn add(session: Session, Valid(form): Valid<AddPrinterForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let uri = form.uri.trim().to_string();
    let model = form.model.unwrap_or_default().trim().to_string();

    if !cups::valid_printer_name(&name) || !cups::valid_uri(&uri) || !cups::valid_model(&model) {
        invalid!(name => "Nama printer, URI, atau model tidak valid.");
    }

    let ok = cups::add(&name, &uri, &model).await;
    tracing::info!(actor = %actor(&session), name, ok, "printer add");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Printer {name} ditambahkan."))),
        false => invalid!(name => "Penambahan printer gagal (CUPS tidak merespons atau URI tidak terjangkau)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct PrinterForm {
    #[validate(required)]
    pub name: String,
    pub action: Option<String>,
}

pub async fn printer_action(session: Session, Valid(form): Valid<PrinterForm>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let action = form.action.unwrap_or_default().trim().to_lowercase();

    if !cups::valid_printer_name(&name) {
        invalid!(name => "Nama printer tidak valid.");
    }

    let ok = match action.as_str() {
        "enable" => cups::enable(&name).await,
        "disable" => cups::disable(&name).await,
        "delete" => cups::delete(&name).await,
        "default" => cups::set_default(&name).await,
        _ => false,
    };
    tracing::info!(actor = %actor(&session), name, action, ok, "printer action");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Printer {name}: {action} berhasil."))),
        false => invalid!(name => "Perintah printer gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CancelJobForm {
    #[validate(required)]
    pub job: String,
}

pub async fn cancel(session: Session, Valid(form): Valid<CancelJobForm>) -> laravel::Result<Redirect> {
    let job = form.job.trim().to_string();
    if !cups::valid_job_id(&job) {
        invalid!(job => "ID pekerjaan tidak valid.");
    }

    let ok = cups::cancel(&job).await;
    tracing::info!(actor = %actor(&session), job, ok, "printer cancel job");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Pekerjaan {job} dibatalkan."))),
        false => invalid!(job => "Pembatalan pekerjaan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ServiceForm {
    #[validate(required)]
    pub action: String,
}

pub async fn service_control(session: Session, Valid(form): Valid<ServiceForm>) -> laravel::Result<Redirect> {
    let action = form.action.trim().to_lowercase();
    if !matches!(action.as_str(), "start" | "stop" | "restart") {
        invalid!(action => "Aksi layanan tidak valid.");
    }

    let ok = cups::service_control(&action).await;
    tracing::info!(actor = %actor(&session), action, ok, "cups service");
    match ok {
        true => Ok(Redirect::back().with("status", format!("CUPS: {action} berhasil."))),
        false => invalid!(action => "Perintah layanan CUPS gagal."),
    }
}

pub async fn setup(session: Session) -> laravel::Result<Redirect> {
    let started = cups::start_setup().await;
    tracing::info!(actor = %actor(&session), started, "cups setup");
    match started {
        true => Ok(Redirect::back().with("status", "Instalasi CUPS dimulai di background.")),
        false => Ok(Redirect::back().with("status", "Instalasi tidak dapat dimulai.")),
    }
}

pub async fn setup_log() -> EventStream {
    let Some(path) = cups::log_path("setup") else {
        return EventStream::channel(async move |_| Ok(()));
    };
    let pid = cups::pid_path("setup")
        .and_then(|path| crate::services::live_log::read_pid(&path))
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    crate::services::live_log::tail_stream(path, pid, || {})
}
