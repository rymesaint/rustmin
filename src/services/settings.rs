use serde::Serialize;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;

use tokio::process::Command;

use crate::models::PanelSetting;

const KEY_IP_ALLOWLIST: &str = "ip_allowlist";
const KEY_PASSWORD_MIN: &str = "password_min_length";
const KEY_REQUIRE_CURRENT: &str = "require_current_password";
const KEY_REQUIRE_2FA: &str = "require_2fa";

fn vhost_path() -> String {
    let app_url = std::env::var("APP_URL").unwrap_or_default();
    let host = app_url
        .split("://")
        .nth(1)
        .unwrap_or(&app_url)
        .split('/')
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default()
        .trim();
    let host = if host.is_empty() { "panel.example.com" } else { host };
    format!("/etc/nginx/sites-available/{host}.conf")
}

pub async fn get(key: &str) -> Option<String> {
    PanelSetting::first_where(PanelSetting::key.eq(key))
        .await
        .ok()
        .flatten()
        .map(|setting| setting.value)
}

pub async fn set(key: &str, value: &str) -> laravel::Result<()> {
    match PanelSetting::first_where(PanelSetting::key.eq(key)).await? {
        Some(mut setting) => {
            laravel::model::update!(setting { value: value }).await?;
        }
        None => {
            laravel::model::create!(PanelSetting { key: key, value: value }).await?;
        }
    }

    Ok(())
}

pub async fn ip_allowlist() -> Vec<String> {
    match get(KEY_IP_ALLOWLIST).await {
        Some(raw) if !raw.trim().is_empty() => raw
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub async fn set_ip_allowlist(entries: &[String]) -> laravel::Result<()> {
    set(KEY_IP_ALLOWLIST, &entries.join("\n")).await
}

pub async fn password_min_length() -> usize {
    get(KEY_PASSWORD_MIN)
        .await
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(8)
}

pub async fn require_current_password() -> bool {
    get(KEY_REQUIRE_CURRENT).await.map(|v| v == "1").unwrap_or(true)
}

pub async fn require_2fa() -> bool {
    get(KEY_REQUIRE_2FA).await.map(|v| v == "1").unwrap_or(false)
}

pub async fn set_require_2fa(enabled: bool) -> laravel::Result<()> {
    set(KEY_REQUIRE_2FA, if enabled { "1" } else { "0" }).await
}

pub async fn set_password_min_length(min: usize) -> laravel::Result<()> {
    set(KEY_PASSWORD_MIN, &min.to_string()).await
}

pub async fn set_require_current(enabled: bool) -> laravel::Result<()> {
    set(KEY_REQUIRE_CURRENT, if enabled { "1" } else { "0" }).await
}

pub fn valid_ip_entry(entry: &str) -> bool {
    parse_entry(entry).is_some()
}

enum Parsed {
    Exact(IpAddr),
    V4Network(Ipv4Addr, u32),
    V6Network(Ipv6Addr, u32),
}

fn parse_entry(entry: &str) -> Option<Parsed> {
    let entry = entry.trim();

    if let Some((ip, prefix)) = entry.split_once('/') {
        let prefix: u32 = prefix.parse().ok()?;
        let addr: IpAddr = ip.parse().ok()?;

        return match addr {
            IpAddr::V4(v4) if prefix <= 32 => Some(Parsed::V4Network(v4, prefix)),
            IpAddr::V6(v6) if prefix <= 128 => Some(Parsed::V6Network(v6, prefix)),
            _ => None,
        };
    }

    entry.parse().ok().map(Parsed::Exact)
}

pub fn ip_allowed(ip: IpAddr, allowlist: &[String]) -> bool {
    if allowlist.is_empty() {
        return true;
    }

    allowlist.iter().any(|entry| match parse_entry(entry) {
        Some(Parsed::Exact(addr)) => addr == ip,
        Some(Parsed::V4Network(network, prefix)) => match ip {
            IpAddr::V4(v4) => v4_in(v4, network, prefix),
            _ => false,
        },
        Some(Parsed::V6Network(network, prefix)) => match ip {
            IpAddr::V6(v6) => v6_in(v6, network, prefix),
            _ => false,
        },
        None => false,
    })
}

fn v4_in(ip: Ipv4Addr, network: Ipv4Addr, prefix: u32) -> bool {
    if prefix == 0 {
        return true;
    }

    let mask = u32::MAX << (32 - prefix);
    (u32::from(ip) & mask) == (u32::from(network) & mask)
}

fn v6_in(ip: Ipv6Addr, network: Ipv6Addr, prefix: u32) -> bool {
    if prefix == 0 {
        return true;
    }

    let mask = u128::MAX << (128 - prefix);
    (u128::from(ip) & mask) == (u128::from(network) & mask)
}

#[derive(Serialize)]
pub struct TotpUser {
    pub username: String,
    pub enabled: bool,
}

pub async fn totp_users() -> Vec<TotpUser> {
    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-2fa-status")
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let (user, provider) = line.split_once(':')?;
            Some(TotpUser {
                username: user.to_string(),
                enabled: !provider.trim().is_empty(),
            })
        })
        .collect()
}

pub async fn user_has_totp(username: &str) -> bool {
    totp_users()
        .await
        .into_iter()
        .any(|entry| entry.username == username && entry.enabled)
}

pub async fn env_set(key: &str, value: &str) -> bool {
    run_helper("/usr/local/sbin/rustmin-env-set", &[key, value]).await
}

pub async fn panel_port(port: u16) -> bool {
    let port = port.to_string();
    run_helper("/usr/local/sbin/rustmin-panelport", &[&port]).await
}

pub async fn tls_set(protocols: &[String]) -> bool {
    let args: Vec<&str> = protocols.iter().map(String::as_str).collect();
    run_helper("/usr/local/sbin/rustmin-tls", &args).await
}

pub async fn vhost_body_size(value: &str) -> bool {
    run_helper("/usr/local/sbin/rustmin-vhost-size", &[value]).await
}

async fn run_helper(script: &str, args: &[&str]) -> bool {
    Command::new("sudo")
        .arg("-n")
        .arg(script)
        .args(args.iter().copied())
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}

pub struct VhostInfo {
    pub cert_path: String,
    pub cert_expiry: String,
    pub protocols: Vec<String>,
    pub max_body: String,
    pub server_name: String,
}

pub async fn vhost_info() -> VhostInfo {
    let content = std::fs::read_to_string(vhost_path()).unwrap_or_default();

    let extract = |prefix: &str| {
        content
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with(prefix))
            .map(|line| {
                line.strip_prefix(prefix)
                    .unwrap_or_default()
                    .trim()
                    .trim_end_matches(';')
                    .trim()
                    .to_string()
            })
            .unwrap_or_default()
    };

    let cert_path = extract("ssl_certificate ");
    let protocols: Vec<String> = extract("ssl_protocols ")
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let max_body = extract("client_max_body_size ");
    let server_name = extract("server_name ");

    let cert_expiry = if cert_path.is_empty() {
        String::new()
    } else {
        cert_expiry(&cert_path).await
    };

    VhostInfo {
        cert_path,
        cert_expiry,
        protocols,
        max_body,
        server_name,
    }
}

async fn cert_expiry(path: &str) -> String {
    if !Path::new(path).exists() {
        return String::new();
    }

    let output = Command::new("openssl")
        .args(["x509", "-noout", "-enddate", "-in", path])
        .output()
        .await;

    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches("notAfter=")
            .trim()
            .to_string(),
        Err(_) => String::new(),
    }
}
