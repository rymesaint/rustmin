use std::collections::HashMap;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Serialize, Clone)]
pub struct SettingDef {
    pub directive: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub options: Vec<String>,
    pub kind: &'static str,
}

pub fn schema() -> Vec<SettingDef> {
    vec![
        SettingDef {
            directive: "PasswordAuthentication",
            label: "Password authentication",
            section: "Authentication",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "PubkeyAuthentication",
            label: "Public key authentication",
            section: "Authentication",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "KbdInteractiveAuthentication",
            label: "Keyboard-interactive authentication",
            section: "Authentication",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "PermitRootLogin",
            label: "Permit root login",
            section: "Authentication",
            options: vec![
                "yes".into(),
                "no".into(),
                "prohibit-password".into(),
                "forced-commands-only".into(),
            ],
            kind: "select",
        },
        SettingDef {
            directive: "PermitEmptyPasswords",
            label: "Permit empty passwords",
            section: "Authentication",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "MaxAuthTries",
            label: "Max auth tries",
            section: "Authentication",
            options: vec![],
            kind: "number",
        },
        SettingDef {
            directive: "LoginGraceTime",
            label: "Login grace time",
            section: "Authentication",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "AuthenticationMethods",
            label: "Authentication methods",
            section: "Authentication",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "Port",
            label: "Port",
            section: "Networking",
            options: vec![],
            kind: "number",
        },
        SettingDef {
            directive: "AddressFamily",
            label: "Address family",
            section: "Networking",
            options: vec!["any".into(), "inet".into(), "inet6".into()],
            kind: "select",
        },
        SettingDef {
            directive: "ListenAddress",
            label: "Listen address",
            section: "Networking",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "ClientAliveInterval",
            label: "Client alive interval (detik)",
            section: "Networking",
            options: vec![],
            kind: "number",
        },
        SettingDef {
            directive: "ClientAliveCountMax",
            label: "Client alive count max",
            section: "Networking",
            options: vec![],
            kind: "number",
        },
        SettingDef {
            directive: "TCPKeepAlive",
            label: "TCP keep alive",
            section: "Networking",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "AllowUsers",
            label: "Allow users",
            section: "Access Control",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "DenyUsers",
            label: "Deny users",
            section: "Access Control",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "AllowGroups",
            label: "Allow groups",
            section: "Access Control",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "DenyGroups",
            label: "Deny groups",
            section: "Access Control",
            options: vec![],
            kind: "text",
        },
        SettingDef {
            directive: "StrictModes",
            label: "Strict modes",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "IgnoreRhosts",
            label: "Ignore rhosts",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "HostbasedAuthentication",
            label: "Hostbased authentication",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "X11Forwarding",
            label: "X11 forwarding",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "AllowTcpForwarding",
            label: "Allow TCP forwarding",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into(), "all".into(), "local".into(), "remote".into()],
            kind: "select",
        },
        SettingDef {
            directive: "GatewayPorts",
            label: "Gateway ports",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into(), "clientspecified".into()],
            kind: "select",
        },
        SettingDef {
            directive: "PermitTunnel",
            label: "Permit tunnel",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into(), "point-to-point".into(), "ethernet".into()],
            kind: "select",
        },
        SettingDef {
            directive: "PrintMotd",
            label: "Print motd",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "PermitUserEnvironment",
            label: "Permit user environment",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
        SettingDef {
            directive: "Compression",
            label: "Compression",
            section: "Misc Options",
            options: vec!["yes".into(), "no".into()],
            kind: "select",
        },
    ]
}

