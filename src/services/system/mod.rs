mod host;
mod metrics;
mod packages;

pub use host::{
    DiskUsage, NetworkInterface, Process, cpu_model, disks, hostname, kernel, load_average, network_interfaces,
    os_name, processes, recent_logins, running_processes, services, uptime,
};
pub use metrics::{Metrics, Usage, cpu_usage, disk_summary, memory, metrics, swap};
pub use packages::{
    Package, Repository, Schedule, UpdateSummary, Version, add_repository, invalidate_packages, package_updates,
    remove_repository, repositories, schedule, set_repository_enabled, software_versions, update_schedule,
    upgradable_packages, upgrade_packages, upgrade_running,
};

pub(crate) fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}
