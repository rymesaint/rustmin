use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Serialize, Clone)]
pub struct LocalUser {
    pub username: String,
    pub uid: u32,
    pub gid: u32,
    pub group: String,
    pub gecos: String,
    pub home: String,
    pub shell: String,
}

#[derive(Serialize, Clone)]
pub struct LocalGroup {
    pub name: String,
    pub gid: u32,
    pub members: Vec<String>,
}

const HELPER: &str = "/usr/local/sbin/rustmin-accounts";
const NOLOGIN: &str = "/usr/sbin/nologin";

pub fn users() -> Vec<LocalUser> {
    let groups = groups();
    let group_name = |gid: u32| {
        groups
            .iter()
            .find(|group| group.gid == gid)
            .map(|group| group.name.clone())
            .unwrap_or_default()
    };

    std::fs::read_to_string("/etc/passwd")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.splitn(7, ':').collect();
            if fields.len() < 7 {
                return None;
            }

            let uid: u32 = fields[2].parse().ok()?;
            let gid: u32 = fields[3].parse().ok()?;

            Some(LocalUser {
                username: fields[0].to_string(),
                uid,
                gid,
                group: group_name(gid),
                gecos: fields[4].to_string(),
                home: fields[5].to_string(),
                shell: fields[6].to_string(),
            })
        })
        .collect()
}

pub fn groups() -> Vec<LocalGroup> {
    std::fs::read_to_string("/etc/group")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.splitn(4, ':').collect();
            if fields.len() < 4 {
                return None;
            }

            Some(LocalGroup {
                name: fields[0].to_string(),
                gid: fields[2].parse().ok()?,
                members: fields[3]
                    .split(',')
                    .map(str::trim)
                    .filter(|member| !member.is_empty())
                    .map(str::to_string)
                    .collect(),
            })
        })
        .collect()
}

pub fn shells() -> Vec<String> {
    let mut shells: Vec<String> = std::fs::read_to_string("/etc/shells")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('/'))
        .map(str::to_string)
        .collect();

    if !shells.iter().any(|shell| shell == NOLOGIN) {
        shells.push(NOLOGIN.to_string());
    }

    shells.sort();
    shells.dedup();
    shells
}

pub fn find_user(username: &str) -> Option<LocalUser> {
    users().into_iter().find(|user| user.username == username)
}

pub fn find_group(name: &str) -> Option<LocalGroup> {
    groups().into_iter().find(|group| group.name == name)
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

pub fn shell_allowed(shell: &str) -> bool {
    shells().iter().any(|allowed| allowed == shell)
}

pub async fn change_password(username: &str, password: &str) -> bool {
    let line = format!("{username}:{password}\n");
    run_helper(&["change-password", username], Some(&line)).await
}

/// Password sistem boleh diubah untuk user biasa dan root; akun sistem
/// lain (uid < 1000 selain root) dan `nobody` tidak boleh.
pub fn system_password_target_allowed(username: &str, uid: u32) -> bool {
    username != "nobody" && (uid >= 1000 || username == "root")
}

/// Root dan akun sendiri bersifat sensitif: wajib konfirmasi password
/// panel aktor sebelum password sistemnya diubah.
pub fn system_password_is_sensitive(username: &str, actor: &str) -> bool {
    username == "root" || username == actor
}

pub async fn create_user(username: &str, gecos: &str, shell: &str, create_home: bool, password: Option<&str>) -> bool {
    let homeflag = if create_home { "1" } else { "0" };
    let line = password
        .filter(|value| !value.is_empty())
        .map(|value| format!("{username}:{value}\n"));

    run_helper(&["create-user", username, gecos, shell, homeflag], line.as_deref()).await
}

pub async fn delete_user(username: &str, delete_home: bool) -> bool {
    let homeflag = if delete_home { "1" } else { "0" };
    run_helper(&["delete-user", username, homeflag], None).await
}

pub async fn create_group(name: &str) -> bool {
    run_helper(&["create-group", name], None).await
}

pub async fn delete_group(name: &str) -> bool {
    run_helper(&["delete-group", name], None).await
}

async fn run_helper(args: &[&str], stdin_data: Option<&str>) -> bool {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());

    let Ok(mut child) = cmd.spawn() else {
        return false;
    };

    if let Some(data) = stdin_data
        && let Some(mut stdin) = child.stdin.take()
    {
        let _ = stdin.write_all(data.as_bytes()).await;
    }

    child.wait().await.map(|status| status.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{system_password_is_sensitive, system_password_target_allowed};

    #[test]
    fn system_password_targets_include_root_but_not_other_system_accounts() {
        assert!(system_password_target_allowed("root", 0));
        assert!(system_password_target_allowed("adminuser", 1000));
        assert!(!system_password_target_allowed("daemon", 1));
        assert!(!system_password_target_allowed("nobody", 65534));
    }

    #[test]
    fn root_and_self_system_password_changes_are_sensitive() {
        assert!(system_password_is_sensitive("root", "adminuser"));
        assert!(system_password_is_sensitive("root", "root"));
        assert!(system_password_is_sensitive("adminuser", "adminuser"));
        assert!(!system_password_is_sensitive("adminuser", "admin"));
    }
}
