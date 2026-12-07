use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-terminal";
const MAX_OUTPUT_CHARS: usize = 100_000;

#[derive(Serialize)]
pub struct RunResult {
    pub output: String,
    pub exit_code: i32,
    pub truncated: bool,
}

pub fn valid_command(command: &str) -> bool {
    let trimmed = command.trim();
    !trimmed.is_empty() && command.len() <= 8192 && !trimmed.is_empty()
}

pub fn valid_cwd(cwd: &str) -> bool {
    cwd.starts_with('/')
        && !cwd.contains('\0')
        && !cwd.split('/').any(|part| part == "..")
        && !matches!(cwd, "/proc" | "/sys" | "/dev")
        && !cwd.starts_with("/proc/")
        && !cwd.starts_with("/sys/")
        && !cwd.starts_with("/dev/")
}

pub async fn run(cwd: &str, command: &str) -> Option<RunResult> {
    if !valid_cwd(cwd) || !valid_command(command) {
        return None;
    }

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER).arg(cwd);
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().ok()?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(command.as_bytes()).await;
    }

    let output = child.wait_with_output().await.ok()?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));

    let marker = "\n__PANEL_EXIT__:";
    let (body, exit_code) = match text.rfind(marker) {
        Some(index) => {
            let code: i32 = text[index + marker.len()..]
                .trim()
                .parse()
                .unwrap_or(-1);
            (text[..index].to_string(), code)
        }
        None => (text, -1),
    };

    let char_count = body.chars().count();
    let (output_text, truncated) = if char_count > MAX_OUTPUT_CHARS {
        (
            body.chars().skip(char_count - MAX_OUTPUT_CHARS).collect::<String>(),
            true,
        )
    } else {
        (body, false)
    };

    Some(RunResult {
        output: output_text,
        exit_code,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::{valid_command, valid_cwd};

    #[test]
    fn validates_terminal_inputs() {
        assert!(valid_command("ls -la"));
        assert!(!valid_command("   "));
        assert!(valid_cwd("/root"));
        assert!(valid_cwd("/home/user"));
        assert!(!valid_cwd("relative"));
        assert!(!valid_cwd("/proc/1"));
        assert!(!valid_cwd("/root/../etc"));
    }
}
