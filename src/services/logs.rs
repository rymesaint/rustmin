use serde::Serialize;
use tokio::process::Command;

pub const FILES: [(&str, &str); 8] = [
    ("syslog", "Syslog"),
    ("auth", "Authentication (auth.log)"),
    ("mail", "Mail"),
    ("kern", "Kernel"),
    ("dpkg", "Package (dpkg)"),
    ("fail2ban", "Fail2ban"),
    ("nginx-access", "Nginx access"),
    ("nginx-error", "Nginx error"),
];

pub const PRIORITIES: [&str; 8] = [
    "emerg", "alert", "crit", "err", "warning", "notice", "info", "debug",
];

#[derive(Serialize)]
pub struct LogFile {
    pub key: String,
    pub label: String,
}

pub fn files() -> Vec<LogFile> {
    FILES
        .iter()
        .map(|(key, label)| LogFile {
            key: key.to_string(),
            label: label.to_string(),
        })
        .collect()
}

pub async fn journal(unit: Option<&str>, priority: Option<&str>, lines: u32) -> Vec<String> {
    let unit = unit.filter(|value| !value.is_empty()).unwrap_or("-");
    let priority = priority
        .filter(|value| !value.is_empty() && PRIORITIES.contains(value))
        .unwrap_or("-");
    let lines = lines.clamp(1, 1000).to_string();

    run(&["journal", unit, priority, &lines]).await
}

pub async fn file(key: &str) -> Vec<String> {
    if !FILES.iter().any(|(name, _)| *name == key) {
        return Vec::new();
    }

    run(&["file", key]).await
}

pub fn follow_command(unit: Option<&str>, priority: Option<&str>) -> tokio::process::Command {
    let unit = unit.filter(|value| !value.is_empty()).unwrap_or("-");
    let priority = priority
        .filter(|value| !value.is_empty() && PRIORITIES.contains(value))
        .unwrap_or("-");

    let mut cmd = tokio::process::Command::new("sudo");
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-logs");
    cmd.args(["follow", unit, priority]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    cmd
}

pub fn follow_file_command(key: &str) -> Option<tokio::process::Command> {
    if !FILES.iter().any(|(name, _)| *name == key) {
        return None;
    }

    let mut cmd = tokio::process::Command::new("sudo");
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-logs");
    cmd.args(["follow-file", key]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::piped());
    Some(cmd)
}

async fn run(args: &[&str]) -> Vec<String> {
    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-logs")
        .args(args.iter().copied())
        .output()
        .await;

    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}
