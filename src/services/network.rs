use std::net::IpAddr;
use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-network";

#[derive(Serialize, Clone)]
pub struct Interface {
    pub name: String,
    pub state: String,
    pub mac: String,
    pub addresses: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct Route {
    pub destination: String,
    pub via: String,
    pub dev: String,
    pub proto: String,
    pub metric: String,
    pub raw: String,
}

pub fn valid_iface(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && Path::new(&format!("/sys/class/net/{name}")).exists()
}

pub fn valid_ipv4(value: &str) -> bool {
    value.parse::<IpAddr>().is_ok_and(|ip| ip.is_ipv4())
}

pub fn valid_dest(value: &str) -> bool {
    if value == "default" || value == "0.0.0.0/0" {
        return true;
    }
    match value.split_once('/') {
        Some((ip, prefix)) => valid_ipv4(ip) && !prefix.is_empty() && prefix.parse::<u32>().is_ok_and(|n| n <= 32),
        None => valid_ipv4(value),
    }
}

pub fn valid_hostname(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

pub fn valid_dns_line(line: &str) -> bool {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return true;
    }
    let mut parts = line.split_whitespace();
    match parts.next() {
        Some("nameserver") => {
            let ip = parts.next().unwrap_or_default();
            valid_ipv4(ip) && parts.next().is_none()
        }
        Some("search") => parts.next().is_some() && parts.all(valid_hostname),
        Some("options") => parts.all(|token| {
            !token.is_empty()
                && token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
        }),
        _ => false,
    }
}

pub fn valid_hosts_content(content: &str) -> bool {
    let mut count = 0;
    for line in content.lines() {
        let stripped = line.split('#').next().unwrap_or("").trim();
        if stripped.is_empty() {
            continue;
        }
        let mut fields = stripped.split_whitespace();
        let Some(ip) = fields.next() else {
            return false;
        };
        if ip.parse::<IpAddr>().is_err() {
            return false;
        }
        let hosts: Vec<&str> = fields.collect();
        if hosts.is_empty() || !hosts.iter().all(|host| valid_hostname(host)) {
            return false;
        }
        count += 1;
    }
    count >= 1
}

pub async fn interfaces() -> Vec<Interface> {
    let (addr_out, link_out) = tokio::join!(
        Command::new("ip").args(["-brief", "addr"]).output(),
        Command::new("ip").args(["-d", "link"]).output(),
    );

    let macs = parse_macs(&match link_out {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    });

    let text = match addr_out {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };

    let mut interfaces: Vec<Interface> = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let state = parts.next().unwrap_or_default().to_string();
        let addresses: Vec<String> = parts.map(str::to_string).collect();

        match interfaces.iter_mut().find(|iface| iface.name == name) {
            Some(iface) => iface.addresses.extend(addresses),
            None => interfaces.push(Interface {
                mac: macs.get(name).cloned().unwrap_or_default(),
                name: name.to_string(),
                state,
                addresses,
            }),
        }
    }

    interfaces
}

fn parse_macs(text: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let mut current: Option<String> = None;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if !line.starts_with(|c: char| c.is_whitespace()) {
            if let Some(rest) = trimmed.split_once(':') {
                current = rest.0.split('@').next().map(str::to_string);
            }
        } else if let Some(rest) = trimmed.strip_prefix("link/ether ")
            && let Some(name) = &current
        {
            map.insert(
                name.clone(),
                rest.split_whitespace().next().unwrap_or_default().to_string(),
            );
        }
    }

    map
}

pub async fn routes() -> Vec<Route> {
    let output = Command::new("ip").args(["route"]).output().await;
    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };

    text.lines()
        .map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let after = |flag: &str| -> String {
                tokens
                    .iter()
                    .position(|token| *token == flag)
                    .and_then(|index| tokens.get(index + 1))
                    .copied()
                    .unwrap_or_default()
                    .to_string()
            };
            Route {
                destination: tokens.first().copied().unwrap_or_default().to_string(),
                via: after("via"),
                dev: after("dev"),
                proto: after("proto"),
                metric: after("metric"),
                raw: line.trim().to_string(),
            }
        })
        .collect()
}

pub fn hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .map(|text| text.trim().to_string())
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            std::fs::read_to_string("/proc/sys/kernel/hostname")
                .map(|text| text.trim().to_string())
                .unwrap_or_default()
        })
}

