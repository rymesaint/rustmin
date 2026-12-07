use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-ruby";
pub const DIR: &str = "/opt/rustmin/ruby";

#[derive(Serialize, Clone)]
pub struct Gem {
    pub name: String,
    pub version: String,
    pub default: bool,
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 64
        && version.chars().next().is_some_and(|c| c.is_ascii_digit())
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
}

pub async fn version() -> String {
    let output = Command::new("gem").args(["--version"]).output().await;

    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

pub async fn list() -> Vec<Gem> {
    let output = run(&["list"]).await;
    let mut gems = Vec::new();

    for line in output.lines() {
        let Some((name, rest)) = line.split_once(" (") else {
            continue;
        };
        let name = name.trim();
        if !valid_name(name) {
            continue;
        }
        let inside = rest.trim_end_matches(')');
        for part in inside.split(',') {
            let part = part.trim();
            if let Some(version) = part.strip_prefix("default: ") {
                gems.push(Gem {
                    name: name.to_string(),
                    version: version.trim().to_string(),
                    default: true,
                });
            } else if valid_version(part) {
                gems.push(Gem {
                    name: name.to_string(),
                    version: part.to_string(),
                    default: false,
                });
            }
        }
    }

    gems.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| b.version.cmp(&a.version))
    });
    gems
}

pub fn log_path(op: &str) -> Option<PathBuf> {
    match op {
        "install" => Some(Path::new(DIR).join("install.log")),
        "uninstall" => Some(Path::new(DIR).join("uninstall.log")),
        _ => None,
    }
}

pub fn pid_path(op: &str) -> Option<PathBuf> {
    log_path(op).map(|path| path.with_extension("pid"))
}

pub async fn start_install(name: &str, version: Option<&str>) -> bool {
    if !valid_name(name) {
        return false;
    }
    if let Some(version) = version
        && !version.is_empty()
        && !valid_version(version)
    {
        return false;
    }
    start("install", name, version.unwrap_or("")).await
}

pub async fn start_uninstall(name: &str, version: &str) -> bool {
    valid_name(name) && valid_version(version) && start("uninstall", name, version).await
}

async fn start(op: &str, name: &str, version: &str) -> bool {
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
    cmd.arg("-n").arg(HELPER).arg(op);
    cmd.args([name, version]);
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
    use super::{valid_name, valid_version};

    #[test]
    fn validates_gem_names_and_versions() {
        assert!(valid_name("rails"));
        assert!(valid_name("bundler"));
        assert!(valid_name("net-imap"));
        assert!(!valid_name("rails;rm"));
        assert!(!valid_name("-rails"));
        assert!(valid_version("7.1.0"));
        assert!(valid_version("0.3.0"));
        assert!(!valid_version("latest"));
        assert!(!valid_version("1.0;id"));
    }
}