pub fn validate_value(directive: &str, value: &str) -> bool {
    let definitions = schema();
    let def = definitions.iter().find(|item| item.directive == directive);
    let Some(def) = def else {
        return false;
    };

    if value.contains('\n') || value.contains(';') || value.contains('"') || value.contains('\'') {
        return false;
    }

    if def.kind == "select" {
        return value.is_empty() || def.options.iter().any(|option| option == value);
    }

    match directive {
        "MaxAuthTries" | "ClientAliveInterval" | "ClientAliveCountMax" => {
            value.is_empty() || value.parse::<u32>().is_ok_and(|n| n <= 100_000)
        }
        "Port" => value.is_empty() || value.parse::<u32>().is_ok_and(|n| (1..=65535).contains(&n)),
        "LoginGraceTime" => {
            value.is_empty() || {
                let trimmed = value.trim_end_matches(['s', 'm', 'h', 'd']);
                !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit())
            }
        }
        "ListenAddress" => {
            value.is_empty()
                || value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-'))
        }
        "AllowUsers" | "DenyUsers" | "AllowGroups" | "DenyGroups" => {
            value.is_empty()
                || value.split_whitespace().all(|token| {
                    !token.is_empty()
                        && token
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '@' | '.' | '*' | '!' | '-'))
                })
        }
        "AuthenticationMethods" => {
            value.is_empty()
                || value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ',' | ':' | ' ' | '-'))
        }
        _ => !value.contains('\n'),
    }
}

pub async fn effective() -> HashMap<String, String> {
    let mut map = HashMap::new();

    for line in lines(&["effective"]).await {
        if let Some((key, value)) = line.split_once(' ') {
            map.insert(key.trim().to_lowercase(), value.trim().to_string());
        }
    }

    map
}

pub fn effective_keys() -> Vec<String> {
    schema().iter().map(|def| def.directive.to_lowercase()).collect()
}

pub async fn set_setting(directive: &str, value: &str) -> bool {
    if !validate_value(directive, value) {
        return false;
    }

    ok(&["/usr/local/sbin/rustmin-sshd-set", directive, value]).await
}

#[derive(Serialize)]
pub struct SshKey {
    pub line: u32,
    pub fingerprint: String,
    pub kind: String,
    pub comment: String,
}

pub async fn list_keys(user: &str) -> Vec<SshKey> {
    if !valid_user(user) {
        return Vec::new();
    }

    lines(&["list", user])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.is_empty() {
                return None;
            }
            Some(SshKey {
                line: f[0].parse().ok()?,
                fingerprint: f.get(1).copied().unwrap_or_default().to_string(),
                kind: f.get(2).copied().unwrap_or_default().to_string(),
                comment: f.get(3).copied().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

pub fn valid_key_line(line: &str) -> bool {
    let mut parts = line.split_whitespace();
    let Some(kind) = parts.next() else {
        return false;
    };
    let Some(body) = parts.next() else {
        return false;
    };

    (kind.starts_with("ssh-") || kind.starts_with("ecdsa-") || kind.starts_with("sk-"))
        && body.len() >= 16
        && body
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
}

pub async fn add_key(user: &str, key_line: &str) -> bool {
    if !valid_user(user) || !valid_key_line(key_line) {
        return false;
    }

    ok_with_stdin(&["add", user], &format!("{key_line}\n")).await
}

pub async fn delete_key(user: &str, line: u32) -> bool {
    valid_user(user) && ok(&["delete", user, &line.to_string()]).await
}

pub async fn generate_key(user: &str) -> Option<(String, String)> {
    if !valid_user(user) {
        return None;
    }

    let output = run(&["generate", user], None).await?;
    if !output.0 {
        return None;
    }

    let (private, rest) = output.1.split_once("---PUBLIC---")?;
    let private = private.trim().trim_start_matches("---PRIVATE---").trim().to_string();
    let public = rest.trim().to_string();

    if private.is_empty() || public.is_empty() {
        return None;
    }

    Some((private, public))
}

#[derive(Serialize)]
pub struct HostKey {
    pub name: String,
    pub bits: String,
    pub fingerprint: String,
    pub kind: String,
}

pub async fn host_keys() -> Vec<HostKey> {
    lines(&["host-list"])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 4 {
                return None;
            }
            Some(HostKey {
                name: f[0].to_string(),
                bits: f[1].to_string(),
                fingerprint: f[2].to_string(),
                kind: f[3].to_string(),
            })
        })
        .collect()
}

pub async fn generate_host_key(kind: &str) -> bool {
    matches!(kind, "rsa" | "ecdsa" | "ed25519" | "dsa") && ok(&["host-generate", kind]).await
}

pub fn valid_host_key_name(name: &str) -> bool {
    name.starts_with("ssh_host_")
        && name.ends_with("_key")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

pub async fn delete_host_key(name: &str) -> bool {
    valid_host_key_name(name) && ok(&["host-delete", name]).await
}

pub async fn rotate_host_key(name: &str) -> bool {
    valid_host_key_name(name) && ok(&["host-rotate", name]).await
}

pub fn valid_user(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

pub fn config_files() -> Vec<crate::services::server_modules::ConfigFile> {
    use crate::services::server_modules::ConfigFile;

    let mut files = vec![
        ConfigFile {
            path: "/etc/ssh/sshd_config".to_string(),
            label: "SSHD Global Configuration".to_string(),
        },
        ConfigFile {
            path: "/etc/ssh/ssh_config".to_string(),
            label: "Client Global Configuration".to_string(),
        },
    ];

    for dir in ["/etc/ssh/sshd_config.d", "/etc/ssh/ssh_config.d"] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut paths: Vec<String> = entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_file())
                .map(|entry| entry.path().to_string_lossy().to_string())
                .collect();
            paths.sort();

            for path in paths {
                let label = std::path::Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.clone());
                files.push(ConfigFile {
                    label: format!("{}: {label}", if dir.contains("sshd") { "SSHD" } else { "Client" }),
                    path,
                });
            }
        }
    }

    files
}

