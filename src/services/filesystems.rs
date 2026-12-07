use serde::Serialize;
use tokio::process::Command;

#[derive(Serialize)]
pub struct Mount {
    pub filesystem: String,
    pub fstype: String,
    pub size: String,
    pub used: String,
    pub available: String,
    pub percent: String,
    pub mount: String,
    pub network: bool,
}

#[derive(Serialize)]
pub struct FstabEntry {
    pub spec: String,
    pub mount: String,
    pub fstype: String,
    pub options: String,
    pub mounted: bool,
}

pub async fn mounts() -> Vec<Mount> {
    let output = Command::new("df")
        .args([
            "-hT", "-x", "tmpfs", "-x", "devtmpfs", "-x", "squashfs", "-x", "overlay",
        ])
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 7 {
                return None;
            }

            let fstype = fields[1].to_string();

            Some(Mount {
                filesystem: fields[0].to_string(),
                fstype: fstype.clone(),
                size: fields[2].to_string(),
                used: fields[3].to_string(),
                available: fields[4].to_string(),
                percent: fields[5].to_string(),
                mount: fields[6..].join(" "),
                network: matches!(fstype.as_str(), "nfs" | "nfs4" | "cifs" | "smbfs"),
            })
        })
        .collect()
}

pub async fn fstab() -> Vec<FstabEntry> {
    let mounted: Vec<String> = mounts().await.into_iter().map(|m| m.mount).collect();

    std::fs::read_to_string("/etc/fstab")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 4 {
                return None;
            }

            Some(FstabEntry {
                spec: fields[0].to_string(),
                mount: fields[1].to_string(),
                fstype: fields[2].to_string(),
                options: fields[3].to_string(),
                mounted: mounted.iter().any(|m| m == fields[1]),
            })
        })
        .collect()
}

pub async fn mount(mountpoint: &str) -> bool {
    control("mount", mountpoint).await
}

pub async fn unmount(mountpoint: &str) -> bool {
    control("unmount", mountpoint).await
}

async fn control(action: &str, mountpoint: &str) -> bool {
    if mountpoint == "/" || !mountpoint.starts_with('/') {
        return false;
    }

    Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-mount")
        .args([action, mountpoint])
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}
