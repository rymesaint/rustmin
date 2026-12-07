use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::services::{bandwidth, system};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let sample = bandwidth::sample().await;

    inertia::render(
        "Bandwidth",
        props! {
            user => actor(&session),
            hostname => system::hostname(),
            uptime => system::uptime(),
            interfaces => sample.interfaces,
        },
    )
}

pub async fn metrics_json() -> Json<bandwidth::BandwidthSample> {
    Json(bandwidth::sample().await)
}