async fn lines(args: &[&str]) -> Vec<String> {
    match run(args, None).await {
        Some((_, stdout, _)) => stdout.lines().map(str::to_string).collect(),
        None => Vec::new(),
    }
}

async fn ok(args: &[&str]) -> bool {
    run(args, None).await.map(|(status, _, _)| status).unwrap_or(false)
}

async fn ok_with_stdin(args: &[&str], stdin_data: &str) -> bool {
    run(args, Some(stdin_data))
        .await
        .map(|(status, _, _)| status)
        .unwrap_or(false)
}

async fn run(args: &[&str], stdin_data: Option<&str>) -> Option<(bool, String, String)> {
    let script = if args.first().is_some_and(|arg| arg.starts_with("/usr/local/sbin/")) {
        args[0]
    } else {
        "/usr/local/sbin/rustmin-sshkeys"
    };
    let rest: &[&str] = if script.starts_with("/usr/local/sbin/rustmin-sshd-set") {
        &args[1..]
    } else {
        args
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(script);
    cmd.args(rest.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().ok()?;

    if let Some(mut stdin) = child.stdin.take()
        && let Some(data) = stdin_data
    {
        let _ = stdin.write_all(data.as_bytes()).await;
    }

    let output = child.wait_with_output().await.ok()?;

    Some((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::validate_value;

    #[test]
    fn validates_ssh_setting_values() {
        assert!(validate_value("PasswordAuthentication", "yes"));
        assert!(validate_value("PasswordAuthentication", "no"));
        assert!(!validate_value("PasswordAuthentication", "maybe"));
        assert!(validate_value("PermitRootLogin", "prohibit-password"));
        assert!(validate_value("Port", "2222"));
        assert!(!validate_value("Port", "99999"));
        assert!(!validate_value("Port", "abc"));
        assert!(validate_value("AllowUsers", "alice bob@203.0.113.8"));
        assert!(!validate_value("AllowUsers", "alice;rm -rf"));
        assert!(!validate_value("DirektifNgawur", "yes"));
        assert!(validate_value("MaxAuthTries", ""));
    }
}
