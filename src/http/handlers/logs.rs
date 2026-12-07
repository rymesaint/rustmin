use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::services::{logs, service_control, system};

#[laravel::query]
#[derive(Serialize)]
pub struct LogFilters {
    pub unit: Option<String>,
    pub priority: Option<String>,
    pub file: Option<String>,
    #[default = 200]
    #[validate(min_value(1), max_value(1000))]
    pub lines: u32,
}

pub async fn show(session: Session, Query(filters): Query<LogFilters>) -> Page {
    let file = filters.file.clone().filter(|key| !key.is_empty());

    let entries = match &file {
        Some(key) => logs::file(key).await,
        None => logs::journal(filters.unit.as_deref(), filters.priority.as_deref(), filters.lines).await,
    };

    let units: Vec<String> = service_control::allowed_names()
        .iter()
        .copied()
        .map(str::to_string)
        .collect();

    inertia::render(
        "Logs",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            entries,
            filters,
            file,
            files => logs::files(),
            priorities => logs::PRIORITIES,
            units,
        },
    )
}

pub async fn stream(Query(filters): Query<LogFilters>) -> EventStream {
    let mut command = match filters.file.as_deref().filter(|key| !key.is_empty()) {
        Some(key) => match logs::follow_file_command(key) {
            Some(cmd) => cmd,
            None => logs::follow_command(filters.unit.as_deref(), filters.priority.as_deref()),
        },
        None => logs::follow_command(filters.unit.as_deref(), filters.priority.as_deref()),
    };

    EventStream::channel(async move |sender| {
        let Ok(mut child) = command.spawn() else {
            return Ok(());
        };

        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return Ok(());
        };

        let mut lines = BufReader::new(stdout).lines();

        while let Ok(Some(line)) = lines.next_line().await {
            if sender.send(line).await.is_err() {
                break;
            }
        }

        let _ = child.kill().await;
        let _ = child.wait().await;

        Ok(())
    })
}
