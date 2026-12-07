use serde::Serialize;
use tokio::process::Command;

use crate::services::{services, system};

#[derive(Serialize, Clone)]
pub struct ListeningPort {
    pub protocol: String,
    pub address: String,
    pub port: String,
    pub service: String,
}

#[derive(Serialize, Clone)]
pub struct FailedUnit {
    pub unit: String,
    pub description: String,
}

#[derive(Serialize)]
pub struct LightStatus {
    pub metrics: system::Metrics,
    pub services: Vec<services::ServiceStatus>,
    pub processes: Vec<system::Process>,
    pub ports: Vec<ListeningPort>,
    pub failed: Vec<FailedUnit>,
}

pub async fn listening_ports() -> Vec<ListeningPort> {
    let output = Command::new("ss")
        .args(["-H", "-tln"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let local = *fields.get(3)?;
            let (address, port) = local.rsplit_once(':')?;

            Some(ListeningPort {
                protocol: "TCP".to_string(),
                address: address.to_string(),
                service: service_name(port).to_string(),
                port: port.to_string(),
            })
        })
        .collect()
}

fn service_name(port: &str) -> &'static str {
    match port {
        "22" => "SSH",
        "25" => "SMTP",
        "53" => "DNS",
        "80" => "HTTP",
        "110" => "POP3",
        "143" => "IMAP",
        "443" => "HTTPS",
        "465" => "SMTPS",
        "587" => "Submission",
        "993" => "IMAPS",
        "995" => "POP3S",
        "3000" => "Grafana/app",
        "3306" => "MariaDB/MySQL",
        "5432" => "PostgreSQL 16",
        "5433" => "PostgreSQL 17",
        "6379" => "Redis",
        "8080" => "HTTP alt",
        "8443" => "Panel lama",
        "8444" => "Server Panel",
        "8888" => "HTTP alt",
        "9000" => "PHP-FPM",
        _ => "",
    }
}

pub async fn failed_units() -> Vec<FailedUnit> {
    let output = Command::new("systemctl")
        .args(["--failed", "--no-legend", "--no-pager"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let mut parts = line.splitn(2, char::is_whitespace);
            let unit = parts.next()?.to_string();
            let description = parts.next().unwrap_or("").trim().to_string();

            Some(FailedUnit { unit, description })
        })
        .collect()
}

pub async fn light() -> LightStatus {
    let (metrics, service_list, processes, ports, failed) = tokio::join!(
        system::metrics(),
        services::statuses(),
        system::processes(),
        listening_ports(),
        failed_units(),
    );

    LightStatus {
        metrics,
        services: service_list,
        processes,
        ports,
        failed,
    }
}
