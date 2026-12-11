use laravel::prelude::*;
use serde::Serialize;

use crate::services::{accounts, system, terminal, virtual_servers as vs};

fn actor(session: &Session) -> String {
    session.get::<String>("panel_username").unwrap_or_default()
}

#[laravel::query]
#[derive(Serialize)]
pub struct TerminalFilters {
    pub domain: Option<String>,
}

#[derive(Serialize)]
pub struct TerminalDataResponse {
    pub domain: String,
    pub username: String,
    pub home: String,
    pub hostname: String,
    pub account_exists: bool,
}

pub async fn data(Query(filters): Query<TerminalFilters>) -> Json<TerminalDataResponse> {
    let domain = filters.domain.unwrap_or_default().trim().to_lowercase();
    let hostname = system::hostname();

    let Some(info) = vs::info(&domain).await else {
        return Json(TerminalDataResponse {
            domain,
            username: String::new(),
            home: String::new(),
            hostname,
            account_exists: false,
        });
    };

    let account = accounts::find_user(&info.username);
    let home = match &account {
        Some(account) => {
            let info_home = info.home.trim_end_matches('/');
            if info_home == account.home || info_home.starts_with(&format!("{}/", account.home)) {
                info_home.to_string()
            } else {
                account.home.clone()
            }
        }
        None => info.home.trim_end_matches('/').to_string(),
    };

    Json(TerminalDataResponse {
        domain,
        username: info.username.clone(),
        home,
        hostname,
        account_exists: account.is_some(),
    })
}

#[laravel::input]
#[validate(anyone)]
pub struct CompleteForm {
    #[validate(required)]
    pub domain: String,
    #[validate(required)]
    pub cwd: String,
    pub word: Option<String>,
    pub command_position: Option<String>,
}

#[derive(Serialize)]
pub struct CompleteResponse {
    pub candidates: Vec<String>,
}

pub async fn complete(Valid(form): Valid<CompleteForm>) -> laravel::Result<Json<CompleteResponse>> {
    let domain = form.domain.trim().to_lowercase();
    let cwd = form.cwd.trim().to_string();
    let word = form.word.unwrap_or_default();
    let is_command = form.command_position.as_deref() == Some("1");

    let empty = Json(CompleteResponse { candidates: Vec::new() });
    let Some(info) = vs::info(&domain).await else {
        return Ok(empty);
    };
    let Some(account) = accounts::find_user(&info.username) else {
        return Ok(empty);
    };
    if !terminal::valid_vs_cwd(&account.home, &cwd) {
        return Ok(empty);
    }

    let candidates = terminal::complete_as_user(&info.username, &account.home, &cwd, &word, is_command).await;

    Ok(Json(CompleteResponse { candidates }))
}

#[laravel::input]
#[validate(anyone)]
pub struct RunForm {
    #[validate(required)]
    pub domain: String,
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

fn reject(message: &str) -> Json<RunResponse> {
    Json(RunResponse {
        ok: false,
        output: String::new(),
        exit_code: -1,
        truncated: false,
        message: message.to_string(),
    })
}

pub async fn run(session: Session, Valid(form): Valid<RunForm>) -> laravel::Result<Json<RunResponse>> {
    let domain = form.domain.trim().to_lowercase();
    let command = form.command.trim().to_string();
    let cwd = form.cwd.trim().to_string();

    let Some(info) = vs::info(&domain).await else {
        return Ok(reject("Virtual server tidak ditemukan."));
    };

    let Some(account) = accounts::find_user(&info.username) else {
        tracing::info!(actor = %actor(&session), domain, terminal_user = %info.username, ok = false, "vserver terminal rejected: account missing");
        return Ok(reject("Akun terminal untuk virtual server ini belum dibuat."));
    };

    if !terminal::valid_vs_cwd(&account.home, &cwd) || !terminal::valid_command(&command) {
        tracing::info!(actor = %actor(&session), domain, terminal_user = %info.username, cwd, ok = false, "vserver terminal rejected");
        return Ok(reject("Perintah atau direktori kerja tidak valid."));
    }

    let result = terminal::run_as_user(&info.username, &account.home, &cwd, &command).await;
    tracing::info!(actor = %actor(&session), domain, terminal_user = %info.username, cwd, command, ok = result.is_some(), "vserver terminal run");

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
