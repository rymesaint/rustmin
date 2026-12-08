use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::process::Command;

#[derive(Serialize, Clone)]
pub struct Version {
    pub label: String,
    pub version: String,
}

#[derive(Serialize, Clone)]
pub struct Package {
    pub name: String,
    pub current: String,
    pub candidate: String,
    pub suite: String,
    pub security: bool,
}

#[derive(Serialize, Clone)]
pub struct Repository {
    pub line: String,
    pub enabled: bool,
}

#[derive(Serialize, Clone)]
pub struct UpdateSummary {
    pub total: usize,
    pub security: usize,
}

#[derive(Serialize, Clone)]
pub struct Schedule {
    pub update_lists: bool,
    pub unattended: bool,
    pub autoclean: String,
    pub update_lists_enabled: bool,
    pub unattended_enabled: bool,
}

struct Cache<T> {
    value: Option<(Instant, T)>,
}

impl<T: Clone> Cache<T> {
    fn get(&self, ttl: Duration) -> Option<T> {
        let (at, value) = self.value.as_ref()?;

        (at.elapsed() < ttl).then(|| value.clone())
    }
}

const VERSION_TTL: Duration = Duration::from_secs(3600);
const UPDATE_TTL: Duration = Duration::from_secs(1800);
static VERSIONS: Mutex<Cache<Vec<Version>>> = Mutex::new(Cache { value: None });
static PACKAGES: Mutex<Cache<Vec<Package>>> = Mutex::new(Cache { value: None });

pub async fn package_updates() -> UpdateSummary {
    let packages = upgradable_packages().await;

    UpdateSummary {
        total: packages.len(),
        security: packages.iter().filter(|package| package.security).count(),
    }
}

pub async fn upgradable_packages() -> Vec<Package> {
    if let Ok(cache) = PACKAGES.lock()
        && let Some(packages) = cache.get(UPDATE_TTL)
    {
        return packages;
    }

    let packages = fetch_upgradable().await;

    if let Ok(mut cache) = PACKAGES.lock() {
        cache.value = Some((Instant::now(), packages.clone()));
    }

    packages
}

async fn fetch_upgradable() -> Vec<Package> {
    let output = Command::new("apt")
        .args(["-o", "Acquire::AllowInsecureRepositories=true", "list", "--upgradable"])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_package_line)
        .collect()
}

fn parse_package_line(line: &str) -> Option<Package> {
    if line.starts_with("Listing") || !line.contains('/') {
        return None;
    }

    let (name_suite, rest) = line.split_once('/')?;
    let mut fields = rest.split_whitespace();
    let suite = fields.next()?.to_string();
    let candidate = fields.next()?.to_string();
    let current = rest
        .rsplit("from:")
        .next()
        .and_then(|value| value.split(')').next())
        .map(str::trim)
        .unwrap_or_default()
        .to_string();

    let security = suite.contains("security");

    Some(Package {
        name: name_suite.trim().to_string(),
        current,
        candidate,
        suite,
        security,
    })
}

pub async fn software_versions() -> Vec<Version> {
    if let Ok(cache) = VERSIONS.lock()
        && let Some(versions) = cache.get(VERSION_TTL)
    {
        return versions;
    }

    let versions = fetch_versions().await;

    if let Ok(mut cache) = VERSIONS.lock() {
        cache.value = Some((Instant::now(), versions.clone()));
    }

    versions
}

async fn version_check(command: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(command).args(args).output().await.ok()?;
    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let first = text.lines().map(str::trim).find(|line| !line.is_empty())?;

    Some(first.chars().take(120).collect())
}

async fn fetch_versions() -> Vec<Version> {
    // Semua pemeriksaan berjalan paralel; hasil dirakit kembali sesuai
    // urutan label semula.
    let (nginx, apache, mariadb, postgres, php, node, rust, openssl, postfix, perl) = tokio::join!(
        version_check("nginx", &["-v"]),
        version_check("apache2", &["-v"]),
        version_check("mariadb", &["--version"]),
        version_check("psql", &["--version"]),
        version_check("php", &["-v"]),
        version_check("node", &["-v"]),
        version_check("rustc", &["--version"]),
        version_check("openssl", &["version"]),
        version_check("postconf", &["-d", "mail_version"]),
        version_check("perl", &["-v"]),
    );

    [
        ("Nginx", nginx),
        ("Apache", apache),
        ("MariaDB", mariadb),
        ("PostgreSQL", postgres),
        ("PHP", php),
        ("Node.js", node),
        ("Rust", rust),
        ("OpenSSL", openssl),
        ("Postfix", postfix),
        ("Perl", perl),
    ]
    .into_iter()
    .filter_map(|(label, version)| {
        version.map(|version| Version {
            label: label.to_string(),
            version,
        })
    })
    .collect()
}

