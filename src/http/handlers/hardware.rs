use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::services::{hardware, network, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (sections, pci, usb, storage, processors, interfaces) = tokio::join!(
        hardware::dmidecode_sections(),
        hardware::pci_devices(),
        hardware::usb_devices(),
        hardware::storage_devices(),
        hardware::processors(),
        network::interfaces(),
    );

    inertia::render(
        "Hardware",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            uptime => system::uptime(),
            load => system::load_average(),
            os => system::os_name(),
            kernel => system::kernel(),
            cpuModel => system::cpu_model(),
            processCount => system::running_processes(),
            disks => system::disks().await,
            sections,
            pci,
            usb,
            storage,
            processors,
            interfaces,
        },
    )
}
