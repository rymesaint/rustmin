use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::services::{server_status, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (metrics, disks, network, logins, versions, ports, failed, processes, service_list) = tokio::join!(
        system::metrics(),
        system::disks(),
        system::network_interfaces(),
        system::recent_logins(),
        system::software_versions(),
        server_status::listening_ports(),
        server_status::failed_units(),
        system::processes(),
        crate::services::service_control::statuses(),
    );

    inertia::render(
        "SystemStatus",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            uptime => system::uptime(),
            load => system::load_average(),
            os => system::os_name(),
            kernel => system::kernel(),
            cpuModel => system::cpu_model(),
            processCount => system::running_processes(),
            metrics,
            disks,
            network,
            logins,
            versions,
            ports,
            failed,
            processes,
            services => service_list,
        },
    )
}

#[derive(Serialize)]
pub struct LightResponse {
    pub metrics: system::Metrics,
    pub services: Vec<crate::services::service_control::ServiceStatus>,
    pub processes: Vec<system::Process>,
    pub ports: Vec<server_status::ListeningPort>,
    pub failed: Vec<server_status::FailedUnit>,
}

pub async fn metrics_json() -> Json<LightResponse> {
    let light = server_status::light().await;

    Json(LightResponse {
        metrics: light.metrics,
        services: light.services,
        processes: light.processes,
        ports: light.ports,
        failed: light.failed,
    })
}
