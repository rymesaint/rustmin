use std::fs;

use serde::Serialize;

use super::read;

pub fn hostname() -> String {
    let hostname = read("/proc/sys/kernel/hostname");

    if hostname.trim().is_empty() {
        "unknown".to_string()
    } else {
        hostname.trim().to_string()
    }
}

pub fn uptime() -> String {
    let seconds = read("/proc/uptime")
        .split_whitespace()
        .next()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;

    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;

    format!("{days} hari {hours} jam {minutes} menit")
}

pub fn load_average() -> String {
    read("/proc/loadavg")
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn os_name() -> String {
    read("/etc/os-release")
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|value| value.trim_matches('"').to_string())
        .unwrap_or_else(|| "Linux".to_string())
}

pub fn kernel() -> String {
    read("/proc/sys/kernel/osrelease").trim().to_string()
}

pub fn cpu_model() -> String {
    read("/proc/cpuinfo")
        .lines()
        .find_map(|line| line.strip_prefix("model name"))
        .and_then(|value| value.split_once(':'))
        .map(|(_, model)| model.trim().to_string())
        .unwrap_or_else(|| "CPU tidak dikenal".to_string())
}

pub async fn services() -> Vec<String> {
    let mut active = Vec::new();

    for name in [
        "nginx",
        "apache2",
        "mariadb",
        "mysql",
        "postgresql",
        "postfix",
        "dovecot",
    ] {
        let running = tokio::process::Command::new("systemctl")
            .args(["is-active", "--quiet", name])
            .status()
            .await
            .map(|status| status.success())
            .unwrap_or(false);

        if running {
            active.push(format!("{name}: active"));
        }
    }

    if active.is_empty() {
        active.push("systemd: tidak ada service yang terdeteksi".to_string());
    }

    active
}

#[derive(Serialize)]
pub struct Process {
    pub pid: String,
    pub name: String,
    pub cpu: String,
    pub memory: String,
}

pub async fn processes() -> Vec<Process> {
    let output = tokio::process::Command::new("ps")
        .args(["-eo", "pid=,%cpu=,%mem=,comm=", "--sort=-%cpu"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let pid = parts.next()?.to_string();
            let cpu = parts.next()?.to_string();
            let memory = parts.next()?.to_string();
            let name = parts.collect::<Vec<_>>().join(" ");

            Some(Process {
                pid,
                name,
                cpu,
                memory,
            })
        })
        .take(8)
        .collect()
}

pub fn running_processes() -> usize {
    fs::read_dir("/proc")
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()))
                .count()
        })
        .unwrap_or(0)
}

#[derive(Serialize)]
pub struct NetworkInterface {
    pub name: String,
    pub state: String,
    pub addresses: Vec<String>,
}

pub async fn network_interfaces() -> Vec<NetworkInterface> {
    let output = tokio::process::Command::new("ip")
        .args(["-o", "addr", "show"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let mut interfaces: Vec<NetworkInterface> = Vec::new();

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let _index = parts.next();
        let Some(name) = parts.next() else {
            continue;
        };
        let name = name.trim_end_matches(':').to_string();
        let Some(family) = parts.next() else {
            continue;
        };
        if family != "inet" && family != "inet6" {
            continue;
        }
        let Some(address) = parts.next() else {
            continue;
        };

        let address = format!("{family} {address}");

        match interfaces.iter_mut().find(|interface| interface.name == name) {
            Some(interface) => interface.addresses.push(address),
            None => interfaces.push(NetworkInterface {
                state: interface_state(&name),
                name,
                addresses: vec![address],
            }),
        }
    }

    interfaces
}

fn interface_state(name: &str) -> String {
    read(&format!("/sys/class/net/{name}/operstate"))
        .trim()
        .to_string()
}

#[derive(Serialize)]
pub struct DiskUsage {
    pub filesystem: String,
    pub size: String,
    pub used: String,
    pub available: String,
    pub percent: String,
    pub mount: String,
}

pub async fn disks() -> Vec<DiskUsage> {
    let output = tokio::process::Command::new("df")
        .args([
            "-hP",
            "-x",
            "tmpfs",
            "-x",
            "devtmpfs",
            "-x",
            "squashfs",
            "-x",
            "overlay",
        ])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 6 {
                return None;
            }

            Some(DiskUsage {
                filesystem: fields[0].to_string(),
                size: fields[1].to_string(),
                used: fields[2].to_string(),
                available: fields[3].to_string(),
                percent: fields[4].to_string(),
                mount: fields[5..].join(" "),
            })
        })
        .take(12)
        .collect()
}

pub async fn recent_logins() -> Vec<String> {
    let output = tokio::process::Command::new("last")
        .args(["-n", "10", "-w"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim_end)
        .take_while(|line| !line.is_empty() && !line.contains("wtmp begins"))
        .take(8)
        .map(str::to_string)
        .collect()
}
