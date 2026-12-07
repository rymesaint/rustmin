use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-wrappers";
const ALLOW: &str = "/etc/hosts.allow";
const DENY: &str = "/etc/hosts.deny";

#[derive(Serialize, Clone)]
pub struct Rule {
    /// 1-based ordinal among non-comment lines in its file.
    pub index: u32,
    pub file: String,
    pub daemon: String,
    pub clients: String,
    pub raw: String,
}

pub fn valid_file(value: &str) -> bool {
    matches!(value, "allow" | "deny")
}

pub fn valid_daemon(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '@' | '.' | '-'))
}

pub fn valid_clients(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && !value.contains('\n')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '*' | '@' | ',' | '!' | '+' | ' '))
}

pub fn valid_content(content: &str) -> bool {
    content.lines().all(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return true;
        }
        match line.split_once(':') {
            Some((daemon, clients)) => {
                valid_daemon(daemon.trim()) && valid_clients(clients.trim())
            }
            None => false,
        }
    })
}

fn parse_file(path: &str, file: &str) -> Vec<Rule> {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let mut rules = Vec::new();
    let mut index = 0u32;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        index += 1;
        let (daemon, clients) = match trimmed.split_once(':') {
            Some((daemon, clients)) => (daemon.trim().to_string(), clients.trim().to_string()),
            None => (trimmed.to_string(), String::new()),
        };
        rules.push(Rule {
            index,
            file: file.to_string(),
            daemon,
            clients,
            raw: trimmed.to_string(),
        });
    }

    rules
}

pub fn rules() -> Vec<Rule> {
    let mut all = parse_file(ALLOW, "allow");
    all.extend(parse_file(DENY, "deny"));
    all
}

pub fn read_file(which: &str) -> String {
    let path = if which == "deny" { DENY } else { ALLOW };
    std::fs::read_to_string(path).unwrap_or_default()
}

pub async fn add(which: &str, daemon: &str, clients: &str) -> bool {
    valid_file(which)
        && valid_daemon(daemon)
        && valid_clients(clients)
        && ok(&["add", which, daemon, clients.trim()]).await
}

pub async fn delete(which: &str, index: u32) -> bool {
    valid_file(which) && index >= 1 && ok(&["delete", which, &index.to_string()]).await
}

pub async fn write_file(which: &str, content: &str) -> bool {
    valid_file(which)
        && content.len() <= 256 * 1024
        && valid_content(content)
        && run_stdin(&["write", which], content.as_bytes()).await
}

async fn ok(args: &[&str]) -> bool {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(args.iter().copied())
        .output()
        .await;

    output.map(|out| out.status.success()).unwrap_or(false)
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
    use super::{valid_clients, valid_content, valid_daemon};

    #[test]
    fn validates_tcp_wrapper_inputs() {
        assert!(valid_daemon("ALL"));
        assert!(valid_daemon("sshd"));
        assert!(!valid_daemon("sshd;id"));
        assert!(valid_clients("192.0.2.0/255.255.255.0"));
        assert!(valid_clients(".example.co.id EXCEPT host.example.co.id"));
        assert!(!valid_clients("host; rm -rf"));
        assert!(valid_content("# comment\nALL: LOCAL\nsshd: 192.0.2.10\n"));
        assert!(!valid_content("ALL LOCAL\n"));
        assert!(!valid_content("sshd: host;id\n"));
    }
}
