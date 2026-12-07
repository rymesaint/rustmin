use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{firewalld, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let overview = firewalld::overview().await;

    inertia::render(
        "Firewalld",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            running => overview.running,
            defaultZone => overview.default_zone,
            zones => overview.zones,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct ZoneItemForm {
    #[validate(required)]
    pub zone: String,
    #[validate(required)]
    pub item: String,
}

pub async fn add_service(session: Session, Valid(form): Valid<ZoneItemForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let item = form.item.trim().to_string();
    if !firewalld::valid_zone(&zone) || !firewalld::valid_service(&item) {
        invalid!(item => "Zona atau nama layanan tidak valid.");
    }
    let ok = firewalld::add_service(&zone, &item).await;
    tracing::info!(actor = %actor(&session), zone, item, ok, "firewalld add service");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Layanan {item} ditambahkan ke zona {zone}."))),
        false => invalid!(item => "Penambahan layanan gagal."),
    }
}

pub async fn remove_service(session: Session, Valid(form): Valid<ZoneItemForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let item = form.item.trim().to_string();
    if !firewalld::valid_zone(&zone) || !firewalld::valid_service(&item) {
        invalid!(item => "Zona atau nama layanan tidak valid.");
    }
    let ok = firewalld::remove_service(&zone, &item).await;
    tracing::info!(actor = %actor(&session), zone, item, ok, "firewalld remove service");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Layanan {item} dihapus dari zona {zone}."))),
        false => invalid!(item => "Penghapusan layanan gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ZonePortForm {
    #[validate(required)]
    pub zone: String,
    #[validate(required)]
    pub port: String,
    pub proto: Option<String>,
}

fn port_spec(form: &ZonePortForm) -> String {
    let port = form.port.trim().to_string();
    if port.contains('/') {
        return port;
    }
    let proto = form.proto.as_deref().unwrap_or("tcp").trim().to_lowercase();
    format!("{port}/{proto}")
}

pub async fn add_port(session: Session, Valid(form): Valid<ZonePortForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let spec = port_spec(&form);
    if !firewalld::valid_zone(&zone) || !firewalld::valid_port_spec(&spec) {
        invalid!(port => "Zona atau port/protokol tidak valid (contoh: 443/tcp).");
    }
    let ok = firewalld::add_port(&zone, &spec).await;
    tracing::info!(actor = %actor(&session), zone, spec, ok, "firewalld add port");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Port {spec} dibuka di zona {zone}."))),
        false => invalid!(port => "Pembukaan port gagal."),
    }
}

pub async fn remove_port(session: Session, Valid(form): Valid<ZonePortForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let spec = port_spec(&form);
    if !firewalld::valid_zone(&zone) || !firewalld::valid_port_spec(&spec) {
        invalid!(port => "Zona atau port/protokol tidak valid.");
    }
    let ok = firewalld::remove_port(&zone, &spec).await;
    tracing::info!(actor = %actor(&session), zone, spec, ok, "firewalld remove port");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Port {spec} ditutup di zona {zone}."))),
        false => invalid!(port => "Penutupan port gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct ZoneSourceForm {
    #[validate(required)]
    pub zone: String,
    #[validate(required)]
    pub source: String,
}

pub async fn add_source(session: Session, Valid(form): Valid<ZoneSourceForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let source = form.source.trim().to_string();
    if !firewalld::valid_zone(&zone) || !firewalld::valid_cidr(&source) {
        invalid!(source => "Zona atau alamat sumber tidak valid.");
    }
    let ok = firewalld::add_source(&zone, &source).await;
    tracing::info!(actor = %actor(&session), zone, source, ok, "firewalld add source");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Sumber {source} ditambahkan ke zona {zone}."))),
        false => invalid!(source => "Penambahan sumber gagal."),
    }
}

pub async fn remove_source(session: Session, Valid(form): Valid<ZoneSourceForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    let source = form.source.trim().to_string();
    if !firewalld::valid_zone(&zone) || !firewalld::valid_cidr(&source) {
        invalid!(source => "Zona atau alamat sumber tidak valid.");
    }
    let ok = firewalld::remove_source(&zone, &source).await;
    tracing::info!(actor = %actor(&session), zone, source, ok, "firewalld remove source");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Sumber {source} dihapus dari zona {zone}."))),
        false => invalid!(source => "Penghapusan sumber gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DefaultZoneForm {
    #[validate(required)]
    pub zone: String,
}

pub async fn set_default_zone(session: Session, Valid(form): Valid<DefaultZoneForm>) -> laravel::Result<Redirect> {
    let zone = form.zone.trim().to_string();
    if !firewalld::valid_zone(&zone) {
        invalid!(zone => "Nama zona tidak valid.");
    }
    let ok = firewalld::set_default_zone(&zone).await;
    tracing::info!(actor = %actor(&session), zone, ok, "firewalld default zone");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Zona default sekarang {zone}."))),
        false => invalid!(zone => "Perubahan zona default gagal."),
    }
}

pub async fn reload(session: Session) -> laravel::Result<Redirect> {
    let ok = firewalld::reload().await;
    tracing::info!(actor = %actor(&session), ok, "firewalld reload");
    match ok {
        true => Ok(Redirect::back().with("status", "Firewalld dimuat ulang.")),
        false => Ok(Redirect::back().with("status", "Reload gagal.")),
    }
}
