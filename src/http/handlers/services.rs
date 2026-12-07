use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::services::{service_control, system};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Start,
    Stop,
    Restart,
    Reload,
}

impl Action {
    fn as_str(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Stop => "stop",
            Action::Restart => "restart",
            Action::Reload => "reload",
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct Control {
    #[validate(required)]
    pub action: Action,
}

pub async fn show(session: Session) -> Page {
    inertia::render(
        "Services",
        props! {
            user => session.get::<String>("panel_username").unwrap_or_default(),
            hostname => system::hostname(),
            services => service_control::statuses().await,
        },
    )
}

pub async fn control(
    session: Session,
    Params(service): Params<String>,
    Valid(form): Valid<Control>,
) -> laravel::Result<Redirect> {
    if !service_control::allowed(&service) {
        invalid!(action => "Layanan tersebut tidak dapat dikontrol dari panel.");
    }

    if matches!(form.action, Action::Start)
        && let Some(conflict) = service_control::webserver_conflict(&service).await
    {
        let user = session.get::<String>("panel_username").unwrap_or_default();
        tracing::info!(service = %service, user, blocked = true, "service start blocked by webserver conflict");
        invalid!(action => conflict);
    }

    let ok = service_control::control(&service, form.action.as_str()).await;

    let user = session.get::<String>("panel_username").unwrap_or_default();
    tracing::info!(
        service = %service,
        action = form.action.as_str(),
        user,
        ok,
        "service control"
    );

    match ok {
        true => Ok(Redirect::back().with("status", format!("{} {} berhasil.", form.action.as_str(), service))),
        false => invalid!(action => "Perintah gagal dijalankan. Cek log server."),
    }
}
