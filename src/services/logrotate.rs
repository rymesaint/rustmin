use std::path::Path;
use std::time::SystemTime;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-logrotate";
const DIR: &str = "/etc/logrotate.d";

#[derive(Serialize)]
pub struct LogrotateConfig {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

pub fn list() -> Vec<LogrotateConfig> {
    let Ok(entries) = std::fs::read_dir(DIR) else {
        return Vec::new();
    };

    let mut configs: Vec<LogrotateConfig> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            if name.starts_with('.') || !path.is_file() {
                return None;
            }

            let metadata = entry.metadata().ok()?;
            let modified = metadata
                .modified()
                .unwrap_or(SystemTime::UNIX_EPOCH)
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            Some(LogrotateConfig {
                name,
                size: metadata.len(),
                modified,
            })
        })
        .collect();

    configs.sort_by(|a, b| a.name.cmp(&b.name));
    configs
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains('/')
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn content(name: &str) -> String {
    if !valid_name(name) {
        return String::new();
    }

    std::fs::read_to_string(Path::new(DIR).join(name)).unwrap_or_default()
}

pub async fn save(name: &str, content: &str) -> bool {
    run_with_stdin(&["install", name], content).await
}

pub async fn rotate(name: &str) -> bool {
    run(&["rotate", name]).await
}

pub async fn remove(name: &str) -> bool {
    run(&["remove", name]).await
}

async fn run(args: &[&str]) -> bool {
    run_with_stdin(args, "").await
}

async fn run_with_stdin(args: &[&str], content: &str) -> bool {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    if let Some(mut stdin) = child.stdin.take() {
        if !content.is_empty() {
            let _ = stdin.write_all(content.as_bytes()).await;
        }
    }

    child.wait().await.map(|status| status.success()).unwrap_or(false)
}
