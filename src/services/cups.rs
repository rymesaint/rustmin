use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-cups";
pub const DIR: &str = "/opt/rustmin/cups";

#[derive(Serialize, Clone)]
pub struct Printer {
    pub name: String,
    pub state: String,
    pub enabled: bool,
    pub uri: String,
}

#[derive(Serialize, Clone)]
pub struct PrintJob {
    pub rank: String,
    pub owner: String,
    pub id: String,
    pub title: String,
}

pub fn valid_printer_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.contains("..")
        && value.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn valid_uri(value: &str) -> bool {
    [
        "ipp://",
        "ipps://",
        "socket://",
        "usb://",
        "dnssd://",
        "http://",
        "https://",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix))
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
        && value.len() <= 512
}

pub fn valid_model(value: &str) -> bool {
    value.is_empty()
        || (!value.contains("..")
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | ':' | '-')))
}

pub fn valid_job_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub async fn installed() -> bool {
    run(&["installed"]).await.1.trim() == "yes"
}

pub async fn service_status() -> String {
    let (_, out) = run(&["service-status"]).await;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        "inactive".to_string()
    } else {
        trimmed.to_string()
    }
}

pub async fn status_text() -> String {
    run(&["status"]).await.1.trim().to_string()
}

pub async fn printers() -> Vec<Printer> {
    let (_, list) = run(&["list"]).await;
    let mut result = Vec::new();

    for line in list.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("printer") {
            continue;
        }
        let Some(name) = parts.next() else {
            continue;
        };
        if !valid_printer_name(name) {
            continue;
        }
        let enabled = line.contains("enabled");
        let (_, uri_out) = run(&["uri", name]).await;
        let uri = uri_out
            .rsplit_once(':')
            .map(|(_, uri)| uri.trim().to_string())
            .unwrap_or_default();

        result.push(Printer {
            name: name.to_string(),
            state: line.trim().to_string(),
            enabled,
            uri,
        });
    }

    result
}

pub async fn jobs(printer: &str) -> Vec<PrintJob> {
    if !valid_printer_name(printer) {
        return Vec::new();
    }
    let (_, out) = run(&["jobs", printer]).await;

    out.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            // lpq rows look like: rank owner job title total-bytes status
            if fields.len() < 3 {
                return None;
            }
            let id = fields.iter().find(|token| {
                token.contains('-') && token.rsplit('-').next().is_some_and(|n| n.parse::<u32>().is_ok())
            })?;
            Some(PrintJob {
                rank: fields.first().copied().unwrap_or_default().to_string(),
                owner: fields.get(1).copied().unwrap_or_default().to_string(),
                title: fields.get(3..).map(|rest| rest.join(" ")).unwrap_or_default(),
                id: id.to_string(),
            })
        })
        .collect()
}

pub async fn add(name: &str, uri: &str, model: &str) -> bool {
    valid_printer_name(name) && valid_uri(uri) && valid_model(model) && ok(&["add", name, uri, model]).await
}

pub async fn enable(name: &str) -> bool {
    valid_printer_name(name) && ok(&["enable", name]).await
}

pub async fn disable(name: &str) -> bool {
    valid_printer_name(name) && ok(&["disable", name]).await
}

pub async fn delete(name: &str) -> bool {
    valid_printer_name(name) && ok(&["delete", name]).await
}

pub async fn set_default(name: &str) -> bool {
    valid_printer_name(name) && ok(&["default", name]).await
}

pub async fn cancel(job: &str) -> bool {
    valid_job_id(job) && ok(&["cancel", job]).await
}

pub async fn service_control(action: &str) -> bool {
    matches!(action, "start" | "stop" | "restart") && ok(&["service", action]).await
}

pub fn log_path(op: &str) -> Option<PathBuf> {
    match op {
        "setup" => Some(Path::new(DIR).join("setup.log")),
        _ => None,
    }
}

pub fn pid_path(op: &str) -> Option<PathBuf> {
    log_path(op).map(|path| path.with_extension("pid"))
}

pub async fn start_setup() -> bool {
    let Some(log_path) = log_path("setup") else {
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
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-install").arg("cups");
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            if let Some(pid_path) = pid_path("setup") {
                let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            }
            true
        }
        Err(_) => false,
    }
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
    use super::{valid_job_id, valid_model, valid_printer_name, valid_uri};

    #[test]
    fn validates_printer_inputs() {
        assert!(valid_printer_name("OfficePrinter"));
        assert!(!valid_printer_name("bad name"));
        assert!(!valid_printer_name("-bad"));
        assert!(valid_uri("ipp://192.0.2.10/ipp/print"));
        assert!(valid_uri("socket://192.0.2.10:9100"));
        assert!(!valid_uri("file:///etc/passwd"));
        assert!(!valid_uri("ipp://bad host"));
        assert!(valid_model("everywhere"));
        assert!(valid_model(""));
        assert!(!valid_model("model;id"));
        assert!(valid_job_id("Office-12"));
        assert!(!valid_job_id("12;rm"));
    }
}
