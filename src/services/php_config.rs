use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-phpini";

#[derive(Serialize, Clone)]
pub struct PhpVersion {
    pub version: String,
    pub sapis: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct DirectiveDef {
    pub directive: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub kind: &'static str,
    pub options: Vec<String>,
}

const VERSIONS: [&str; 5] = ["7.4", "8.2", "8.3", "8.4", "8.5"];
const SAPIS: [&str; 4] = ["fpm", "cli", "cgi", "apache2"];

pub fn versions() -> Vec<PhpVersion> {
    VERSIONS
        .iter()
        .filter_map(|version| {
            let sapis: Vec<String> = SAPIS
                .iter()
                .filter(|sapi| Path::new(&format!("/etc/php/{version}/{sapi}/php.ini")).exists())
                .map(|sapi| sapi.to_string())
                .collect();

            if sapis.is_empty() {
                None
            } else {
                Some(PhpVersion {
                    version: version.to_string(),
                    sapis,
                })
            }
        })
        .collect()
}

pub fn valid_combo(version: &str, sapi: &str) -> bool {
    VERSIONS.contains(&version)
        && SAPIS.contains(&sapi)
        && Path::new(&format!("/etc/php/{version}/{sapi}/php.ini")).exists()
}

pub fn schema() -> Vec<DirectiveDef> {
    vec![
        DirectiveDef {
            directive: "memory_limit",
            label: "Memory limit",
            section: "Limits",
            kind: "size",
            options: vec![],
        },
        DirectiveDef {
            directive: "upload_max_filesize",
            label: "Upload max filesize",
            section: "Limits",
            kind: "size",
            options: vec![],
        },
        DirectiveDef {
            directive: "post_max_size",
            label: "Post max size",
            section: "Limits",
            kind: "size",
            options: vec![],
        },
        DirectiveDef {
            directive: "max_execution_time",
            label: "Max execution time (detik)",
            section: "Limits",
            kind: "number",
            options: vec![],
        },
        DirectiveDef {
            directive: "max_input_time",
            label: "Max input time (detik)",
            section: "Limits",
            kind: "number",
            options: vec![],
        },
        DirectiveDef {
            directive: "max_input_vars",
            label: "Max input vars",
            section: "Limits",
            kind: "number",
            options: vec![],
        },
        DirectiveDef {
            directive: "max_file_uploads",
            label: "Max file uploads",
            section: "Limits",
            kind: "number",
            options: vec![],
        },
        DirectiveDef {
            directive: "error_reporting",
            label: "Error reporting",
            section: "Errors",
            kind: "text",
            options: vec![],
        },
        DirectiveDef {
            directive: "display_errors",
            label: "Display errors",
            section: "Errors",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "display_startup_errors",
            label: "Display startup errors",
            section: "Errors",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "log_errors",
            label: "Log errors",
            section: "Errors",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "expose_php",
            label: "Expose PHP",
            section: "Misc Options",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "allow_url_fopen",
            label: "Allow URL fopen",
            section: "Misc Options",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "allow_url_include",
            label: "Allow URL include",
            section: "Misc Options",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "file_uploads",
            label: "File uploads",
            section: "Misc Options",
            kind: "select",
            options: vec!["On".into(), "Off".into()],
        },
        DirectiveDef {
            directive: "date.timezone",
            label: "Date timezone",
            section: "Misc Options",
            kind: "text",
            options: vec![],
        },
        DirectiveDef {
            directive: "default_charset",
            label: "Default charset",
            section: "Misc Options",
            kind: "text",
            options: vec![],
        },
        DirectiveDef {
            directive: "precision",
            label: "Precision",
            section: "Misc Options",
            kind: "number",
            options: vec![],
        },
    ]
}

pub fn validate_value(directive: &str, value: &str) -> bool {
    let definitions = schema();
    let Some(def) = definitions.iter().find(|item| item.directive == directive) else {
        return false;
    };

    if value.is_empty() || value.contains('\n') || value.contains('\r') {
        return false;
    }

    match def.kind {
        "select" => def.options.iter().any(|option| option == value),
        "number" => value.parse::<u64>().is_ok_and(|n| n <= 1_000_000),
        "size" => {
            let trimmed = value.trim_end_matches(['K', 'M', 'G', 'k', 'm', 'g']);
            value == "-1" || (!trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()))
        }
        _ => match directive {
            "date.timezone" => value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '/')),
            "error_reporting" => value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '~' | '&' | '|' | '(' | ')' | ' ')),
            "default_charset" => value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')),
            _ => false,
        },
    }
}

