use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-backup";
pub const DIR: &str = "/opt/rustmin/backups";

#[derive(Serialize)]
pub struct Backup {
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

pub fn list() -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(DIR) else {
        return Vec::new();
    };

    let mut backups: Vec<Backup> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();

            if !valid_name(&name) {
                return None;
            }

            let metadata = entry.metadata().ok()?;
            let modified = metadata
                .modified()
                .unwrap_or(SystemTime::UNIX_EPOCH)
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);

            Some(Backup {
                name,
                size: metadata.len(),
                modified,
            })
        })
        .collect();

    backups.sort_by(|a, b| b.modified.cmp(&a.modified));
    backups
}

pub fn valid_name(name: &str) -> bool {
    name.ends_with(".tar.gz")
        && !name.starts_with('.')
        && !name.contains("..")
        && !name.contains('/')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn backup_path(name: &str) -> Option<PathBuf> {
    valid_name(name).then(|| Path::new(DIR).join(name))
}

pub fn source_allowed(src: &str) -> bool {
    if !src.starts_with('/') || src == "/" {
        return false;
    }

    !matches!(
        src,
        "/proc" | "/sys" | "/dev" | "/run" | "/etc/shadow" | "/etc/gshadow"
    ) && !src.starts_with("/proc/")
        && !src.starts_with("/sys/")
        && !src.starts_with("/dev/")
        && !src.starts_with("/run/")
        && Path::new(src).exists()
}

fn slug(label: &str) -> String {
    let slug: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    let slug = slug.trim_matches('-').to_string();

    if slug.is_empty() {
        "backup".to_string()
    } else {
        slug.chars().take(40).collect()
    }
}

pub fn make_name(label: &str, src: &str) -> String {
    let base = if label.trim().is_empty() {
        src.trim_matches('/').replace('/', "-")
    } else {
        label.trim().to_string()
    };

    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    format!("{}-{}.tar.gz", slug(&base), stamp)
}

/// Starts the tar in the background; large directories can take minutes.
pub async fn create(src: &str, name: &str) -> bool {
    if !source_allowed(src) || !valid_name(name) {
        return false;
    }

    let log_path = Path::new(DIR).join(format!("{name}.log"));
    let Ok(log) = std::fs::File::create(&log_path) else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(["create", src, name]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            let pid_path = Path::new(DIR).join(format!("{name}.pid"));
            let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            true
        }
        Err(_) => false,
    }
}

pub fn delete(name: &str) -> bool {
    let Some(path) = backup_path(name) else {
        return false;
    };

    std::fs::remove_file(&path).is_ok()
}

#[derive(Serialize)]
pub struct BrowseEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

pub fn browse_allowed(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("/proc/")
        && !path.starts_with("/sys/")
        && !path.starts_with("/dev/")
        && !path.starts_with("/run/")
        && path != "/proc"
        && path != "/sys"
        && path != "/dev"
        && path != "/run"
}

pub async fn browse(path: &str) -> Vec<BrowseEntry> {
    if !browse_allowed(path) {
        return Vec::new();
    }

    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(["list", path])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    let base = path.trim_end_matches('/');

    let mut entries: Vec<BrowseEntry> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let (kind, name) = line.split_once('\t')?;

            Some(BrowseEntry {
                path: format!("{base}/{name}"),
                name: name.to_string(),
                is_dir: kind == "d",
            })
        })
        .collect();

    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.cmp(&b.name)));
    entries
}
