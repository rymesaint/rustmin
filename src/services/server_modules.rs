use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Serialize, Clone)]
pub struct ConfigFile {
    pub path: String,
    pub label: String,
}

#[derive(Serialize, Clone)]
pub struct ModuleDef {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub package: String,
    pub installed: bool,
    pub version: String,
    pub active: bool,
    pub status: String,
    pub files: Vec<ConfigFile>,
    pub supports_vhost: bool,
}

struct RawModule {
    id: &'static str,
    label: &'static str,
    unit: &'static str,
    package: &'static str,
    probe: &'static str,
    fixed_files: &'static [(&'static str, &'static str)],
    dir_files: Option<(&'static str, &'static str)>,
    supports_vhost: bool,
}

const MODULES: &[RawModule] = &[
    RawModule {
        id: "apache",
        label: "Apache Web Server",
        unit: "apache2",
        package: "apache2",
        probe: "/usr/sbin/apache2",
        fixed_files: &[
            ("/etc/apache2/apache2.conf", "Global Configuration"),
            ("/etc/apache2/ports.conf", "Ports"),
            ("/etc/apache2/envvars", "Environment"),
        ],
        dir_files: Some(("/etc/apache2/sites-available", "Virtual Host")),
        supports_vhost: true,
    },
    RawModule {
        id: "nginx",
        label: "Nginx Webserver",
        unit: "nginx",
        package: "nginx",
        probe: "/usr/sbin/nginx",
        fixed_files: &[
            ("/etc/nginx/nginx.conf", "Global Configuration"),
            ("/etc/nginx/fastcgi_params", "FastCGI Params"),
            ("/etc/nginx/proxy_params", "Proxy Params"),
        ],
        dir_files: Some(("/etc/nginx/sites-available", "Virtual Host")),
        supports_vhost: true,
    },
    RawModule {
        id: "bind",
        label: "BIND DNS Server",
        unit: "named",
        package: "bind9",
        probe: "/usr/sbin/named",
        fixed_files: &[
            ("/etc/bind/named.conf", "Global Configuration"),
            ("/etc/bind/named.conf.options", "Options"),
            ("/etc/bind/named.conf.local", "Local Zones"),
            ("/etc/bind/named.conf.default-zones", "Default Zones"),
        ],
        dir_files: Some(("/var/lib/bind", "Zone File")),
        supports_vhost: true,
    },
    RawModule {
        id: "dovecot",
        label: "Dovecot IMAP/POP3 Server",
        unit: "dovecot",
        package: "dovecot-core",
        probe: "/usr/sbin/dovecot",
        fixed_files: &[("/etc/dovecot/dovecot.conf", "Global Configuration")],
        dir_files: Some(("/etc/dovecot/conf.d", "Configuration")),
        supports_vhost: false,
    },
    RawModule {
        id: "mariadb",
        label: "MariaDB Database Server",
        unit: "mariadb",
        package: "mariadb-server",
        probe: "/usr/sbin/mariadbd",
        fixed_files: &[
            ("/etc/mysql/my.cnf", "Global Configuration"),
            ("/etc/mysql/mariadb.conf.d/50-server.cnf", "Server"),
            ("/etc/mysql/mariadb.conf.d/50-client.cnf", "Client"),
        ],
        dir_files: Some(("/etc/mysql/conf.d", "Configuration")),
        supports_vhost: false,
    },
    RawModule {
        id: "postgresql",
        label: "PostgreSQL Database Server",
        unit: "postgresql",
        package: "postgresql",
        probe: "/usr/bin/psql",
        fixed_files: &[],
        dir_files: None,
        supports_vhost: false,
    },
    RawModule {
        id: "caddy",
        label: "Caddy Web Server",
        unit: "caddy",
        package: "caddy",
        probe: "/usr/bin/caddy",
        fixed_files: &[("/etc/caddy/Caddyfile", "Caddyfile")],
        dir_files: None,
        supports_vhost: false,
    },
    RawModule {
        id: "postfix",
        label: "Postfix Mail Server",
        unit: "postfix",
        package: "postfix",
        probe: "/usr/sbin/postfix",
        fixed_files: &[
            ("/etc/postfix/main.cf", "Main Configuration"),
            ("/etc/postfix/master.cf", "Master Configuration"),
        ],
        dir_files: None,
        supports_vhost: false,
    },
    RawModule {
        id: "procmail",
        label: "Procmail Mail Filter",
        unit: "",
        package: "procmail",
        probe: "/usr/bin/procmail",
        fixed_files: &[("/etc/procmailrc", "Global Configuration")],
        dir_files: None,
        supports_vhost: false,
    },
    RawModule {
        id: "proftpd",
        label: "ProFTPD Server",
        unit: "proftpd",
        package: "proftpd-basic",
        probe: "/usr/sbin/proftpd",
        fixed_files: &[
            ("/etc/proftpd/proftpd.conf", "Global Configuration"),
            ("/etc/default/proftpd", "Defaults"),
        ],
        dir_files: Some(("/etc/proftpd/conf.d", "Configuration")),
        supports_vhost: false,
    },
    RawModule {
        id: "spamassassin",
        label: "SpamAssassin Mail Filter",
        unit: "spamassassin",
        package: "spamassassin",
        probe: "/usr/sbin/spamd",
        fixed_files: &[
            ("/etc/spamassassin/local.cf", "Local Configuration"),
            ("/etc/default/spamassassin", "Defaults"),
        ],
        dir_files: None,
        supports_vhost: false,
    },
    RawModule {
        id: "ssh",
        label: "SSH Server",
        unit: "ssh",
        package: "openssh-server",
        probe: "/usr/sbin/sshd",
        fixed_files: &[
            ("/etc/ssh/sshd_config", "Global Configuration"),
            ("/etc/ssh/ssh_config", "Client Global Configuration"),
        ],
        dir_files: Some(("/etc/ssh/sshd_config.d", "Configuration")),
        supports_vhost: false,
    },
];

