use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::services::{system, virtualmin};

pub async fn show(session: Session) -> Page {
    let domains = virtualmin::domains().await;

    inertia::render(
        "Domains",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            domains => domains.names,
            virtualminAvailable => domains.available,
        },
    )
}
