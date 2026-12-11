use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-terminal";
const VS_HELPER: &str = "/usr/local/sbin/rustmin-vs-terminal";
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

pub fn valid_vs_cwd(home: &str, cwd: &str) -> bool {
    let home = home.trim_end_matches('/');
    home.len() > 6
        && home.starts_with("/home/")
        && !home.split('/').any(|part| part == "..")
        && !cwd.contains('\0')
        && !cwd.split('/').any(|part| part == "..")
        && (cwd == home || cwd.starts_with(&format!("{home}/")))
}

pub async fn run(cwd: &str, command: &str) -> Option<RunResult> {
    if !valid_cwd(cwd) || !valid_command(command) {
        return None;
    }

    run_helper(HELPER, &[cwd], command).await
}

const COMMANDS: &[&str] = &[
    "alias", "cd", "clear", "dirs", "echo", "export", "history", "jobs", "kill", "popd", "pushd", "pwd", "set",
    "source", "test", "unset", "wait",
];

fn split_word(word: &str) -> (&str, &str) {
    match word.rfind('/') {
        Some(index) => (&word[..=index], &word[index + 1..]),
        None => ("", word),
    }
}

fn normalize_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

fn resolve_completion_dir(home: &str, cwd: &str, dir_part: &str) -> String {
    if let Some(rest) = dir_part.strip_prefix("~/") {
        normalize_path(&format!("{home}/{rest}"))
    } else if dir_part.starts_with('/') {
        normalize_path(dir_part)
    } else {
        normalize_path(&format!("{cwd}/{dir_part}"))
    }
}

fn filter_candidates(entries: &[String], base: &str, strip_dir_slash: bool) -> Vec<String> {
    let mut candidates: Vec<String> = entries
        .iter()
        .filter_map(|entry| {
            let name = entry.strip_suffix('/').unwrap_or(entry);
            if name.is_empty() || !base.starts_with('.') && name.starts_with('.') {
                return None;
            }
            name.starts_with(base).then(|| {
                if strip_dir_slash {
                    name.to_string()
                } else {
                    entry.clone()
                }
            })
        })
        .collect();
    candidates.sort();
    candidates.dedup();
    candidates.truncate(100);
    candidates
}

enum CompletionMode<'a> {
    Root,
    User(&'a str, &'a str),
}

async fn complete_candidates(mode: CompletionMode<'_>, cwd: &str, word: &str, is_command: bool) -> Vec<String> {
    let (dir_part, base) = split_word(word);
    let home = match &mode {
        CompletionMode::Root => "/root",
        CompletionMode::User(_, home) => home.trim_end_matches('/'),
    };

    let run_ls = |exec_cwd: String, command: &'static str| {
        let mode = &mode;
        async move {
            match mode {
                CompletionMode::Root => run(&exec_cwd, command).await,
                CompletionMode::User(user, home) => run_as_user(user, home, &exec_cwd, command).await,
            }
        }
    };

    if is_command && !word.contains('/') {
        let cwd_allowed = match &mode {
            CompletionMode::Root => valid_cwd(cwd),
            CompletionMode::User(_, home) => valid_vs_cwd(home, cwd),
        };
        if !cwd_allowed {
            return Vec::new();
        }
        let result = run_ls(
            cwd.to_string(),
            "for d in ${PATH//:/ }; do ls -1Ap -- \"$d\" 2>/dev/null; done",
        )
        .await;
        let mut entries: Vec<String> = result
            .as_ref()
            .map(|result| result.output.lines().map(str::to_string).collect())
            .unwrap_or_default();
        entries.extend(COMMANDS.iter().map(|command| command.to_string()));
        return filter_candidates(&entries, base, true);
    }

    let resolved = resolve_completion_dir(home, cwd, dir_part);
    let allowed = match &mode {
        CompletionMode::Root => valid_cwd(&resolved),
        CompletionMode::User(_, home) => valid_vs_cwd(home, &resolved),
    };
    if !allowed {
        return Vec::new();
    }

    let Some(result) = run_ls(resolved, "ls -1Ap 2>/dev/null").await else {
        return Vec::new();
    };
    if result.exit_code != 0 {
        return Vec::new();
    }

    let entries: Vec<String> = result.output.lines().map(str::to_string).collect();
    filter_candidates(&entries, base, false)
}

pub async fn complete_root(cwd: &str, word: &str, is_command: bool) -> Vec<String> {
    complete_candidates(CompletionMode::Root, cwd, word, is_command).await
}

pub async fn complete_as_user(user: &str, home: &str, cwd: &str, word: &str, is_command: bool) -> Vec<String> {
    if !crate::services::accounts::valid_name(user) {
        return Vec::new();
    }
    complete_candidates(CompletionMode::User(user, home), cwd, word, is_command).await
}

pub async fn run_as_user(user: &str, home: &str, cwd: &str, command: &str) -> Option<RunResult> {
    if !crate::services::accounts::valid_name(user) || !valid_vs_cwd(home, cwd) || !valid_command(command) {
        return None;
    }

    run_helper(VS_HELPER, &[user, cwd], command).await
}

async fn run_helper(helper: &str, args: &[&str], command: &str) -> Option<RunResult> {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(helper).args(args.iter().copied());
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
            let code: i32 = text[index + marker.len()..].trim().parse().unwrap_or(-1);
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
    use super::{filter_candidates, resolve_completion_dir, split_word, valid_command, valid_cwd, valid_vs_cwd};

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

    #[test]
    fn validates_vs_cwd_is_confined_to_the_account_home() {
        assert!(valid_vs_cwd("/home/shop", "/home/shop"));
        assert!(valid_vs_cwd("/home/shop", "/home/shop/public_html"));
        assert!(valid_vs_cwd("/home/shop/", "/home/shop/logs"));
        assert!(!valid_vs_cwd("/home/shop", "/home/shop2"));
        assert!(!valid_vs_cwd("/home/shop", "/home/shop/../etc"));
        assert!(!valid_vs_cwd("/home/shop", "/etc"));
        assert!(!valid_vs_cwd("/root", "/root"));
        assert!(!valid_vs_cwd("/home", "/home"));
        assert!(!valid_vs_cwd("relative", "relative"));
    }

    #[test]
    fn completion_splits_and_resolves_words() {
        assert_eq!(split_word("pub"), ("", "pub"));
        assert_eq!(split_word("logs/2024/re"), ("logs/2024/", "re"));
        assert_eq!(split_word("/etc/hos"), ("/etc/", "hos"));
        assert_eq!(
            resolve_completion_dir("/root", "/root", "logs/2024/"),
            "/root/logs/2024"
        );
        assert_eq!(resolve_completion_dir("/root", "/root/a/b", "../"), "/root/a");
        assert_eq!(resolve_completion_dir("/root", "/root", "~/logs/"), "/root/logs");
        assert_eq!(resolve_completion_dir("/home/shop", "/home/shop", "/etc/"), "/etc");
        assert_eq!(resolve_completion_dir("/home/shop", "/home/shop", "../../etc/"), "/etc");
    }

    #[test]
    fn completion_filters_candidates() {
        let entries = vec![
            "public_html/".to_string(),
            "php.ini".to_string(),
            ".bashrc".to_string(),
            "private/".to_string(),
        ];
        assert_eq!(
            filter_candidates(&entries, "p", false),
            vec!["php.ini", "private/", "public_html/"]
        );
        assert_eq!(filter_candidates(&entries, ".b", false), vec![".bashrc"]);
        assert_eq!(filter_candidates(&entries, "pub", true), vec!["public_html"]);
        assert!(filter_candidates(&entries, "zzz", false).is_empty());
    }
}
