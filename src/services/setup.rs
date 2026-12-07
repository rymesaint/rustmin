use std::path::{Path, PathBuf};

use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::models::PanelUser;
use crate::services::settings;

pub const DIR: &str = "/opt/rustmin/setup";
const COMPLETED_KEY: &str = "setup_completed";

pub const HARDENING_ITEMS: [&str; 6] = ["ntp", "fail2ban", "firewalld", "unattended", "swap", "ssh-password"];

pub fn valid_username(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

pub async fn admin_count() -> u64 {
    PanelUser::query().count().await.unwrap_or(0)
}

pub async fn stage() -> &'static str {
    if admin_count().await == 0 {
        return "admin";
    }
    match settings::get(COMPLETED_KEY).await.as_deref() {
        Some("1") => "done",
        _ => "hardening",
    }
}

pub async fn create_admin(username: &str, password: &str) -> laravel::Result<PanelUser> {
    let user = laravel::model::create!(PanelUser {
        username: username,
        name: username,
        role: "admin",
        password_hash: password,
        totp_secret: None::<String>,
        totp_enabled: false,
        totp_recovery_hashes: None::<String>,
        last_login_at: None,
    })
    .await?;

    Ok(user)
}

pub async fn mark_completed() -> laravel::Result<()> {
    settings::set(COMPLETED_KEY, "1").await
}

pub fn log_path() -> PathBuf {
    Path::new(DIR).join("hardening.log")
}

pub fn pid_path() -> PathBuf {
    Path::new(DIR).join("hardening.pid")
}

pub async fn start_hardening(items: &[String]) -> bool {
    let items: Vec<&str> = items
        .iter()
        .map(|item| item.trim())
        .filter(|item| HARDENING_ITEMS.contains(item))
        .collect();
    if items.is_empty() {
        return false;
    }

    let log_path = log_path();
    let Some(dir) = log_path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let Ok(log) = std::fs::File::create(&log_path) else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-setup").arg("run-all");
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        let payload = items.join("\n") + "\n";
        let _ = stdin.write_all(payload.as_bytes()).await;
    }
    let _ = std::fs::write(pid_path(), child.id().map(|id| id.to_string()).unwrap_or_default());
    true
}