pub async fn set_hostname(name: &str) -> bool {
    valid_hostname(name) && ok(&["hostname-set", name]).await
}

pub fn resolv_conf() -> String {
    std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default()
}

pub fn nameservers() -> Vec<String> {
    resolv_conf()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some("nameserver"), Some(ip)) if valid_ipv4(ip) => Some(ip.to_string()),
                _ => None,
            }
        })
        .collect()
}

pub async fn apply_dns(nameservers: &[String]) -> bool {
    if nameservers.is_empty() || nameservers.len() > 16 || !nameservers.iter().all(|ip| valid_ipv4(ip)) {
        return false;
    }
    let content = nameservers
        .iter()
        .map(|ip| format!("nameserver {ip}"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    ok_stdin(&["dns-write"], content.as_bytes()).await
}

pub async fn save_dns_raw(content: &str) -> bool {
    !content.trim().is_empty()
        && content.lines().all(valid_dns_line)
        && content
            .lines()
            .filter(|line| line.trim_start().starts_with("nameserver"))
            .count()
            >= 1
        && ok_stdin(&["dns-write"], content.as_bytes()).await
}

pub fn hosts_content() -> String {
    std::fs::read_to_string("/etc/hosts").unwrap_or_default()
}

pub async fn save_hosts(content: &str) -> bool {
    valid_hosts_content(content) && ok_stdin(&["hosts-write"], content.as_bytes()).await
}

pub fn netplan_content() -> String {
    let Ok(entries) = std::fs::read_dir("/etc/netplan") else {
        return String::new();
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yaml" || ext == "yml"))
        .collect();
    paths.sort();

    match paths.first() {
        Some(path) => std::fs::read_to_string(path).unwrap_or_default(),
        None => String::new(),
    }
}

pub async fn iface_up(name: &str) -> bool {
    valid_iface(name) && ok(&["iface-up", name]).await
}

pub async fn iface_down(name: &str) -> bool {
    valid_iface(name) && name != "lo" && ok(&["iface-down", name]).await
}

pub async fn route_add(dest: &str, via: &str, dev: &str, metric: &str) -> bool {
    valid_dest(dest)
        && (via.is_empty() || valid_ipv4(via))
        && (dev.is_empty() || valid_iface(dev))
        && (metric.is_empty() || metric.parse::<u32>().is_ok())
        && ok(&[
            "route-add",
            dest,
            if via.is_empty() { "-" } else { via },
            if dev.is_empty() { "-" } else { dev },
            if metric.is_empty() { "-" } else { metric },
        ])
        .await
}

pub async fn route_del(dest: &str, via: &str, dev: &str, metric: &str) -> bool {
    valid_dest(dest)
        && (via.is_empty() || valid_ipv4(via))
        && (dev.is_empty() || valid_iface(dev))
        && (metric.is_empty() || metric.parse::<u32>().is_ok())
        && ok(&[
            "route-del",
            dest,
            if via.is_empty() { "-" } else { via },
            if dev.is_empty() { "-" } else { dev },
            if metric.is_empty() { "-" } else { metric },
        ])
        .await
}

async fn ok(args: &[&str]) -> bool {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(args.iter().copied())
        .output()
        .await;

    output.map(|out| out.status.success()).unwrap_or(false)
}

async fn ok_stdin(args: &[&str], data: &[u8]) -> bool {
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
    use super::{valid_dest, valid_dns_line, valid_hostname, valid_hosts_content};

    #[test]
    fn validates_network_inputs() {
        assert!(valid_dest("default"));
        assert!(valid_dest("192.0.2.0/24"));
        assert!(!valid_dest("999.0.0.0/24"));
        assert!(!valid_dest("192.0.2.0/99"));
        assert!(valid_hostname("panel.example.co.id"));
        assert!(!valid_hostname("-bad-"));
        assert!(!valid_hostname("a..b"));
        assert!(valid_dns_line("nameserver 8.8.8.8"));
        assert!(valid_dns_line("search example.co.id"));
        assert!(!valid_dns_line("nameserver evil;id"));
        assert!(valid_hosts_content("127.0.0.1 localhost\n# comment\n::1 localhost\n"));
        assert!(!valid_hosts_content("127.0.0.1\n"));
        assert!(!valid_hosts_content("notanip host\n"));
    }
}
