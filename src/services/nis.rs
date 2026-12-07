use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-nis";
pub const DIR: &str = "/opt/rustmin/nis";

#[derive(Serialize, Clone)]
pub struct NisMap {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

#[derive(Serialize, Clone)]
pub struct NisClientConfig {
    pub domain: String,
    pub servers: Vec<String>,
}

pub fn valid_domain(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && value.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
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

pub fn valid_map_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.contains('/')
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn valid_service(name: &str) -> bool {
    matches!(name, "ypbind" | "ypserv" | "rpcbind")
}

pub fn valid_action(action: &str) -> bool {
    matches!(action, "start" | "stop" | "restart")
}

pub async fn installed() -> bool {
    run(&["installed"]).await.trim() == "yes"
}

pub async fn ypwhich() -> String {
    run(&["ypwhich"]).await.trim().to_string()
}

pub fn client_config() -> NisClientConfig {
    let content = std::fs::read_to_string("/etc/yp.conf").unwrap_or_default();
    let mut domain = String::new();
    let mut servers = Vec::new();

    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 && parts[0] == "domain" && parts[2] == "server" {
            domain = parts[1].to_string();
            servers.push(parts[3].to_string());
        }
    }

    NisClientConfig { domain, servers }
}

pub fn default_nis() -> Vec<(String, String)> {
    let content = std::fs::read_to_string("/etc/default/nis").unwrap_or_default();
    content
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect()
}

pub fn nsswitch_lines() -> Vec<String> {
    let content = std::fs::read_to_string("/etc/nsswitch.conf").unwrap_or_default();
    content
        .lines()
        .filter(|line| {
            let key = line.split(':').next().unwrap_or("").trim();
            matches!(key, "passwd" | "group" | "shadow" | "hosts")
        })
        .map(str::to_string)
        .collect()
}

pub async fn service_status(name: &str) -> String {
    if !valid_service(name) {
        return "unknown".to_string();
    }
    let out = run(&["service-status", name]).await;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "inactive".to_string()
    } else {
        trimmed.to_string()
    }
}

pub async fn client_apply(domain: &str, servers: &[String]) -> bool {
    valid_domain(domain)
        && !servers.is_empty()
        && servers.len() <= 8
        && servers.iter().all(|server| valid_server(server))
        && ok(&["client-apply", domain, &servers.join(",")]).await
}

pub async fn server_apply(nissserver: bool, nisclient: bool) -> bool {
    ok(&[
        "server-apply",
        if nissserver { "yes" } else { "no" },
        if nisclient { "yes" } else { "no" },
    ])
    .await
}

pub async fn service_control(name: &str, action: &str) -> bool {
    valid_service(name) && valid_action(action) && ok(&["service", name, action]).await
}

pub async fn maps() -> Vec<NisMap> {
    run(&["table-list"]).await
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 3 || fields[0].contains(".bak.panel-") {
                return None;
            }
            Some(NisMap {
                name: fields[0].to_string(),
                size: fields[1].parse().ok()?,
                modified: fields[2].parse::<f64>().ok().map(|v| v as u64).unwrap_or(0),
            })
        })
        .collect()
}

pub async fn table_read(map: &str) -> Result<String, String> {
    if !valid_map_name(map) {
        return Err("Nama map tidak valid.".to_string());
    }
    let (ok, stdout) = run_status(&["table-read", map]).await;
    if !ok {
        return Err("Map tidak dapat dibaca.".to_string());
    }
    Ok(stdout)
}

pub async fn table_write(map: &str, content: &str) -> bool {
    valid_map_name(map)
        && content.len() <= 1024 * 1024
        && run_stdin(&["table-write", map], content.as_bytes()).await
}

pub async fn read_file(key: &str) -> String {
    let (ok, stdout) = run_status(&["read", key]).await;
    if ok { stdout } else { String::new() }
}

pub fn valid_securenets(content: &str) -> bool {
    content.lines().all(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return true;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        (parts.len() == 1 || parts.len() == 2)
            && parts
                .iter()
                .all(|part| part.parse::<std::net::Ipv4Addr>().is_ok())
    })
}

pub async fn write_securenets(content: &str) -> bool {
    valid_securenets(content) && run_stdin(&["write-securenets"], content.as_bytes()).await
}

pub fn log_path(op: &str) -> Option<PathBuf> {
    match op {
        "setup" => Some(Path::new(DIR).join("setup.log")),
        "make" => Some(Path::new(DIR).join("make.log")),
        _ => None,
    }
}

pub fn pid_path(op: &str) -> Option<PathBuf> {
    log_path(op).map(|path| path.with_extension("pid"))
}

pub async fn start_setup() -> bool {
    start_background("setup", "/usr/local/sbin/rustmin-install", &["nis"]).await
}

pub async fn start_make_maps() -> bool {
    start_background("make", HELPER, &["make-maps"]).await
}

async fn start_background(op: &str, helper: &str, args: &[&str]) -> bool {
    let Some(log_path) = log_path(op) else {
        return false;
    };
    let Some(dir) = log_path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let Ok(log) = std::fs::File::create(&log_path) else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(helper);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            if let Some(pid_path) = pid_path(op) {
                let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            }
            true
        }
        Err(_) => false,
    }
}

async fn ok(args: &[&str]) -> bool {
    run_status(args).await.0
}

async fn run_status(args: &[&str]) -> (bool, String) {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(args.iter().copied())
        .output()
        .await;

    match output {
        Ok(output) => (output.status.success(), String::from_utf8_lossy(&output.stdout).to_string()),
        Err(_) => (false, String::new()),
    }
}

async fn run(args: &[&str]) -> String {
    run_status(args).await.1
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
    use super::{valid_domain, valid_map_name, valid_securenets, valid_server};

    #[test]
    fn validates_nis_inputs() {
        assert!(valid_domain("rumahmode.co.id"));
        assert!(valid_domain("corp"));
        assert!(!valid_domain("bad domain"));
        assert!(valid_server("nis.rumahmode.co.id"));
        assert!(valid_server("192.0.2.10"));
        assert!(!valid_server("host;id"));
        assert!(!valid_server("localhost"));
        assert!(valid_map_name("passwd"));
        assert!(valid_map_name("netgroup"));
        assert!(!valid_map_name("../passwd"));
        assert!(valid_securenets("192.0.2.0 255.255.255.0\n# comment\n127.0.0.1\n"));
        assert!(!valid_securenets("evil;id\n"));
    }
}
