use serde::Serialize;
use tokio::process::Command;

#[derive(Serialize)]
pub struct ProcessRow {
    pub pid: u32,
    pub user: String,
    pub cpu: String,
    pub memory: String,
    pub stat: String,
    pub command: String,
}

pub async fn list() -> Vec<ProcessRow> {
    let output = Command::new("ps")
        .args(["-eo", "pid=,user=,%cpu=,%mem=,stat=,comm=", "--sort=-%cpu"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let pid: u32 = parts.next()?.parse().ok()?;
            let user = parts.next()?.to_string();
            let cpu = parts.next()?.to_string();
            let memory = parts.next()?.to_string();
            let stat = parts.next()?.to_string();
            let command = parts.collect::<Vec<_>>().join(" ");

            Some(ProcessRow {
                pid,
                user,
                cpu,
                memory,
                stat,
                command,
            })
        })
        .take(300)
        .collect()
}

pub async fn kill(pid: u32, signal: &str) -> bool {
    if pid <= 1 || !(signal == "TERM" || signal == "KILL") {
        return false;
    }

    Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-process")
        .args(["kill", &pid.to_string(), signal])
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}
