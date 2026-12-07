use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{network, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (interfaces, routes) = tokio::join!(network::interfaces(), network::routes());

    inertia::render(
        "Network",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            interfaces,
            routes,
            currentHostname => network::hostname(),
            nameservers => network::nameservers(),
            resolvConf => network::resolv_conf(),
            hostsContent => network::hosts_content(),
            netplanContent => network::netplan_content(),
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct IfaceForm {
    #[validate(required)]
    pub iface: String,
}

pub async fn iface_up(session: Session, Valid(form): Valid<IfaceForm>) -> laravel::Result<Redirect> {
    let iface = form.iface.trim().to_string();
    if !network::valid_iface(&iface) {
        invalid!(iface => "Antarmuka tidak ditemukan.");
    }
    let ok = network::iface_up(&iface).await;
    tracing::info!(actor = %actor(&session), iface, ok, "iface up");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Antarmuka {iface} diaktifkan."))),
        false => invalid!(iface => "Pengaktifan antarmuka gagal."),
    }
}

pub async fn iface_down(session: Session, Valid(form): Valid<IfaceForm>) -> laravel::Result<Redirect> {
    let iface = form.iface.trim().to_string();
    if !network::valid_iface(&iface) || iface == "lo" {
        invalid!(iface => "Antarmuka tidak ditemukan.");
    }
    let ok = network::iface_down(&iface).await;
    tracing::info!(actor = %actor(&session), iface, ok, "iface down");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Antarmuka {iface} dinonaktifkan."))),
        false => invalid!(iface => "Penonaktifan ditolak (antarmuka ini pemilik rute default) atau gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RouteForm {
    #[validate(required)]
    pub destination: String,
    pub via: Option<String>,
    pub dev: Option<String>,
    pub metric: Option<String>,
}

pub async fn route_add(session: Session, Valid(form): Valid<RouteForm>) -> laravel::Result<Redirect> {
    let destination = form.destination.trim().to_string();
    let via = form.via.unwrap_or_default().trim().to_string();
    let dev = form.dev.unwrap_or_default().trim().to_string();
    let metric = form.metric.unwrap_or_default().trim().to_string();

    if !network::valid_dest(&destination)
        || (!via.is_empty() && !network::valid_ipv4(&via))
        || (!dev.is_empty() && !network::valid_iface(&dev))
        || (!metric.is_empty() && metric.parse::<u32>().is_err())
    {
        invalid!(destination => "Rute tidak valid.");
    }

    let ok = network::route_add(&destination, &via, &dev, &metric).await;
    tracing::info!(actor = %actor(&session), destination, via, dev, metric, ok, "route add");
    match ok {
        true => Ok(Redirect::back().with("status", "Rute ditambahkan (runtime, belum persisten).")),
        false => invalid!(destination => "Penambahan rute gagal."),
    }
}

pub async fn route_del(session: Session, Valid(form): Valid<RouteForm>) -> laravel::Result<Redirect> {
    let destination = form.destination.trim().to_string();
    let via = form.via.unwrap_or_default().trim().to_string();
    let dev = form.dev.unwrap_or_default().trim().to_string();
    let metric = form.metric.unwrap_or_default().trim().to_string();

    if !network::valid_dest(&destination)
        || (!via.is_empty() && !network::valid_ipv4(&via))
        || (!dev.is_empty() && !network::valid_iface(&dev))
        || (!metric.is_empty() && metric.parse::<u32>().is_err())
    {
        invalid!(destination => "Rute tidak valid.");
    }

    let ok = network::route_del(&destination, &via, &dev, &metric).await;
    tracing::info!(actor = %actor(&session), destination, via, dev, metric, ok, "route delete");
    match ok {
        true => Ok(Redirect::back().with("status", "Rute dihapus (runtime).")),
        false => invalid!(destination => "Penghapusan rute gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct HostnameForm {
    #[validate(required)]
    pub hostname: String,
}

pub async fn set_hostname(session: Session, Valid(form): Valid<HostnameForm>) -> laravel::Result<Redirect> {
    let hostname = form.hostname.trim().to_string();
    if !network::valid_hostname(&hostname) {
        invalid!(hostname => "Nama host tidak valid.");
    }
    let ok = network::set_hostname(&hostname).await;
    tracing::info!(actor = %actor(&session), hostname, ok, "hostname set");
    match ok {
        true => Ok(Redirect::back().with("status", format!("Nama host diubah ke {hostname}."))),
        false => invalid!(hostname => "Perubahan nama host gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DnsForm {
    pub nameservers: Vec<String>,
}

pub async fn apply_dns(session: Session, Valid(form): Valid<DnsForm>) -> laravel::Result<Redirect> {
    let nameservers: Vec<String> = form
        .nameservers
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();

    if nameservers.is_empty() || nameservers.iter().any(|ip| !network::valid_ipv4(ip)) {
        invalid!(nameservers => "Daftar nameserver tidak valid.");
    }

    let ok = network::apply_dns(&nameservers).await;
    tracing::info!(actor = %actor(&session), count = nameservers.len(), ok, "dns apply");
    match ok {
        true => Ok(Redirect::back().with("status", "resolv.conf diperbarui.")),
        false => invalid!(nameservers => "Pembaruan resolv.conf gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct RawContentForm {
    #[validate(required)]
    pub content: String,
}

pub async fn save_dns_raw(session: Session, Valid(form): Valid<RawContentForm>) -> laravel::Result<Redirect> {
    let ok = network::save_dns_raw(&form.content).await;
    tracing::info!(actor = %actor(&session), ok, "dns raw save");
    match ok {
        true => Ok(Redirect::back().with("status", "resolv.conf disimpan.")),
        false => invalid!(content => "Isi resolv.conf tidak valid."),
    }
}

pub async fn save_hosts(session: Session, Valid(form): Valid<RawContentForm>) -> laravel::Result<Redirect> {
    let ok = network::save_hosts(&form.content).await;
    tracing::info!(actor = %actor(&session), ok, "hosts save");
    match ok {
        true => Ok(Redirect::back().with("status", "/etc/hosts disimpan.")),
        false => invalid!(content => "Isi /etc/hosts tidak valid."),
    }
}