pub async fn repositories() -> Vec<Repository> {
    let mut repositories = Vec::new();

    for entry in source_files().await {
        repositories.extend(parse_source_file(&entry));
    }

    repositories
}

async fn source_files() -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from("/etc/apt/sources.list")];

    if let Ok(entries) = tokio::fs::read_dir("/etc/apt/sources.list.d").await {
        let mut dir = entries;
        let mut names = Vec::new();

        while let Ok(Some(entry)) = dir.next_entry().await {
            let path = entry.path();

            if path.extension().is_some_and(|ext| ext == "list" || ext == "sources")
                || path.to_string_lossy().ends_with(".list")
            {
                names.push(path);
            }
        }

        names.sort();
        files.extend(names);
    }

    files
}

fn parse_source_file(path: &PathBuf) -> Vec<Repository> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };

    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| line.starts_with("deb ") || line.starts_with("# deb ") || line.starts_with("#deb "))
        .map(|line| {
            let enabled = line.starts_with("deb ");
            let text = line.trim_start_matches('#').trim().to_string();

            Repository { line: text, enabled }
        })
        .collect()
}

pub async fn schedule() -> Schedule {
    let periodic = read_file("/etc/apt/apt.conf.d/10periodic").await;
    let upgrades = read_file("/etc/apt/apt.conf.d/20auto-upgrades").await;

    let update_lists = setting(&periodic, "APT::Periodic::Update-Package-Lists").unwrap_or(true);
    let autoclean = setting(&periodic, "APT::Periodic::AutocleanInterval")
        .map(|value| value.to_string())
        .unwrap_or_else(|| "0".to_string());
    let unattended = setting(&upgrades, "APT::Periodic::Unattended-Upgrade").unwrap_or(false);

    Schedule {
        update_lists,
        unattended,
        autoclean,
        update_lists_enabled: setting(&periodic, "APT::Periodic::Update-Package-Lists").is_some(),
        unattended_enabled: setting(&upgrades, "APT::Periodic::Unattended-Upgrade").is_some(),
    }
}

pub async fn set_repository_enabled(line: &str, enabled: bool) -> bool {
    let target = line.trim();

    for entry in source_files().await {
        let Ok(content) = tokio::fs::read_to_string(&entry).await else {
            continue;
        };

        let mut changed = false;
        let mut lines: Vec<String> = Vec::new();

        for raw in content.lines() {
            let normalized = raw.trim_start_matches('#').trim();

            if normalized == target {
                changed = true;
                lines.push(if enabled {
                    target.to_string()
                } else {
                    format!("# {target}")
                });
            } else {
                lines.push(raw.to_string());
            }
        }

        if changed {
            return install_apt_file(&entry, &join_lines(&lines)).await;
        }
    }

    false
}

pub async fn remove_repository(line: &str) -> bool {
    let target = line.trim();

    for entry in source_files().await {
        let Ok(content) = tokio::fs::read_to_string(&entry).await else {
            continue;
        };

        let mut changed = false;
        let mut lines: Vec<String> = Vec::new();

        for raw in content.lines() {
            let normalized = raw.trim_start_matches('#').trim();

            if normalized == target {
                changed = true;
            } else {
                lines.push(raw.to_string());
            }
        }

        if changed {
            return install_apt_file(&entry, &join_lines(&lines)).await;
        }
    }

    false
}

pub async fn add_repository(line: &str) -> bool {
    let line = line.trim();

    if !(line.starts_with("deb ") || line.starts_with("deb-src ")) {
        return false;
    }

    let dest = PathBuf::from("/etc/apt/sources.list.d/rustmin.list");
    let existing = tokio::fs::read_to_string(&dest).await.unwrap_or_default();

    if existing.lines().any(|entry| entry.trim() == line) {
        return true;
    }

    let mut content = existing;
    if !content.is_empty() && !content.ends_with('\n') {
        content.push('\n');
    }
    content.push_str(line);
    content.push('\n');

    install_apt_file(&dest, &content).await
}

