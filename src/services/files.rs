use std::path::PathBuf;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-files";
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Serialize, Clone)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub is_dir: bool,
    pub size: u64,
    pub mode: String,
    pub owner: String,
    pub modified: u64,
}

#[derive(Serialize)]
pub struct ReadResult {
    pub path: String,
    pub name: String,
    pub content: String,
    pub binary: bool,
    pub size: u64,
}

fn denied(path: &str, write: bool) -> bool {
    if !path.starts_with('/') || path.contains('\0') || path.len() > 4096 {
        return true;
    }

    if path.split('/').any(|part| part == "..") {
        return true;
    }

    if matches!(
        path,
        "/proc" | "/sys" | "/dev" | "/run" | "/etc/shadow" | "/etc/shadow-" | "/etc/gshadow" | "/etc/gshadow-"
    ) || path.starts_with("/proc/")
        || path.starts_with("/sys/")
        || path.starts_with("/dev/")
        || path.starts_with("/run/")
    {
        return true;
    }

    write && (path == "/boot" || path.starts_with("/boot/"))
}

pub fn read_allowed(path: &str) -> bool {
    !denied(path, false)
}

pub fn write_allowed(path: &str) -> bool {
    !denied(path, true) && path != "/"
}

pub fn join(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

pub fn parent_of(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    trimmed.rsplit_once('/').map(|(parent, _)| {
        if parent.is_empty() {
            "/".to_string()
        } else {
            parent.to_string()
        }
    })
}

pub fn base_name(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit_once('/')
        .map(|(_, name)| name.to_string())
        .unwrap_or_else(|| path.to_string())
}

pub fn sanitize_file_name(name: &str) -> Option<String> {
    let tail = name.rsplit(['/', '\\']).next()?.trim();
    if tail.is_empty() || tail == "." || tail == ".." || tail.len() > 255 || tail.contains('\0') {
        return None;
    }
    let cleaned: String = tail
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        None
    } else {
        Some(cleaned.to_string())
    }
}

pub fn valid_mode(mode: &str) -> bool {
    (mode.len() == 3 || mode.len() == 4) && mode.chars().all(|c| ('0'..='7').contains(&c))
}

pub fn valid_owner(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

pub fn valid_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= 2048
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub async fn list(path: &str) -> Result<Vec<Entry>, String> {
    if !read_allowed(path) {
        return Err("Path tidak diizinkan.".to_string());
    }

    let (ok, stdout, _) = run("list", &[path], None).await;
    if !ok {
        return Err("Direktori tidak dapat dibaca.".to_string());
    }

    let text = String::from_utf8_lossy(&stdout);
    let mut entries: Vec<Entry> = text
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 6 {
                return None;
            }
            let tail = &fields[fields.len() - 4..];
            let name = fields[1..fields.len() - 4].join("\t");

            Some(Entry {
                path: join(path, &name),
                name,
                kind: fields[0].to_string(),
                is_dir: fields[0] == "d",
                size: tail[0].parse().ok()?,
                mode: tail[1].to_string(),
                owner: tail[2].to_string(),
                modified: tail[3].parse::<f64>().ok().map(|v| v as u64).unwrap_or(0),
            })
        })
        .collect();

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

pub async fn read_text(path: &str) -> Result<ReadResult, String> {
    if !read_allowed(path) {
        return Err("Path tidak diizinkan.".to_string());
    }

    let (ok, stdout, _) = run("read", &[path], None).await;
    if !ok {
        return Err("File tidak dapat dibaca atau terlalu besar (maks 2 MB untuk editor teks).".to_string());
    }

    let binary = stdout.iter().take(8192).any(|b| *b == 0) || std::str::from_utf8(&stdout).is_err();
    let content = if binary {
        String::new()
    } else {
        String::from_utf8_lossy(&stdout).to_string()
    };

    Ok(ReadResult {
        path: path.to_string(),
        name: base_name(path),
        content,
        binary,
        size: stdout.len() as u64,
    })
}

pub async fn write_text(path: &str, content: &str) -> bool {
    write_allowed(path) && content.len() <= MAX_TEXT_BYTES && ok_stdin("write", &[path], content.as_bytes()).await
}

pub async fn mkdir(path: &str) -> bool {
    write_allowed(path) && ok("mkdir", &[path]).await
}

pub async fn create_file(path: &str) -> bool {
    write_allowed(path) && ok("create", &[path]).await
}

pub async fn rename(src: &str, dst: &str) -> bool {
    write_allowed(src) && write_allowed(dst) && src != dst && ok("rename", &[src, dst]).await
}

