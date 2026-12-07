use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-grub";

#[derive(Serialize, Clone)]
pub struct SettingDef {
    pub directive: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub options: Vec<String>,
}

pub fn schema() -> Vec<SettingDef> {
    vec![
        SettingDef {
            directive: "GRUB_DEFAULT",
            label: "Default boot entry",
            kind: "text",
            options: vec![],
        },
        SettingDef {
            directive: "GRUB_TIMEOUT",
            label: "Timeout (detik, -1 = tunggu)",
            kind: "number",
            options: vec![],
        },
        SettingDef {
            directive: "GRUB_TIMEOUT_STYLE",
            label: "Timeout style",
            kind: "select",
            options: vec!["hidden".into(), "menu".into(), "countdown".into()],
        },
        SettingDef {
            directive: "GRUB_CMDLINE_LINUX_DEFAULT",
            label: "Kernel args (semua kecuali recovery)",
            kind: "text",
            options: vec![],
        },
        SettingDef {
            directive: "GRUB_CMDLINE_LINUX",
            label: "Kernel args (umum)",
            kind: "text",
            options: vec![],
        },
        SettingDef {
            directive: "GRUB_TERMINAL",
            label: "Terminal",
            kind: "select",
            options: vec!["console".into(), "serial".into(), "console serial".into()],
        },
        SettingDef {
            directive: "GRUB_DISABLE_LINUX_UUID",
            label: "Disable linux UUID",
            kind: "select",
            options: vec!["true".into(), "false".into()],
        },
        SettingDef {
            directive: "GRUB_GFXMODE",
            label: "Graphics mode",
            kind: "text",
            options: vec![],
        },
    ]
}

pub fn validate_value(directive: &str, value: &str) -> bool {
    let definitions = schema();
    let Some(def) = definitions.iter().find(|item| item.directive == directive) else {
        return false;
    };

    if value.contains('\n') || value.contains(';') || value.contains('"') || value.contains('\'') {
        return false;
    }

    match def.kind {
        "select" => value.is_empty() || def.options.iter().any(|option| option == value),
        "number" => value.is_empty() || value.parse::<i32>().is_ok_and(|n| (-1..=3600).contains(&n)),
        _ => match directive {
            "GRUB_DEFAULT" => {
                value.is_empty()
                    || value == "saved"
                    || value.parse::<u32>().is_ok()
                    || value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '.' | ',' | ':' | '-'))
            }
            "GRUB_CMDLINE_LINUX_DEFAULT" | "GRUB_CMDLINE_LINUX" => value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '.' | ',' | ':' | '=' | '/' | '-')),
            "GRUB_GFXMODE" => {
                value.is_empty() || value == "auto" || {
                    let parts: Vec<&str> = value.split('x').collect();
                    (parts.len() == 2 || parts.len() == 3)
                        && parts.iter().all(|part| part.parse::<u32>().is_ok_and(|n| n >= 1))
                }
            }
            _ => false,
        },
    }
}

pub fn installed() -> bool {
    Path::new("/usr/sbin/update-grub").exists() || Path::new("/usr/sbin/grub-mkconfig").exists()
}

pub async fn read_defaults() -> Result<String, String> {
    let (ok, stdout) = run(&["read-defaults"]).await;
    if ok {
        Ok(stdout)
    } else {
        Err("Tidak dapat membaca /etc/default/grub.".to_string())
    }
}

pub fn parse_defaults(content: &str) -> HashMap<String, String> {
    let mut values = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values.insert(
                key.trim().to_string(),
                value.trim().trim_matches('"').trim_matches('\'').to_string(),
            );
        }
    }
    values
}

pub async fn effective() -> HashMap<String, String> {
    match read_defaults().await {
        Ok(content) => parse_defaults(&content),
        Err(_) => HashMap::new(),
    }
}

pub async fn set_value(directive: &str, value: &str) -> bool {
    validate_value(directive, value) && ok(&["set", directive, value]).await
}

pub async fn write_defaults(content: &str) -> bool {
    !content.trim().is_empty()
        && content.len() <= 256 * 1024
        && run_stdin(&["write-defaults"], content.as_bytes()).await
}

pub async fn regenerate() -> bool {
    ok(&["regenerate"]).await
}

pub async fn entries() -> Vec<String> {
    let (ok, stdout) = run(&["read-cfg"]).await;
    if !ok {
        return Vec::new();
    }

    let mut titles = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("menuentry") {
            let rest = rest.trim_start();
            let title = if let Some(stripped) = rest.strip_prefix('\'') {
                stripped.split('\'').next().unwrap_or_default()
            } else if let Some(stripped) = rest.strip_prefix('"') {
                stripped.split('"').next().unwrap_or_default()
            } else {
                rest.split_whitespace().next().unwrap_or_default()
            };
            if !title.is_empty() {
                let title = title.to_string();
                if !titles.contains(&title) {
                    titles.push(title);
                }
            }
        }
    }

    titles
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
    use super::{parse_defaults, validate_value};

    #[test]
    fn validates_grub_values() {
        assert!(validate_value("GRUB_TIMEOUT", "5"));
        assert!(validate_value("GRUB_TIMEOUT", "-1"));
        assert!(!validate_value("GRUB_TIMEOUT", "99999"));
        assert!(!validate_value("GRUB_TIMEOUT", "abc"));
        assert!(validate_value("GRUB_TIMEOUT_STYLE", "menu"));
        assert!(!validate_value("GRUB_TIMEOUT_STYLE", "fancy"));
        assert!(validate_value("GRUB_CMDLINE_LINUX_DEFAULT", "quiet splash"));
        assert!(!validate_value("GRUB_CMDLINE_LINUX_DEFAULT", "quiet; rm -rf /"));
        assert!(validate_value("GRUB_DEFAULT", "saved"));
        assert!(validate_value("GRUB_GFXMODE", "1920x1080"));
        assert!(!validate_value("GRUB_UNKNOWN", "1"));
    }

    #[test]
    fn parses_defaults() {
        let parsed = parse_defaults("GRUB_DEFAULT=0\n# comment\nGRUB_CMDLINE_LINUX_DEFAULT=\"quiet splash\"\n");
        assert_eq!(parsed.get("GRUB_DEFAULT").map(|v| v.as_str()), Some("0"));
        assert_eq!(
            parsed.get("GRUB_CMDLINE_LINUX_DEFAULT").map(|v| v.as_str()),
            Some("quiet splash")
        );
    }
}
