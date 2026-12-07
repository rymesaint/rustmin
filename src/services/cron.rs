use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-cron";

pub struct Access {
    pub allow: Option<Vec<String>>,
    pub deny: Vec<String>,
}

pub fn read_access() -> Access {
    Access {
        allow: read_list("/etc/cron.allow"),
        deny: read_list("/etc/cron.deny").unwrap_or_default(),
    }
}

fn read_list(path: &str) -> Option<Vec<String>> {
    let content = std::fs::read_to_string(path).ok()?;

    Some(
        content
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_string)
            .collect(),
    )
}

pub async fn show(username: &str) -> String {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .args(["show", username])
        .output()
        .await;

    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim_end().to_string(),
        Err(_) => String::new(),
    }
}

pub async fn install(username: &str, content: &str) -> bool {
    run_with_stdin(&["install", username], content).await
}

pub async fn remove(username: &str) -> bool {
    run(&["remove", username]).await
}

pub async fn access_add(kind: &str, username: &str) -> bool {
    run(&["access-add", kind, username]).await
}

pub async fn access_remove(kind: &str, username: &str) -> bool {
    run(&["access-remove", kind, username]).await
}

async fn run(args: &[&str]) -> bool {
    run_with_stdin(args, "").await
}

async fn run_with_stdin(args: &[&str], content: &str) -> bool {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(content.as_bytes()).await;
    }

    child.wait().await.map(|status| status.success()).unwrap_or(false)
}