pub fn parse_ini(content: &str) -> HashMap<String, String> {
    let mut values = HashMap::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().to_string();
            let value = value.trim().trim_matches('"').to_string();
            values.insert(key, value);
        }
    }

    values
}

pub async fn read_ini(version: &str, sapi: &str) -> Result<String, String> {
    if !valid_combo(version, sapi) {
        return Err("Kombinasi versi PHP dan SAPI tidak ditemukan.".to_string());
    }

    let (ok, stdout, _) = run(&["read", version, sapi], None).await;
    if !ok {
        return Err("php.ini tidak dapat dibaca.".to_string());
    }

    Ok(String::from_utf8_lossy(&stdout).to_string())
}

pub async fn effective(version: &str, sapi: &str) -> HashMap<String, String> {
    match read_ini(version, sapi).await {
        Ok(content) => parse_ini(&content),
        Err(_) => HashMap::new(),
    }
}

pub async fn set_value(version: &str, sapi: &str, directive: &str, value: &str) -> bool {
    valid_combo(version, sapi)
        && validate_value(directive, value)
        && run(&["set", version, sapi, directive, value], None).await.0
}

pub async fn write_raw(version: &str, sapi: &str, content: &str) -> bool {
    valid_combo(version, sapi)
        && !content.trim().is_empty()
        && content.len() <= 1024 * 1024
        && run(&["write", version, sapi], Some(content.as_bytes())).await.0
}

pub fn extensions(version: &str, sapi: &str) -> Vec<String> {
    if !valid_combo(version, sapi) {
        return Vec::new();
    }

    let dir = format!("/etc/php/{version}/{sapi}/conf.d");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            let name = name.strip_suffix(".ini")?;
            let name = name.trim_start_matches(|c: char| c.is_ascii_digit());
            let name = name.strip_prefix('-').unwrap_or(name);
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect();

    names.sort();
    names.dedup();
    names
}

async fn run(args: &[&str], stdin_data: Option<&[u8]>) -> (bool, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return (false, Vec::new(), Vec::new());
    };

    if let Some(mut stdin) = child.stdin.take()
        && let Some(data) = stdin_data
    {
        let _ = stdin.write_all(data).await;
    }

    match child.wait_with_output().await {
        Ok(output) => (output.status.success(), output.stdout, output.stderr),
        Err(_) => (false, Vec::new(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_ini, validate_value};

    #[test]
    fn validates_php_values() {
        assert!(validate_value("memory_limit", "256M"));
        assert!(validate_value("memory_limit", "-1"));
        assert!(!validate_value("memory_limit", "256XB"));
        assert!(!validate_value("memory_limit", ""));
        assert!(validate_value("max_execution_time", "120"));
        assert!(!validate_value("max_execution_time", "-5"));
        assert!(validate_value("display_errors", "Off"));
        assert!(!validate_value("display_errors", "off"));
        assert!(!validate_value("display_errors", "yes"));
        assert!(validate_value("date.timezone", "Asia/Jakarta"));
        assert!(validate_value("error_reporting", "E_ALL & ~E_DEPRECATED"));
        assert!(!validate_value("unknown_directive", "1"));
    }

    #[test]
    fn parses_ini_last_value_wins() {
        let parsed =
            parse_ini("[PHP]\nmemory_limit = 128M\n;memory_limit = 64M\nmemory_limit = 256M\ndisplay_errors = Off\n");
        assert_eq!(parsed.get("memory_limit").map(|v| v.as_str()), Some("256M"));
        assert_eq!(parsed.get("display_errors").map(|v| v.as_str()), Some("Off"));
    }
}
