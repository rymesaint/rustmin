use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-raid";

#[derive(Serialize, Clone)]
pub struct RaidArray {
    pub name: String,
    pub path: String,
    pub level: String,
    pub state: String,
    pub devices: Vec<String>,
    pub detail_lines: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct RaidDetail {
    pub path: String,
    pub fields: Vec<(String, String)>,
    pub raw: String,
}

pub fn valid_array_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name.starts_with("md")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

pub fn array_path(name: &str) -> Option<String> {
    if valid_array_name(name) {
        Some(format!("/dev/{name}"))
    } else if name.starts_with("/dev/md")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-'))
    {
        Some(name.to_string())
    } else {
        None
    }
}

pub fn valid_level(level: &str) -> bool {
    matches!(
        level,
        "raid0" | "raid1" | "raid4" | "raid5" | "raid6" | "raid10" | "linear"
    )
}

pub fn min_devices(level: &str) -> usize {
    match level {
        "raid5" => 3,
        "raid6" | "raid10" => 4,
        "linear" => 1,
        _ => 2,
    }
}

pub fn valid_device(value: &str) -> bool {
    value.starts_with("/dev/")
        && value.len() <= 256
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
        && !value.contains("..")
}

pub fn arrays() -> Vec<RaidArray> {
    let content = std::fs::read_to_string("/proc/mdstat").unwrap_or_default();
    let mut result: Vec<RaidArray> = Vec::new();

    for line in content.lines() {
        if let Some((name_part, rest)) = line.split_once(':') {
            let name = name_part.trim();
            if valid_array_name(name) {
                let mut parts = rest.split_whitespace();
                let state = parts.next().unwrap_or_default().to_string();
                let level = if state == "active" {
                    parts.next().unwrap_or_default().to_string()
                } else {
                    String::new()
                };
                let devices: Vec<String> = rest
                    .split_whitespace()
                    .filter(|token| token.contains('[') && token.contains(']'))
                    .map(str::to_string)
                    .collect();
                result.push(RaidArray {
                    path: format!("/dev/{name}"),
                    name: name.to_string(),
                    level,
                    state,
                    devices,
                    detail_lines: Vec::new(),
                });
                continue;
            }
        }
        if (line.starts_with(' ') || line.starts_with('\t'))
            && let Some(array) = result.last_mut()
        {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                array.detail_lines.push(trimmed.to_string());
            }
        }
    }

    result
}

pub async fn detail(path: &str) -> Option<RaidDetail> {
    let path = array_path(path)?;
    let (ok, stdout) = run(&["detail", &path]).await;
    if !ok {
        return None;
    }

    let fields = stdout
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            Some((key.trim().to_string(), value.trim().to_string()))
        })
        .collect();

    Some(RaidDetail {
        path,
        fields,
        raw: stdout,
    })
}

pub async fn scan() -> String {
    run(&["scan"]).await.1
}

pub async fn create(name: &str, level: &str, devices: &[String], spares: &[String]) -> bool {
    if !valid_array_name(name) || !valid_level(level) {
        return false;
    }
    if devices.len() < min_devices(level) || devices.len() + spares.len() > 32 {
        return false;
    }
    if !devices.iter().chain(spares.iter()).all(|dev| valid_device(dev)) {
        return false;
    }

    let count = devices.len().to_string();
    let mut args: Vec<&str> = vec!["create", name, level, &count];
    args.extend(devices.iter().map(|dev| dev.as_str()));
    if !spares.is_empty() {
        args.push("SPARE");
        args.extend(spares.iter().map(|dev| dev.as_str()));
    }
    ok(&args).await
}

pub async fn stop(name: &str) -> bool {
    match array_path(name) {
        Some(path) => ok(&["stop", &path]).await,
        None => false,
    }
}

pub async fn assemble() -> bool {
    ok(&["assemble"]).await
}

pub async fn save_config() -> bool {
    ok(&["save-config"]).await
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

#[cfg(test)]
mod tests {
    use super::{array_path, min_devices, valid_array_name, valid_device, valid_level};

    #[test]
    fn validates_raid_inputs() {
        assert!(valid_array_name("md0"));
        assert!(valid_array_name("md-data"));
        assert!(!valid_array_name("sda"));
        assert!(!valid_array_name("md0;id"));
        assert_eq!(array_path("md0").as_deref(), Some("/dev/md0"));
        assert!(valid_level("raid5"));
        assert!(!valid_level("raid7"));
        assert_eq!(min_devices("raid6"), 4);
        assert!(valid_device("/dev/sdb"));
        assert!(valid_device("/dev/disk/by-id/ata-X"));
        assert!(!valid_device("sdb"));
        assert!(!valid_device("/dev/sdb;id"));
    }
}
