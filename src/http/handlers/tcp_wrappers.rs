use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{system, tcp_wrappers};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    inertia::render(
        "TcpWrappers",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            rules => tcp_wrappers::rules(),
            allowContent => tcp_wrappers::read_file("allow"),
            denyContent => tcp_wrappers::read_file("deny"),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct AddRuleForm {
    #[validate(required)]
    pub file: String,
    #[validate(required)]
    pub daemon: String,
    #[validate(required)]
    pub clients: String,
}

pub async fn add_rule(session: Session, Valid(form): Valid<AddRuleForm>) -> laravel::Result<Redirect> {
    let file = form.file.trim().to_string();
    let daemon = form.daemon.trim().to_string();
    let clients = form.clients.trim().to_string();

    if !tcp_wrappers::valid_file(&file)
        || !tcp_wrappers::valid_daemon(&daemon)
        || !tcp_wrappers::valid_clients(&clients)
    {
        invalid!(daemon => "File, daemon, atau daftar klien tidak valid.");
    }

    let ok = tcp_wrappers::add(&file, &daemon, &clients).await;
    tracing::info!(actor = %actor(&session), file, daemon, ok, "tcp wrappers add");
    match ok {
        true => Ok(Redirect::back().with("status", "Rule TCP wrappers ditambahkan.")),
        false => invalid!(daemon => "Penambahan rule gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteRuleForm {
    #[validate(required)]
    pub file: String,
    pub index: u32,
}

pub async fn delete_rule(session: Session, Valid(form): Valid<DeleteRuleForm>) -> laravel::Result<Redirect> {
    let file = form.file.trim().to_string();
    if !tcp_wrappers::valid_file(&file) || form.index < 1 {
        invalid!(file => "File atau nomor rule tidak valid.");
    }

    let ok = tcp_wrappers::delete(&file, form.index).await;
    tracing::info!(actor = %actor(&session), file, index = form.index, ok, "tcp wrappers delete");
    match ok {
        true => Ok(Redirect::back().with("status", "Rule dihapus.")),
        false => invalid!(file => "Penghapusan rule gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SaveFileForm {
    #[validate(required)]
    pub file: String,
    #[validate(required)]
    pub content: String,
}

pub async fn save_file(session: Session, Valid(form): Valid<SaveFileForm>) -> laravel::Result<Redirect> {
    let file = form.file.trim().to_string();
    if !tcp_wrappers::valid_file(&file) {
        invalid!(file => "File tidak valid.");
    }

    let ok = tcp_wrappers::write_file(&file, &form.content).await;
    tracing::info!(actor = %actor(&session), file, ok, "tcp wrappers save");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("hosts.{} disimpan.", if file == "allow" { "allow" } else { "deny" }),
        )),
        false => invalid!(content => "Isi file tidak valid (format: daemon: klien per baris)."),
    }
}