pub async fn modules() -> Vec<ModuleDef> {
    let mut result = Vec::new();

    for raw in MODULES {
        result.push(describe(raw).await);
    }

    result
}

pub async fn module(id: &str) -> Option<ModuleDef> {
    let raw = MODULES.iter().find(|module| module.id == id)?;
    Some(describe(raw).await)
}

async fn describe(raw: &RawModule) -> ModuleDef {
    let installed = Path::new(raw.probe).exists();
    let version = if installed {
        package_version(raw.package).await
    } else {
        String::new()
    };
    let (active, status) = if raw.unit.is_empty() {
        (false, "n/a".to_string())
    } else {
        unit_status(raw.unit).await
    };

    let mut files: Vec<ConfigFile> = raw
        .fixed_files
        .iter()
        .map(|(path, label)| ConfigFile {
            path: path.to_string(),
            label: label.to_string(),
        })
        .collect();

    if let Some((dir, label)) = raw.dir_files {
        for path in list_dir_files(dir) {
            let label = format!("{label}: {}", file_name(&path));
            files.push(ConfigFile { path, label });
        }
    }

    if raw.id == "postgresql" {
        for version in ["16", "17"] {
            for name in ["postgresql.conf", "pg_hba.conf", "pg_ident.conf"] {
                let path = format!("/etc/postgresql/{version}/main/{name}");

                if Path::new(&path).exists() {
                    files.push(ConfigFile {
                        label: format!("PostgreSQL {version} - {name}"),
                        path,
                    });
                }
            }

            for path in list_dir_files(&format!("/etc/postgresql/{version}/main/conf.d")) {
                files.push(ConfigFile {
                    label: format!("PostgreSQL {version} - {}", file_name(&path)),
                    path,
                });
            }
        }
    }

    if raw.id == "ssh" {
        for path in list_dir_files("/etc/ssh/ssh_config.d") {
            files.push(ConfigFile {
                label: format!("Client: {}", file_name(&path)),
                path,
            });
        }
    }

    if raw.id == "procmail" {
        for user_file in procmail_user_files() {
            files.push(ConfigFile {
                label: format!("User: {}", file_name(&user_file)),
                path: user_file,
            });
        }
    }

    ModuleDef {
        id: raw.id.to_string(),
        label: raw.label.to_string(),
        unit: raw.unit.to_string(),
        package: raw.package.to_string(),
        installed,
        version,
        active,
        status,
        files,
        supports_vhost: raw.supports_vhost,
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn list_dir_files(dir: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut paths: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.path().to_string_lossy().to_string())
        .filter(|path| {
            !path.ends_with('~')
                && !path.contains(".ucf-")
                && !path.ends_with(".save")
                && !path.ends_with(".save.1")
                && !path.ends_with(".dpkg-old")
                && !path.ends_with(".dpkg-dist")
        })
        .collect();

    paths.sort();
    paths
}

fn procmail_user_files() -> Vec<String> {
    let mut files = Vec::new();

    if let Ok(entries) = std::fs::read_dir("/home") {
        for entry in entries.filter_map(Result::ok) {
            let candidate = entry.path().join(".procmailrc");

            if candidate.exists() {
                files.push(candidate.to_string_lossy().to_string());
            }
        }
    }

    files.sort();
    files
}

async fn package_version(package: &str) -> String {
    let output = Command::new("dpkg-query")
        .args(["-W", "-f=${Version}", package])
        .output()
        .await;

    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        _ => String::new(),
    }
}

async fn unit_status(unit: &str) -> (bool, String) {
    let output = Command::new("systemctl").args(["is-active", unit]).output().await;

    match output {
        Ok(output) => {
            let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
            (output.status.success() && status == "active", status)
        }
        Err(_) => (false, "unknown".to_string()),
    }
}

