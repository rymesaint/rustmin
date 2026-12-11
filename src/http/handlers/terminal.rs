use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::services::{system, terminal};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let user = actor(&session);
    let cwd = if user.is_empty() || user == "root" {
        "/root".to_string()
    } else {
        format!("/home/{user}")
    };

    inertia::render(
        "Terminal",
        props! {
            user => user.clone(),
            hostname => system::hostname(),
            cwd,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct RunCommand {
    #[validate(required)]
    pub command: String,
    #[validate(required)]
    pub cwd: String,
}

#[derive(Serialize)]
pub struct RunResponse {
    pub ok: bool,
    pub output: String,
    pub exit_code: i32,
    pub truncated: bool,
    pub message: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct CompleteCommand {
    #[validate(required)]
    pub cwd: String,
    pub word: Option<String>,
    pub command_position: Option<String>,
}

#[derive(Serialize)]
pub struct CompleteResponse {
    pub candidates: Vec<String>,
}

pub async fn complete(Valid(form): Valid<CompleteCommand>) -> laravel::Result<Json<CompleteResponse>> {
    let cwd = form.cwd.trim().to_string();
    let word = form.word.unwrap_or_default();
    let is_command = form.command_position.as_deref() == Some("1");

    let candidates = if terminal::valid_cwd(&cwd) {
        terminal::complete_root(&cwd, &word, is_command).await
    } else {
        Vec::new()
    };

    Ok(Json(CompleteResponse { candidates }))
}

pub async fn run(session: Session, Valid(form): Valid<RunCommand>) -> laravel::Result<Json<RunResponse>> {
    let command = form.command.trim().to_string();
    let cwd = form.cwd.trim().to_string();

    if !terminal::valid_cwd(&cwd) || !terminal::valid_command(&command) {
        tracing::info!(actor = %actor(&session), cwd, ok = false, "terminal rejected");
        return Ok(Json(RunResponse {
            ok: false,
            output: String::new(),
            exit_code: -1,
            truncated: false,
            message: "Perintah atau direktori kerja tidak valid.".to_string(),
        }));
    }

    let result = terminal::run(&cwd, &command).await;
    tracing::info!(actor = %actor(&session), cwd, command, ok = result.is_some(), "terminal run");

    Ok(Json(match result {
        Some(result) => RunResponse {
            ok: true,
            output: result.output,
            exit_code: result.exit_code,
            truncated: result.truncated,
            message: String::new(),
        },
        None => RunResponse {
            ok: false,
            output: String::new(),
            exit_code: -1,
            truncated: false,
            message: "Terminal gagal menjalankan perintah.".to_string(),
        },
    }))
}
