use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::services::{filesystems, system};

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Filesystems",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            mounts => filesystems::mounts().await,
            entries => filesystems::fstab().await,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct MountPoint {
    #[validate(required)]
    pub mountpoint: String,
}

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn mount(session: Session, Valid(form): Valid<MountPoint>) -> laravel::Result<Redirect> {
    control(&session, &form.mountpoint, true).await
}

pub async fn unmount(session: Session, Valid(form): Valid<MountPoint>) -> laravel::Result<Redirect> {
    control(&session, &form.mountpoint, false).await
}

async fn control(session: &Session, mountpoint: &str, mount: bool) -> laravel::Result<Redirect> {
    let mp = mountpoint.trim().to_string();

    if mp == "/" || !mp.starts_with('/') {
        invalid!(mountpoint => "Mount point tidak valid.");
    }

    let ok = if mount {
        filesystems::mount(&mp).await
    } else {
        filesystems::unmount(&mp).await
    };

    tracing::info!(actor = %actor(session), mountpoint = %mp, mount, ok, "filesystem control");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            if mount {
                format!("{mp} dipasang.")
            } else {
                format!("{mp} dilepas.")
            },
        )),
        false => invalid!(mountpoint => "Operasi filesystem gagal."),
    }
}
