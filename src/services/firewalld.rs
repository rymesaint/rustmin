use std::net::IpAddr;
use std::str::FromStr;

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-firewalld";

#[derive(Serialize, Clone)]
pub struct ZoneInfo {
    pub zone: String,
    pub services: Vec<String>,
    pub ports: Vec<String>,
    pub sources: Vec<String>,
    pub target: String,
    pub interfaces: Vec<String>,
    pub active: bool,
}

#[derive(Serialize)]
pub struct FirewallOverview {
    pub running: bool,
    pub default_zone: String,
    pub zones: Vec<ZoneInfo>,
}

pub fn valid_zone(zone: &str) -> bool {
    !zone.is_empty()
        && zone.len() <= 64
        && zone.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && zone.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

pub fn valid_service(service: &str) -> bool {
    !service.is_empty()
        && service.len() <= 64
        && service
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

pub fn valid_port_spec(spec: &str) -> bool {
    let Some((range, proto)) = spec.split_once('/') else {
        return false;
    };
    if proto != "tcp" && proto != "udp" {
        return false;
    }
    let valid_num = |s: &str| s.parse::<u32>().is_ok_and(|n| (1..=65535).contains(&n));
    match range.split_once('-') {
        Some((lo, hi)) => valid_num(lo) && valid_num(hi) && lo.parse::<u32>().unwrap_or(0) <= hi.parse::<u32>().unwrap_or(0),
        None => valid_num(range),
    }
}

pub fn valid_cidr(value: &str) -> bool {
    match value.split_once('/') {
        Some((ip, prefix)) => {
            ip.parse::<IpAddr>().is_ok()
                && prefix.parse::<u32>().is_ok_and(|n| n <= 32)
                && !prefix.is_empty()
        }
        None => value.parse::<IpAddr>().is_ok(),
    }
}

pub fn valid_proto(value: &str) -> bool {
    value == "tcp" || value == "udp"
}

async fn run(args: &[&str]) -> String {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(args.iter().copied())
        .output()
        .await;

    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).to_string(),
        _ => String::new(),
    }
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

fn parse_all_zones(text: &str) -> Vec<ZoneInfo> {
    let mut zones: Vec<ZoneInfo> = Vec::new();
    let mut current_key: Option<String> = None;

    for line in text.lines() {
        if line.is_empty() {
            continue;
        }

        if !line.starts_with(|c: char| c.is_whitespace()) {
            current_key = None;
            let mut parts = line.split_whitespace();
            let Some(name) = parts.next() else {
                continue;
            };
            if !valid_zone(name) {
                continue;
            }
            let active = parts.any(|token| token == "(active)");
            zones.push(ZoneInfo {
                zone: name.to_string(),
                services: Vec::new(),
                ports: Vec::new(),
                sources: Vec::new(),
                target: String::new(),
                interfaces: Vec::new(),
                active,
            });
            continue;
        }

        let Some(zone) = zones.last_mut() else {
            continue;
        };
        let trimmed = line.trim();
        let known = [
            "target",
            "icmp-block-inversion",
            "interfaces",
            "sources",
            "services",
            "ports",
            "protocols",
            "forward",
            "masquerade",
            "forward-ports",
            "source-ports",
            "icmp-blocks",
            "rich rules",
        ];
        let matched = known.iter().find(|key| {
            trimmed
                .strip_prefix(**key)
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
        });

        if let Some(key) = matched {
            current_key = Some((*key).to_string());
            let value = trimmed
                .strip_prefix(*key)
                .unwrap_or_default()
                .trim_start_matches(':')
                .trim();
            let items: Vec<String> = value.split_whitespace().map(str::to_string).collect();
            match *key {
                "services" => zone.services = items,
                "ports" => zone.ports = items,
                "sources" => zone.sources = items,
                "interfaces" => zone.interfaces = items,
                "target" => {
                    zone.target = if value == "default" {
                        String::new()
                    } else {
                        value.to_string()
                    }
                }
                _ => {}
            }
        } else if let Some(key) = &current_key {
            let items: Vec<String> = trimmed.split_whitespace().map(str::to_string).collect();
            match key.as_str() {
                "services" => zone.services.extend(items),
                "ports" => zone.ports.extend(items),
                "sources" => zone.sources.extend(items),
                "interfaces" => zone.interfaces.extend(items),
                _ => {}
            }
        }
    }

    zones
}

pub async fn overview() -> FirewallOverview {
    let (default_zone, state, all_zones) = tokio::join!(
        run(&["default-zone"]),
        run(&["state"]),
        run(&["all-zones"]),
    );

    FirewallOverview {
        running: state.trim() == "running",
        default_zone: default_zone.trim().to_string(),
        zones: parse_all_zones(&all_zones),
    }
}

pub async fn add_service(zone: &str, service: &str) -> bool {
    valid_zone(zone) && valid_service(service) && ok(&["add-service", zone, service]).await
}

pub async fn remove_service(zone: &str, service: &str) -> bool {
    valid_zone(zone) && valid_service(service) && ok(&["remove-service", zone, service]).await
}

pub async fn add_port(zone: &str, spec: &str) -> bool {
    valid_zone(zone) && valid_port_spec(spec) && ok(&["add-port", zone, spec]).await
}

pub async fn remove_port(zone: &str, spec: &str) -> bool {
    valid_zone(zone) && valid_port_spec(spec) && ok(&["remove-port", zone, spec]).await
}

pub async fn add_source(zone: &str, cidr: &str) -> bool {
    valid_zone(zone) && valid_cidr(cidr) && ok(&["add-source", zone, cidr]).await
}

pub async fn remove_source(zone: &str, cidr: &str) -> bool {
    valid_zone(zone) && valid_cidr(cidr) && ok(&["remove-source", zone, cidr]).await
}

pub async fn set_default_zone(zone: &str) -> bool {
    valid_zone(zone) && ok(&["set-default-zone", zone]).await
}

pub async fn reload() -> bool {
    ok(&["reload"]).await
}

#[cfg(test)]
mod tests {
    use super::{parse_all_zones, valid_cidr, valid_port_spec, valid_zone};

    #[test]
    fn validates_firewalld_inputs() {
        assert!(valid_zone("public"));
        assert!(valid_zone("dmz"));
        assert!(!valid_zone("public;rm"));
        assert!(valid_port_spec("443/tcp"));
        assert!(valid_port_spec("8443-8453/tcp"));
        assert!(!valid_port_spec("99999/tcp"));
        assert!(!valid_port_spec("443/sctp"));
        assert!(!valid_port_spec("443"));
        assert!(valid_cidr("192.0.2.0/24"));
        assert!(valid_cidr("203.0.113.8"));
        assert!(!valid_cidr("999.0.0.1/24"));
        assert!(!valid_cidr("10.0.0.0/99"));
        let parsed = parse_all_zones(
            "public (active)\n  target: default\n  interfaces: eth0\n  sources: \n  services: http https\n          ssh\n  ports: 8443-8453/tcp\n\nblock\n  target: %%REJECT%%\n  services: \n",
        );
        assert_eq!(parsed.len(), 2);
        assert!(parsed[0].active);
        assert_eq!(parsed[0].interfaces, vec!["eth0".to_string()]);
        assert_eq!(parsed[0].services, vec!["http".to_string(), "https".to_string(), "ssh".to_string()]);
        assert_eq!(parsed[0].ports, vec!["8443-8453/tcp".to_string()]);
        assert_eq!(parsed[0].target, "");
        assert_eq!(parsed[1].target, "%%REJECT%%");
    }
}
