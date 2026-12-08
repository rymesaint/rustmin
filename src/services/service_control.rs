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

pub const WEB_SERVERS: [&str; 3] = ["nginx", "apache2", "caddy"];

pub fn ports_busy(ss_output: &str) -> bool {
    ss_output.lines().any(|line| {
        let local = line.split_whitespace().nth(3).unwrap_or_default();
        matches!(local.rsplit(':').next(), Some("80") | Some("443"))
    })
}

pub fn conflict_message(service: &str, target_active: bool, others_active: &[&str], busy: bool) -> Option<String> {
    if target_active || !WEB_SERVERS.contains(&service) {
        return None;
    }
    if !others_active.is_empty() && busy {
        return Some(format!(
            "{} masih berjalan dan memakai port 80/443. Hentikan dulu {} sebelum menyalakan {}.",
            others_active.join(", "),
            others_active.join(", "),
            service
        ));
    }
    if busy {
        return Some(
            "Port 80/443 sudah dipakai proses lain di server ini. Cari prosesnya (ss -tlnp) lalu hentikan, baru nyalakan webserver."
                .to_string(),
        );
    }
    None
}

/// Deteksi bentrok sebelum menyalakan webserver: webserver lain yang sedang
/// aktif dan/atau port 80/443 yang sudah terpakai proses lain.
pub async fn webserver_conflict(service: &str) -> Option<String> {
    if !WEB_SERVERS.contains(&service) {
        return None;
    }

    let all = statuses().await;
    let target_active = all.iter().find(|s| s.name == service).is_some_and(|s| s.active);
    if target_active {
        return None;
    }
    let others: Vec<&str> = WEB_SERVERS
        .iter()
        .filter(|name| **name != service && all.iter().any(|s| s.name == **name && s.active))
        .copied()
        .collect();

    let ss_out = Command::new("ss")
        .args(["-tln"])
        .output()
        .await
        .map(|out| String::from_utf8_lossy(&out.stdout).to_string())
        .unwrap_or_default();

    conflict_message(service, target_active, &others, ports_busy(&ss_out))
}

pub fn allowed_names() -> &'static [&'static str] {
    &SERVICES
}

fn parse_status_lines(output: &str, names: &[&str]) -> Option<Vec<ServiceStatus>> {
    let lines: Vec<&str> = output.lines().map(str::trim).collect();
    if lines.len() != names.len() {
        return None;
    }
    Some(
        names
            .iter()
            .zip(lines)
            .map(|(name, status)| ServiceStatus {
                name: (*name).to_string(),
                active: status == "active",
                status: status.to_string(),
            })
            .collect(),
    )
}

pub async fn statuses() -> Vec<ServiceStatus> {
    // Satu panggilan multi-unit jauh lebih cepat daripada 26 proses sudo
    // berurutan (~40ms vs ~750ms terukur).
    let output = Command::new("sudo")
        .arg("-n")
        .arg("/bin/systemctl")
        .arg("is-active")
        .args(SERVICES)
        .output()
        .await;
    if let Ok(output) = &output
        && let Some(statuses) = parse_status_lines(&String::from_utf8_lossy(&output.stdout), &SERVICES)
    {
        return statuses;
    }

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

#[cfg(test)]
mod tests {
    use super::{conflict_message, parse_status_lines, ports_busy};

    const SS_SAMPLE: &str = "State Recv-Q Send-Q Local Address:Port Peer Address:Port\nLISTEN 0 511 0.0.0.0:80 0.0.0.0:*\nLISTEN 0 4096 127.0.0.1:8444 0.0.0.0:*\nLISTEN 0 511 [::]:443 [::]:*\n";

    #[test]
    fn parses_multi_unit_status_lines_in_order() {
        let parsed = parse_status_lines("active\ninactive\nfailed\n", &["nginx", "caddy", "apache2"]).expect("parses");
        assert!(parsed[0].active);
        assert_eq!(parsed[1].name, "caddy");
        assert!(!parsed[1].active);
        assert_eq!(parsed[2].status, "failed");

        assert!(parse_status_lines("active\n", &["nginx", "caddy"]).is_none());
        assert!(parse_status_lines("", &["nginx"]).is_none());
    }

    #[test]
    fn detects_busy_web_ports_only() {
        assert!(ports_busy(SS_SAMPLE));
        assert!(!ports_busy("LISTEN 0 4096 127.0.0.1:8444 0.0.0.0:*\n"));
        assert!(!ports_busy(""));
    }

    #[test]
    fn builds_conflict_messages() {
        assert!(
            conflict_message("caddy", false, &["nginx"], true)
                .unwrap()
                .contains("nginx")
        );
        assert!(
            conflict_message("apache2", false, &[], true)
                .unwrap()
                .contains("Port 80/443")
        );
        assert!(conflict_message("nginx", true, &["apache2"], true).is_none());
        assert!(conflict_message("nginx", false, &["apache2"], false).is_none());
        assert!(conflict_message("redis-server", false, &["nginx"], true).is_none());
    }
}
