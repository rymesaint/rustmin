use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::services::{service_control, system, virtualmin};

pub async fn show(session: Session) -> Page {
    let (service_list, domains, metrics, processes, network, disks, logins, versions, packages) = tokio::join!(
        service_control::statuses(),
        virtualmin::domains(),
        system::metrics(),
        system::processes(),
        system::network_interfaces(),
        system::disks(),
        system::recent_logins(),
        system::software_versions(),
        system::upgradable_packages(),
    );

    let updates = system::UpdateSummary {
        total: packages.len(),
        security: packages.iter().filter(|package| package.security).count(),
    };

    let ip_address = network
        .iter()
        .flat_map(|iface| iface.addresses.iter())
        .find_map(|address| {
            let ip = address.split_whitespace().nth(1)?.split('/').next()?;
            let parsed: std::net::IpAddr = ip.parse().ok()?;
            (!parsed.is_loopback()).then(|| ip.to_string())
        })
        .unwrap_or_default();

    inertia::render(
        "Dashboard",
        props! {
            name => laravel::config().app.name.clone(),
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            ipAddress => ip_address,
            uptime => system::uptime(),
            load => system::load_average(),
            os => system::os_name(),
            kernel => system::kernel(),
            cpuModel => system::cpu_model(),
            metrics => metrics,
            services => service_list,
            processCount => system::running_processes(),
            processes,
            network,
            disks,
            logins,
            versions,
            updates,
            packages,
            domains => domains.names,
            virtualminAvailable => domains.available,
        },
    )
}

pub async fn metrics() -> Json<system::Metrics> {
    Json(system::metrics().await)
}
