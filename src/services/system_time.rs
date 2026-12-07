use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-time";

#[derive(Serialize, Clone)]
pub struct TimeStatus {
    pub local_time: String,
    pub universal_time: String,
    pub rtc_time: String,
    pub timezone: String,
    pub synchronized: bool,
    pub ntp_service: String,
    pub raw: String,
}

pub fn valid_zone(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '/'))
        && Path::new(&format!("/usr/share/zoneinfo/{value}")).is_file()
}

pub fn valid_server(value: &str) -> bool {
    if value.parse::<std::net::IpAddr>().is_ok() {
        return true;
    }
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').count() >= 2
        && value.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

pub fn valid_datetime(value: &str) -> bool {
    // YYYY-MM-DD HH:MM[:SS]
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() != 2 {
        return false;
    }
    let date: Vec<&str> = parts[0].split('-').collect();
    if date.len() != 3 {
        return false;
    }
    let (year_ok, month_ok, day_ok) = (
        date[0].len() == 4 && date[0].parse::<u32>().is_ok(),
        date[1].parse::<u32>().is_ok_and(|n| (1..=12).contains(&n)),
        date[2].parse::<u32>().is_ok_and(|n| (1..=31).contains(&n)),
    );
    if !(year_ok && month_ok && day_ok) {
        return false;
    }
    let time: Vec<&str> = parts[1].split(':').collect();
    (time.len() == 2 || time.len() == 3)
        && time[0].parse::<u32>().is_ok_and(|n| n <= 23)
        && time[1].parse::<u32>().is_ok_and(|n| n <= 59)
        && (time.len() == 2 || time[2].parse::<u32>().is_ok_and(|n| n <= 59))
}

pub fn current_timezone() -> String {
    if let Ok(target) = std::fs::read_link("/etc/localtime") {
        let path = target.to_string_lossy().to_string();
        if let Some(zone) = path.strip_prefix("/usr/share/zoneinfo/") {
            return zone.to_string();
        }
    }
    std::fs::read_to_string("/etc/timezone")
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

pub fn timezones() -> Vec<String> {
    let root = Path::new("/usr/share/zoneinfo");
    let mut zones = Vec::new();
    collect_zones(root, root, 0, &mut zones);
    zones.sort();
    zones.dedup();
    zones
}

fn collect_zones(base: &Path, dir: &Path, depth: u32, out: &mut Vec<String>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let relative = path
            .strip_prefix(base)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        if relative.starts_with("posix/") || relative.starts_with("right/") {
            continue;
        }
        if path.is_dir() {
            collect_zones(base, &path, depth + 1, out);
        } else if path.is_file() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.contains('.') {
                continue;
            }
            if matches!(
                file_name.as_str(),
                "localtime" | "posixrules" | "leapseconds" | "tzdata.zi" | "zone.tab" | "zone1979.tab"
            ) {
                continue;
            }
            out.push(relative);
        }
    }
}

pub async fn status() -> TimeStatus {
    let raw = run(&["status"]).await.1;
    let get = |key: &str| -> String {
        raw.lines()
            .find_map(|line| {
                let trimmed = line.trim();
                trimmed
                    .strip_prefix(key)
                    .map(|rest| rest.trim().trim_start_matches(':').trim().to_string())
            })
            .unwrap_or_default()
    };

    TimeStatus {
        local_time: get("Local time"),
        universal_time: get("Universal time"),
        rtc_time: get("RTC time"),
        timezone: current_timezone(),
        synchronized: raw.contains("System clock synchronized: yes"),
        ntp_service: get("NTP service"),
        raw: raw.trim().to_string(),
    }
}

pub async fn set_datetime(value: &str) -> bool {
    if !valid_datetime(value) {
        return false;
    }
    let mut parts = value.split_whitespace();
    let (Some(date), Some(time)) = (parts.next(), parts.next()) else {
        return false;
    };
    ok(&["set-datetime", date, time]).await
}

pub async fn set_timezone(zone: &str) -> bool {
    valid_zone(zone) && ok(&["set-timezone", zone]).await
}

pub async fn set_ntp(enabled: bool) -> bool {
    ok(&["set-ntp", if enabled { "true" } else { "false" }]).await
}

pub async fn sync_now() -> String {
    run(&["sync"]).await.1.trim().to_string()
}

pub fn read_servers() -> Vec<String> {
    let drop_in = std::fs::read_to_string("/etc/systemd/timesyncd.conf.d/panel.conf").unwrap_or_default();
    let source = if drop_in.is_empty() {
        std::fs::read_to_string("/etc/systemd/timesyncd.conf").unwrap_or_default()
    } else {
        drop_in
    };

    source
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("NTP=")?;
            let rest = rest.trim();
            if rest.is_empty() {
                None
            } else {
                Some(rest.split_whitespace())
            }
            .map(|tokens| tokens.map(str::to_string).collect::<Vec<_>>())
        })
        .flatten()
        .filter(|server| valid_server(server))
        .collect()
}

pub async fn write_servers(servers: &[String]) -> bool {
    if servers.is_empty() || servers.len() > 8 || !servers.iter().all(|s| valid_server(s)) {
        return false;
    }
    let content = servers.join("\n") + "\n";
    run_stdin(&["write-servers"], content.as_bytes()).await
}

async fn ok(args: &[&str]) -> bool {
    run(args).await.0
}

async fn run(args: &[&str]) -> (bool, String) {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(args.iter().copied())
        .output()
        .await;

    match output {
        Ok(output) => (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
        ),
        Err(_) => (false, String::new()),
    }
}

async fn run_stdin(args: &[&str], data: &[u8]) -> bool {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(data).await;
    }

    child.wait().await.map(|status| status.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{valid_datetime, valid_server, valid_zone};

    #[test]
    fn validates_time_inputs() {
        assert!(valid_zone("Asia/Jakarta"));
        assert!(valid_zone("UTC"));
        assert!(!valid_zone("../../etc/passwd"));
        assert!(!valid_zone("Mars/Olympus"));
        assert!(valid_server("194.182.188.60"));
        assert!(valid_server("time.google.com"));
        assert!(!valid_server("host;id"));
        assert!(!valid_server("localhost"));
        assert!(valid_datetime("2026-12-07 15:30"));
        assert!(valid_datetime("2026-12-07 15:30:45"));
        assert!(!valid_datetime("2026-13-40 25:00"));
        assert!(!valid_datetime("tomorrow"));
    }
}
