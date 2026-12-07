use std::path::Path;

use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{nis, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let installed = nis::installed().await;
    let (ypwhich, ypbind_status, ypserv_status, rpcbind_status, maps, securenets) = tokio::join!(
        nis::ypwhich(),
        nis::service_status("ypbind"),
        nis::service_status("ypserv"),
        nis::service_status("rpcbind"),
        nis::maps(),
        nis::read_file("securenets"),
    );

    inertia::render(
        "Nis",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            installed,
            client => nis::client_config(),
            defaultNis => nis::default_nis(),
            nsswitch => nis::nsswitch_lines(),
            ypwhich,
            ypbindStatus => ypbind_status,
            ypservStatus => ypserv_status,
            rpcbindStatus => rpcbind_status,
            maps,
            securenets,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct ClientApplyForm {
    #[validate(required)]
    pub domain: String,
    pub servers: Vec<String>,
}

pub async fn client_apply(session: Session, Valid(form): Valid<ClientApplyForm>) -> laravel::Result<Redirect> {
    let domain = form.domain.trim().to_string();
    let servers: Vec<String> = form
        .servers
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();

    if !nis::valid_domain(&domain) || servers.is_empty() || servers.iter().any(|s| !nis::valid_server(s)) {
        invalid!(domain => "Domain atau daftar server NIS tidak valid.");
    }

    let ok = nis::client_apply(&domain, &servers).await;
    tracing::info!(actor = %actor(&session), domain, count = servers.len(), ok, "nis client apply");
    match ok {
        true => Ok(Redirect::back().with("status", "Konfigurasi NIS client diterapkan dan ypbind dimulai ulang.")),
        false => invalid!(domain => "Penerapan konfigurasi client gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ServerApplyForm {
    pub nissserver: Option<bool>,
    pub nisclient: Option<bool>,
}

pub async fn server_apply(session: Session, Valid(form): Valid<ServerApplyForm>) -> laravel::Result<Redirect> {
    let ok = nis::server_apply(form.nissserver.unwrap_or(false), form.nisclient.unwrap_or(false)).await;
    tracing::info!(actor = %actor(&session), ok, "nis server apply");
    match ok {
        true => Ok(Redirect::back().with("status", "/etc/default/nis diperbarui.")),
        false => Ok(Redirect::back().with("status", "Pembaruan konfigurasi server gagal.")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct NisServiceForm {
    #[validate(required)]
    pub service: String,
    #[validate(required)]
    pub action: String,
}

pub async fn service_control(session: Session, Valid(form): Valid<NisServiceForm>) -> laravel::Result<Redirect> {
    let service = form.service.trim().to_string();
    let action = form.action.trim().to_string();
    if !nis::valid_service(&service) || !nis::valid_action(&action) {
        invalid!(service => "Layanan atau aksi tidak valid.");
    }

    let ok = nis::service_control(&service, &action).await;
    tracing::info!(actor = %actor(&session), service, action, ok, "nis service");
    match ok {
        true => Ok(Redirect::back().with("status", format!("{service}: {action} berhasil."))),
        false => invalid!(service => "Perintah layanan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct TableSaveForm {
    #[validate(required)]
    pub map: String,
    #[validate(required)]
    pub content: String,
}

pub async fn table_read(Query(filters): Query<TableFilters>) -> Json<NisReadResponse> {
    let map = filters.map.unwrap_or_default();
    match nis::table_read(&map).await {
        Ok(content) => Json(NisReadResponse {
            map,
            content,
            exists: true,
            message: String::new(),
        }),
        Err(message) => Json(NisReadResponse {
            map,
            content: String::new(),
            exists: false,
            message,
        }),
    }
}

#[laravel::query]
pub struct TableFilters {
    pub map: Option<String>,
}

#[derive(serde::Serialize)]
pub struct NisReadResponse {
    pub map: String,
    pub content: String,
    pub exists: bool,
    pub message: String,
}

pub async fn table_save(session: Session, Valid(form): Valid<TableSaveForm>) -> laravel::Result<Redirect> {
    let map = form.map.trim().to_string();
    if !nis::valid_map_name(&map) {
        invalid!(map => "Nama map tidak valid.");
    }

    let ok = nis::table_write(&map, &form.content).await;
    tracing::info!(actor = %actor(&session), map, ok, "nis table save");
    match ok {
        true => Ok(Redirect::back().with(
            "status",
            format!("Map {map} disimpan. Jalankan Buat ulang map agar berlaku."),
        )),
        false => invalid!(map => "Penyimpanan map gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SecurenetsForm {
    #[validate(required)]
    pub content: String,
}

pub async fn securenets_save(session: Session, Valid(form): Valid<SecurenetsForm>) -> laravel::Result<Redirect> {
    let ok = nis::write_securenets(&form.content).await;
    tracing::info!(actor = %actor(&session), ok, "nis securenets save");
    match ok {
        true => Ok(Redirect::back().with("status", "securenets disimpan. Restart ypserv agar berlaku.")),
        false => invalid!(content => "Isi securenets tidak valid (format: IP dan opsional netmask per baris)."),
    }
}

pub async fn make_maps(session: Session) -> laravel::Result<Redirect> {
    let started = nis::start_make_maps().await;
    tracing::info!(actor = %actor(&session), started, "nis make maps");
    match started {
        true => Ok(Redirect::back().with("status", "Pembuatan ulang map NIS dimulai di background.")),
        false => Ok(Redirect::back().with("status", "Pembuatan map tidak dapat dimulai.")),
    }
}

pub async fn setup(session: Session) -> laravel::Result<Redirect> {
    let started = nis::start_setup().await;
    tracing::info!(actor = %actor(&session), started, "nis setup install");
    match started {
        true => Ok(Redirect::back().with("status", "Instalasi paket NIS dimulai di background.")),
        false => Ok(Redirect::back().with("status", "Instalasi tidak dapat dimulai.")),
    }
}

#[laravel::query]
pub struct OpFilters {
    pub op: Option<String>,
}

pub async fn op_log(Query(filters): Query<OpFilters>) -> EventStream {
    let op = filters.op.unwrap_or_else(|| "setup".to_string());

    let Some(path) = nis::log_path(&op) else {
        return EventStream::channel(async move |_| Ok(()));
    };
    let pid = nis::pid_path(&op)
        .and_then(|path| crate::services::live_log::read_pid(&path))
        .filter(|pid| Path::new(&format!("/proc/{pid}")).exists());

    crate::services::live_log::tail_stream(path, pid, || {})
}
