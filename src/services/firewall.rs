use std::net::IpAddr;

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-iptables";

#[derive(Serialize, Clone)]
pub struct Chain {
    pub name: String,
    pub policy: String,
    pub rules: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct Table {
    pub name: String,
    pub chains: Vec<Chain>,
}

pub fn valid_table(table: &str) -> bool {
    matches!(table, "filter" | "mangle" | "nat" | "raw" | "security")
}

pub fn valid_chain(chain: &str) -> bool {
    matches!(chain, "INPUT" | "FORWARD" | "OUTPUT")
}

pub fn valid_target(target: &str) -> bool {
    matches!(target, "ACCEPT" | "DROP" | "REJECT")
}

pub fn valid_proto(proto: &str) -> bool {
    matches!(proto, "tcp" | "udp" | "icmp" | "all")
}

pub fn valid_source(value: &str) -> bool {
    if value.is_empty() || value == "-" {
        return true;
    }
    match value.split_once('/') {
        Some((ip, prefix)) => {
            let addr_ok = ip.parse::<IpAddr>().is_ok();
            let max: u32 = if ip.contains(':') { 128 } else { 32 };
            addr_ok && !prefix.is_empty() && prefix.parse::<u32>().is_ok_and(|n| n <= max)
        }
        None => value.parse::<IpAddr>().is_ok(),
    }
}

fn family_cmd(base: &str, ipv6: bool) -> String {
    if ipv6 {
        format!("{base}6")
    } else {
        base.to_string()
    }
}

pub fn valid_dport(value: &str) -> bool {
    if value.is_empty() || value == "-" {
        return true;
    }
    let valid_num = |s: &str| s.parse::<u32>().is_ok_and(|n| (1..=65535).contains(&n));
    match value.split_once('-') {
        Some((lo, hi)) => valid_num(lo) && valid_num(hi),
        None => valid_num(value),
    }
}

pub fn valid_spec(spec: &str) -> bool {
    let tokens: Vec<&str> = spec.split_whitespace().collect();
    !tokens.is_empty()
        && tokens.len() <= 24
        && tokens.iter().all(|token| {
            !token.is_empty()
                && token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | ':' | '!'))
        })
}

pub async fn list(table: &str, ipv6: bool) -> Vec<Chain> {
    if !valid_table(table) {
        return Vec::new();
    }

    let cmd = family_cmd("list", ipv6);
    let output = run(&[&cmd, table]).await;
    let mut chains: Vec<Chain> = Vec::new();

    for line in output.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(':') {
            let mut parts = rest.split_whitespace();
            let name = parts.next().unwrap_or_default().to_string();
            let policy = parts.next().unwrap_or_default().to_string();
            chains.push(Chain {
                name,
                policy,
                rules: Vec::new(),
            });
        } else if let Some(rest) = line.strip_prefix("-A ") {
            let mut parts = rest.splitn(2, ' ');
            if let (Some(chain_name), Some(spec)) = (parts.next(), parts.next()) {
                if let Some(chain) = chains.iter_mut().find(|c| c.name == chain_name) {
                    chain.rules.push(spec.trim().to_string());
                }
            }
        }
    }

    chains
}

pub async fn add_rule(table: &str, chain: &str, target: &str, proto: &str, source: &str, dport: &str, ipv6: bool) -> bool {
    valid_table(table)
        && valid_chain(chain)
        && valid_target(target)
        && valid_proto(proto)
        && valid_source(source)
        && valid_dport(dport)
        && (dport.is_empty() || dport == "-" || proto == "tcp" || proto == "udp")
        && ok(&[
            &family_cmd("add", ipv6),
            table,
            chain,
            target,
            proto,
            if source.is_empty() { "-" } else { source },
            if dport.is_empty() { "-" } else { dport },
        ])
        .await
}

pub async fn delete_rule(table: &str, chain: &str, spec: &str, ipv6: bool) -> bool {
    if !valid_table(table) || !valid_chain(chain) || !valid_spec(spec) {
        return false;
    }

    let cmd = family_cmd("delete-spec", ipv6);
    let mut args: Vec<&str> = vec![&cmd, table, chain];
    args.extend(spec.split_whitespace());
    ok(&args).await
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

#[cfg(test)]
mod tests {
    use super::{valid_dport, valid_source, valid_spec};

    #[test]
    fn validates_iptables_inputs() {
        assert!(valid_source("192.0.2.0/24"));
        assert!(valid_source("2001:db8::/32"));
        assert!(valid_source("2001:db8::1"));
        assert!(!valid_source("2001:db8::/129"));
        assert!(valid_source("-"));
        assert!(!valid_source("192.0.2.0/99"));
        assert!(!valid_source("evil;id"));
        assert!(valid_dport("443"));
        assert!(valid_dport("8000-9000"));
        assert!(!valid_dport("99999"));
        assert!(valid_spec("-p tcp -s 192.0.2.0/24 --dport 59999 -j DROP"));
        assert!(!valid_spec("-p tcp; rm -rf /"));
        assert!(!valid_spec(""));
        assert!(!valid_spec("-j DROP $(id)"));
    }
}