pub async fn read_config(path: &str) -> String {
    if !path_allowed(path) {
        return String::new();
    }

    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-config-read")
        .arg(path)
        .output()
        .await;

    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).to_string(),
        _ => String::new(),
    }
}

pub async fn write_config(path: &str, content: &str) -> bool {
    if !path_allowed(path) {
        return false;
    }

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-config-write");
    cmd.arg(path);
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    if let Some(mut stdin) = child.stdin.take()
        && stdin.write_all(content.as_bytes()).await.is_err()
    {
        let _ = child.kill().await;
        return false;
    }

    child.wait().await.map(|status| status.success()).unwrap_or(false)
}

pub fn path_allowed(path: &str) -> bool {
    if !path.starts_with('/') || path.contains("..") {
        return false;
    }

    path.starts_with("/etc/nginx/")
        || path.starts_with("/etc/apache2/")
        || path.starts_with("/etc/bind/")
        || path.starts_with("/var/lib/bind/")
        || path.starts_with("/etc/dovecot/")
        || path.starts_with("/etc/mysql/")
        || path == "/etc/my.cnf"
        || path.starts_with("/etc/mariadb.conf.d/")
        || path.starts_with("/etc/postfix/")
        || path.starts_with("/etc/postgresql/")
        || path == "/etc/procmailrc"
        || (path.starts_with("/home/") && path.ends_with("/.procmailrc"))
        || path.starts_with("/etc/proftpd/")
        || path.starts_with("/etc/spamassassin/")
        || path == "/etc/default/spamassassin"
        || path == "/etc/ssh/sshd_config"
        || path.starts_with("/etc/ssh/sshd_config.d/")
        || path == "/etc/Caddyfile"
        || path == "/etc/caddy/Caddyfile"
}

pub fn awstats_domains() -> Vec<String> {
    let Ok(entries) = std::fs::read_dir("/etc/awstats") else {
        return Vec::new();
    };

    let mut domains: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let domain = name.strip_prefix("awstats.")?.strip_suffix(".conf")?;
            let domain = domain.strip_prefix("www.").unwrap_or(domain);

            (!domain.is_empty() && domain != "conf").then(|| domain.to_string())
        })
        .collect();

    domains.sort();
    domains.dedup();
    domains
}

pub async fn awstats_report(domain: &str) -> Option<std::path::PathBuf> {
    if domain.is_empty()
        || !domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    {
        return None;
    }

    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-awstats")
        .args(["report", domain])
        .output()
        .await;

    let Ok(output) = output else {
        return None;
    };

    if !output.status.success() {
        return None;
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let path = std::path::PathBuf::from(path);

    path.exists().then_some(path)
}

pub fn valid_server_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 253
        && !name.contains("..")
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TestOutcome {
    Valid,
    Invalid,
    Unavailable,
}

pub async fn test_config(path: &str) -> (TestOutcome, String) {
    if !path_allowed(path) {
        return (TestOutcome::Invalid, "Path konfigurasi tidak diizinkan.".to_string());
    }

    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-config-write")
        .args(["test", path])
        .output()
        .await;

    let Ok(output) = output else {
        return (TestOutcome::Unavailable, String::new());
    };

    let text = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .trim()
    .chars()
    .take(600)
    .collect::<String>();

    let outcome = match output.status.code() {
        Some(0) => TestOutcome::Valid,
        Some(2) => TestOutcome::Unavailable,
        _ => TestOutcome::Invalid,
    };

    (outcome, text)
}

pub fn setup_log_path(module_id: &str) -> Option<std::path::PathBuf> {
    MODULES
        .iter()
        .find(|module| module.id == module_id)
        .map(|_| std::path::PathBuf::from(format!("/opt/rustmin/apt/setup-{module_id}.log")))
}

pub fn valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'))
}

/// Starts the package installation in the background, logging to
/// /opt/rustmin/apt/setup-<module>.log for the live view.
pub async fn install_module(module_id: &str) -> bool {
    let Some(raw) = MODULES.iter().find(|module| module.id == module_id) else {
        return false;
    };

    if !valid_package_name(raw.package) {
        return false;
    }

    let Some(log_path) = setup_log_path(module_id) else {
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
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-install");
    cmd.arg(raw.package);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            let pid_path = log_path.with_extension("pid");
            let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            true
        }
        Err(_) => false,
    }
}

pub fn awstats_log_path(domain: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("/opt/rustmin/awstats/{domain}.log"))
}

/// Starts AWStats report generation in the background, logging to
/// /opt/rustmin/awstats/<domain>.log.
pub async fn awstats_report_background(domain: &str) -> bool {
    if domain.is_empty()
        || !domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
    {
        return false;
    }

    let log_path = awstats_log_path(domain);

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
    cmd.arg("-n").arg("/usr/local/sbin/rustmin-awstats");
    cmd.args(["report", domain]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            let pid_path = std::path::Path::new("/opt/rustmin/awstats").join(format!("{domain}.pid"));
            let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            true
        }
        Err(_) => false,
    }
}
