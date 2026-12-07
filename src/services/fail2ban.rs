use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-fail2ban";
const LOCAL: &str = "/etc/fail2ban/jail.local";

#[derive(Serialize, Clone)]
pub struct Jail {
    pub name: String,
    pub currently_banned: u64,
    pub banned_ips: Vec<String>,
    pub bantime: String,
    pub findtime: String,
    pub maxretry: String,
    pub logpath: String,
    /// true/false only when the jail is set in jail.local; None means inherited default.
    pub enabled_local: Option<bool>,
}

pub fn valid_jail(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

pub fn valid_ip(value: &str) -> bool {
    value.len() <= 45 && value.parse::<IpAddr>().is_ok()
}

pub fn valid_duration(value: &str) -> bool {
    if value == "-1" {
        return true;
    }
    let trimmed = value.trim_end_matches(['s', 'm', 'h', 'd', 'w']);
    !trimmed.is_empty()
        && trimmed.chars().all(|c| c.is_ascii_digit())
        && (trimmed.len() == value.len() || trimmed.len() + 1 == value.len())
}

pub fn valid_setting(key: &str, value: &str) -> bool {
    match key {
        "enabled" => value == "true" || value == "false",
        "bantime" | "findtime" => valid_duration(value),
        "maxretry" => {
            !value.is_empty()
                && value.chars().all(|c| c.is_ascii_digit())
                && value.parse::<u32>().is_ok_and(|n| n <= 10_000)
        }
        _ => false,
    }
}

fn local_enabled() -> HashMap<String, bool> {
    let mut map = HashMap::new();
    let Ok(content) = std::fs::read_to_string(LOCAL) else {
        return map;
    };

    let mut current: Option<String> = None;
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            current = Some(line.trim_matches(['[', ']']).trim().to_string());
            continue;
        }
        if let Some(section) = &current
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "enabled"
        {
            map.insert(section.clone(), value.trim().eq_ignore_ascii_case("true"));
        }
    }

    map
}

pub async fn read_local() -> String {
    std::fs::read_to_string(LOCAL).unwrap_or_default()
}

pub async fn jails() -> Vec<Jail> {
    let status = run(&["status"]).await;
    let names: Vec<String> = status
        .lines()
        .find_map(|line| line.split("Jail list:").nth(1))
        .map(|list| {
            list.split(',')
                .map(|name| name.trim().to_string())
                .filter(|name| valid_jail(name))
                .collect()
        })
        .unwrap_or_default();

    let enabled_map = local_enabled();
    let mut result = Vec::new();

    for name in names {
        let detail = run(&["status-jail", &name]).await;
        let mut banned_ips = Vec::new();
        let mut currently_banned = 0u64;

        for line in detail.lines() {
            if let Some((key, value)) = line.rsplit_once(':') {
                let key = key.trim();
                if key.ends_with("Currently banned") {
                    currently_banned = value.trim().parse().unwrap_or(0);
                } else if key.ends_with("Banned IP list") {
                    banned_ips = value
                        .split_whitespace()
                        .filter(|ip| valid_ip(ip))
                        .map(str::to_string)
                        .collect();
                }
            }
        }

        let (bantime, findtime, maxretry, logpath) = tokio::join!(
            get_param(&name, "bantime"),
            get_param(&name, "findtime"),
            get_param(&name, "maxretry"),
            get_param(&name, "logpath"),
        );

        result.push(Jail {
            enabled_local: enabled_map.get(&name).copied(),
            currently_banned,
            banned_ips,
            bantime,
            findtime,
            maxretry,
            logpath,
            name,
        });
    }

    result.sort_by(|a, b| a.name.cmp(&b.name));
    result
}

async fn get_param(jail: &str, param: &str) -> String {
    let output = run(&["get", jail, param]).await;
    output
        .lines()
        .filter_map(|line| line.rsplit(':').next())
        .next_back()
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub async fn set_setting(jail: &str, key: &str, value: &str) -> bool {
    (valid_jail(jail) || jail == "DEFAULT") && valid_setting(key, value) && ok(&["set", jail, key, value]).await
}

pub async fn write_local(content: &str) -> bool {
    !content.trim().is_empty() && content.len() <= 256 * 1024 && run_stdin(&["write-local"], content.as_bytes()).await
}

pub async fn ban(jail: &str, ip: &str) -> bool {
    valid_jail(jail) && valid_ip(ip) && ok(&["ban", jail, ip]).await
}

pub async fn unban(jail: &str, ip: &str) -> bool {
    valid_jail(jail) && valid_ip(ip) && ok(&["unban", jail, ip]).await
}

pub async fn reload() -> bool {
    ok(&["reload"]).await
}

pub fn available() -> bool {
    Path::new("/usr/bin/fail2ban-client").exists()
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
    use super::{valid_duration, valid_ip, valid_jail, valid_setting};

    #[test]
    fn validates_fail2ban_inputs() {
        assert!(valid_jail("sshd"));
        assert!(valid_jail("postfix-sasl"));
        assert!(!valid_jail("sshd;id"));
        assert!(valid_ip("192.0.2.10"));
        assert!(valid_ip("2001:db8::1"));
        assert!(!valid_ip("999.1.1.1"));
        assert!(!valid_ip("host name"));
        assert!(valid_duration("600"));
        assert!(valid_duration("10m"));
        assert!(valid_duration("-1"));
        assert!(!valid_duration("10x"));
        assert!(!valid_duration(""));
        assert!(valid_setting("enabled", "true"));
        assert!(!valid_setting("enabled", "yes"));
        assert!(valid_setting("maxretry", "5"));
        assert!(!valid_setting("bantime", "soon"));
    }
}
