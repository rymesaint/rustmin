use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-perl";
pub const DIR: &str = "/opt/rustmin/perl";
const CACHE_TTL: Duration = Duration::from_secs(300);

#[derive(Serialize, Clone)]
pub struct PerlModule {
    pub name: String,
    pub version: String,
}

static CACHE: Mutex<Option<(Instant, Vec<PerlModule>)>> = Mutex::new(None);

pub fn valid_module(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name.split("::").all(|part| {
            !part.is_empty()
                && part.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

pub fn invalidate() {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = None;
    }
}

pub async fn version() -> String {
    let output = Command::new("perl")
        .args(["-v"])
        .output()
        .await;

    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_string(),
        Err(_) => String::new(),
    }
}

pub async fn list() -> Vec<PerlModule> {
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, modules)) = &*cache {
            if at.elapsed() < CACHE_TTL {
                return modules.clone();
            }
        }
    }

    let output = run(&["list"]).await;
    let modules: Vec<PerlModule> = output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            let version = fields.next().unwrap_or("").to_string();

            if !valid_module(name) {
                return None;
            }

            Some(PerlModule {
                name: name.to_string(),
                version,
            })
        })
        .collect();

    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((Instant::now(), modules.clone()));
    }

    modules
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

pub async fn start_install(module: &str) -> bool {
    valid_module(module) && start("install", &[module]).await
}

pub async fn start_uninstall(module: &str) -> bool {
    valid_module(module) && start("uninstall", &[module]).await
}

async fn start(op: &str, args: &[&str]) -> bool {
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
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            if let Some(pid_path) = pid_path(op) {
                let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            }
            invalidate();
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
    use super::valid_module;

    #[test]
    fn validates_perl_module_names() {
        assert!(valid_module("DBI"));
        assert!(valid_module("Mojolicious"));
        assert!(valid_module("DBD::mysql"));
        assert!(valid_module("Data::Dumper"));
        assert!(!valid_module("DBI;rm -rf /"));
        assert!(!valid_module("1DBI"));
        assert!(!valid_module("DBI::"));
        assert!(!valid_module(""));
        assert!(!valid_module("Foo Bar"));
    }
}
