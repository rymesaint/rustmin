use serde::Serialize;
use tokio::process::Command;

#[derive(Serialize, Clone)]
pub struct ServiceStatus {
    pub name: String,
    pub active: bool,
    pub status: String,
}

const SERVICES: [&str; 26] = [
    "nginx",
    "mariadb",
    "postgresql",
    "postfix",
    "dovecot",
    "php7.4-fpm",
    "php8.2-fpm",
    "php8.3-fpm",
    "php8.4-fpm",
    "named",
    "redis-server",
    "fail2ban",
    "clamav-freshclam",
    "firewalld",
    "cron",
    "ssh",
    "rsyslog",
    "atd",
    "milter-greylist",
    "opendkim",
    "saslauthd",
    "postgrey",
    "apache2",
    "proftpd",
    "spamassassin",
    "caddy",
];

/// Every service the panel is allowed to control. Adding one here also needs a
/// matching sudoers entry in `/etc/sudoers.d/rustmin`.
pub fn allowed(name: &str) -> bool {
    SERVICES.contains(&name)
}

pub fn allowed_names() -> &'static [&'static str] {
    &SERVICES
}

pub async fn statuses() -> Vec<ServiceStatus> {
    let mut statuses = Vec::new();

    for name in SERVICES {
        let output = Command::new("sudo")
            .args(["-n", "/bin/systemctl", "is-active", name])
            .output()
            .await;

        let (active, status) = match output {
            Ok(output) => {
                let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let active = output.status.success() && status == "active";

                (active, status)
            }
            Err(_) => (false, "unknown".to_string()),
        };

        statuses.push(ServiceStatus {
            name: name.to_string(),
            active,
            status,
        });
    }

    statuses
}

pub async fn control(name: &str, action: &str) -> bool {
    if !allowed(name) {
        return false;
    }

    Command::new("sudo")
        .args(["-n", "/bin/systemctl", action, name])
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}