pub async fn update_schedule(update_lists: Option<bool>, unattended: Option<bool>, autoclean: Option<&str>) -> bool {
    let mut periodic = read_file("/etc/apt/apt.conf.d/10periodic").await;
    let mut upgrades = read_file("/etc/apt/apt.conf.d/20auto-upgrades").await;
    let mut periodic_changed = false;
    let mut upgrades_changed = false;

    if let Some(value) = update_lists {
        periodic = upsert_setting(
            &periodic,
            "APT::Periodic::Update-Package-Lists",
            if value { "1" } else { "0" },
        );
        periodic_changed = true;
    }

    if let Some(value) = autoclean {
        periodic = upsert_setting(&periodic, "APT::Periodic::AutocleanInterval", value);
        periodic_changed = true;
    }

    if let Some(value) = unattended {
        upgrades = upsert_setting(
            &upgrades,
            "APT::Periodic::Unattended-Upgrade",
            if value { "1" } else { "0" },
        );
        upgrades_changed = true;
    }

    let mut ok = true;

    if periodic_changed {
        ok &= install_apt_file(Path::new("/etc/apt/apt.conf.d/10periodic"), &periodic).await;
    }

    if upgrades_changed {
        ok &= install_apt_file(Path::new("/etc/apt/apt.conf.d/20auto-upgrades"), &upgrades).await;
    }

    ok
}

fn join_lines(lines: &[String]) -> String {
    let mut text = lines.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Stages the new content under /opt/rustmin/apt and installs it through
/// the narrowly-scoped root helper.
async fn install_apt_file(dest: &Path, content: &str) -> bool {
    let Some(name) = dest.file_name().and_then(|n| n.to_str()) else {
        return false;
    };

    let staging_dir = Path::new("/opt/rustmin/apt");
    if tokio::fs::create_dir_all(staging_dir).await.is_err() {
        return false;
    }

    let staging = staging_dir.join(name);
    if tokio::fs::write(&staging, content).await.is_err() {
        return false;
    }

    Command::new("sudo")
        .args(["-n", "/usr/local/sbin/rustmin-apt-install", name])
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}

fn upsert_setting(content: &str, key: &str, value: &str) -> String {
    let line = format!("{key} \"{value}\";");
    let mut found = false;
    let mut lines: Vec<String> = Vec::new();

    for raw in content.lines() {
        if raw.trim_start().starts_with(key) {
            if !found {
                lines.push(line.clone());
            }
            found = true;
        } else {
            lines.push(raw.to_string());
        }
    }

    if !found {
        lines.push(line);
    }

    let mut text = lines.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }

    text
}

fn setting(content: &str, key: &str) -> Option<bool> {
    content
        .lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|value| value.trim().trim_end_matches(';').trim().parse::<u32>().ok())
        .map(|value| value != 0)
}

async fn read_file(path: &str) -> String {
    tokio::fs::read_to_string(path).await.unwrap_or_default()
}

pub fn invalidate_packages() {
    if let Ok(mut cache) = PACKAGES.lock() {
        cache.value = None;
    }
}

/// Starts the upgrade in the background: apt can take minutes, far longer
/// than an HTTP request (and the nginx proxy timeout) allows.
pub fn upgrade_running() -> bool {
    let Ok(pid) = std::fs::read_to_string("/opt/rustmin/apt/upgrade.pid") else {
        return false;
    };
    let Ok(pid) = pid.trim().parse::<u32>() else {
        return false;
    };

    pid > 0 && Path::new(&format!("/proc/{pid}")).exists()
}

pub async fn upgrade_packages(names: &[String]) -> bool {
    if names.is_empty() || upgrade_running() {
        return false;
    }

    let log_path = Path::new("/opt/rustmin/apt/upgrade.log");

    let log = std::fs::File::create(log_path);
    let Ok(log) = log else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let mut cmd = Command::new("sudo");
    cmd.args(["-n", "/usr/local/sbin/rustmin-apt-upgrade"]);
    cmd.args(names);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            let _ = std::fs::write(
                "/opt/rustmin/apt/upgrade.pid",
                child.id().map(|id| id.to_string()).unwrap_or_default(),
            );
            true
        }
        Err(_) => false,
    }
}