pub async fn copy(src: &str, dst: &str) -> bool {
    read_allowed(src) && write_allowed(dst) && ok("copy", &[src, dst]).await
}

pub async fn delete(path: &str) -> bool {
    write_allowed(path) && ok("delete", &[path]).await
}

pub async fn chmod(path: &str, mode: &str) -> bool {
    write_allowed(path) && valid_mode(mode) && ok("chmod", &[mode, path]).await
}

pub async fn chown(path: &str, owner: &str, group: &str) -> bool {
    write_allowed(path) && valid_owner(owner) && valid_owner(group) && ok("chown", &[owner, group, path]).await
}

pub async fn download_web(url: &str, dir: &str) -> Result<String, String> {
    if !valid_url(url) {
        return Err("URL tidak valid. Hanya http:// dan https:// yang diizinkan.".to_string());
    }
    if !write_allowed(dir) && dir != "/" {
        return Err("Direktori tujuan tidak valid.".to_string());
    }

    let (ok, stdout, _) = run("download-web", &[url, dir], None).await;
    if !ok {
        return Err("Unduhan gagal. Periksa URL dan koneksi server.".to_string());
    }

    Ok(String::from_utf8_lossy(&stdout).trim().to_string())
}

pub async fn install_upload(temp_path: &std::path::Path, dest: &str) -> bool {
    write_allowed(dest) && ok("install-upload", &[&temp_path.to_string_lossy(), dest]).await
}

pub async fn stage_download(path: &str) -> Result<PathBuf, String> {
    if !read_allowed(path) {
        return Err("Path tidak diizinkan.".to_string());
    }

    let (ok, stdout, _) = run("stage", &[path], None).await;
    if !ok {
        return Err("File tidak dapat disiapkan untuk diunduh.".to_string());
    }

    let staged = PathBuf::from(String::from_utf8_lossy(&stdout).trim());
    if staged.exists() {
        Ok(staged)
    } else {
        Err("File hasil tidak ditemukan.".to_string())
    }
}

async fn ok(cmd: &str, args: &[&str]) -> bool {
    run(cmd, args, None).await.0
}

async fn ok_stdin(cmd: &str, args: &[&str], stdin_data: &[u8]) -> bool {
    run(cmd, args, Some(stdin_data)).await.0
}

async fn run(cmd: &str, args: &[&str], stdin_data: Option<&[u8]>) -> (bool, Vec<u8>, Vec<u8>) {
    let mut cmd_line = Command::new("sudo");
    cmd_line.arg("-n").arg(HELPER).arg(cmd);
    cmd_line.args(args.iter().copied());
    let mut cmd = cmd_line;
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
    use super::{
        base_name, join, parent_of, read_allowed, sanitize_file_name, valid_mode, valid_owner, valid_url, write_allowed,
    };

    #[test]
    fn guards_sensitive_paths() {
        assert!(read_allowed("/etc/nginx/nginx.conf"));
        assert!(!read_allowed("/etc/shadow"));
        assert!(!read_allowed("/proc/1/mem"));
        assert!(!read_allowed(relative_path()));
        assert!(write_allowed("/home/user/site/index.html"));
        assert!(!write_allowed("/boot/vmlinuz"));
        assert!(!write_allowed("/"));
        assert!(!write_allowed("/etc/../etc/shadow"));
    }

    fn relative_path() -> &'static str {
        "etc/passwd"
    }

    #[test]
    fn builds_paths() {
        assert_eq!(join("/", "etc"), "/etc");
        assert_eq!(join("/home/", "x.txt"), "/home/x.txt");
        assert_eq!(parent_of("/home/user"), Some("/home".to_string()));
        assert_eq!(parent_of("/"), None);
        assert_eq!(base_name("/a/b/c.txt"), "c.txt");
    }

    #[test]
    fn validates_names_modes_and_urls() {
        assert_eq!(sanitize_file_name("../evil.sh"), Some("evil.sh".to_string()));
        assert_eq!(sanitize_file_name(""), None);
        assert_eq!(sanitize_file_name(".."), None);
        assert!(valid_mode("644"));
        assert!(valid_mode("0755"));
        assert!(!valid_mode("999"));
        assert!(!valid_mode("644;rm"));
        assert!(valid_owner("www-data"));
        assert!(!valid_owner("root:x"));
        assert!(valid_url("https://example.com/a.zip"));
        assert!(!valid_url("file:///etc/passwd"));
        assert!(!valid_url("ftp://example.com/a"));
        assert!(!valid_url("https://exa mple.com"));
    }
}
