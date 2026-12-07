use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-partition";

#[derive(Serialize, Clone)]
pub struct Disk {
    pub name: String,
    pub path: String,
    pub size: String,
    pub model: String,
    pub serial: String,
    pub tran: String,
    pub partitions: Vec<Partition>,
}

#[derive(Serialize, Clone)]
pub struct Partition {
    pub name: String,
    pub path: String,
    pub number: u32,
    pub size: String,
    pub fstype: String,
    pub label: String,
    pub mountpoint: String,
}

pub fn valid_disk(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("/dev/") else {
        return false;
    };

    if let Some(remainder) = rest.strip_prefix("nvme") {
        return match remainder.split_once('n') {
            Some((controller, namespace)) => {
                !controller.is_empty()
                    && !namespace.is_empty()
                    && controller.chars().all(|c| c.is_ascii_digit())
                    && namespace.chars().all(|c| c.is_ascii_digit())
            }
            None => false,
        };
    }

    for prefix in ["sd", "vd", "hd"] {
        if let Some(letter) = rest.strip_prefix(prefix) {
            return letter.len() == 1 && letter.chars().all(|c| c.is_ascii_lowercase());
        }
    }

    if let Some(letter) = rest.strip_prefix("xvd") {
        return letter.len() == 1 && letter.chars().all(|c| c.is_ascii_lowercase());
    }

    false
}

pub fn valid_partition_dev(value: &str) -> bool {
    if !value.starts_with("/dev/") || value.contains("..") {
        return false;
    }
    let rest = &value[5..];
    // strip trailing partition number (with optional p for nvme)
    let digits: String = rest.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return false;
    }
    let base = &rest[..rest.len() - digits.len()];
    let base = base.strip_suffix('p').unwrap_or(base);
    valid_disk(&format!("/dev/{base}"))
}

pub fn valid_fstype(value: &str) -> bool {
    matches!(value, "none" | "ext4" | "xfs" | "vfat" | "swap")
}

pub fn valid_format_fstype(value: &str) -> bool {
    matches!(value, "ext4" | "xfs" | "vfat" | "swap")
}

pub fn valid_position(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let Some(num) = trimmed.strip_suffix('%') {
        num.parse::<u32>().is_ok_and(|n| n <= 100)
    } else {
        trimmed.parse::<u64>().is_ok()
    }
}

pub async fn disks() -> Vec<Disk> {
    let output = Command::new("lsblk")
        .args([
            "-J",
            "-o",
            "NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,FSTYPE,PARTLABEL,MOUNTPOINTS",
        ])
        .output()
        .await;

    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return Vec::new();
    };
    let Some(devices) = value.get("blockdevices").and_then(|v| v.as_array()) else {
        return Vec::new();
    };

    devices
        .iter()
        .filter(|dev| dev.get("type").and_then(|v| v.as_str()) == Some("disk"))
        .map(|dev| Disk {
            name: text_field(dev, "name"),
            path: text_field(dev, "path"),
            size: text_field(dev, "size"),
            model: text_field(dev, "model").trim().to_string(),
            serial: text_field(dev, "serial").trim().to_string(),
            tran: text_field(dev, "tran"),
            partitions: dev
                .get("children")
                .and_then(|v| v.as_array())
                .map(|children| {
                    children
                        .iter()
                        .map(|child| Partition {
                            number: partition_number(&text_field(child, "name")),
                            name: text_field(child, "name"),
                            path: text_field(child, "path"),
                            size: text_field(child, "size"),
                            fstype: text_field(child, "fstype"),
                            label: text_field(child, "partlabel"),
                            mountpoint: mountpoints(child),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect()
}

fn text_field(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string()
}

fn mountpoints(value: &serde_json::Value) -> String {
    value
        .get("mountpoints")
        .and_then(|v| v.as_array())
        .map(|points| {
            points
                .iter()
                .filter_map(|point| point.as_str())
                .filter(|point| !point.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

fn partition_number(name: &str) -> u32 {
    let digits: String = name.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    digits.chars().rev().collect::<String>().parse().unwrap_or(0)
}

pub async fn create_table(disk: &str, label: &str) -> bool {
    valid_disk(disk) && matches!(label, "gpt" | "msdos") && ok(&["table", disk, label]).await
}

pub async fn create_partition(disk: &str, fstype: &str, start: &str, end: &str) -> bool {
    valid_disk(disk)
        && valid_fstype(fstype)
        && valid_position(start)
        && valid_position(end)
        && ok(&["create", disk, fstype, start.trim(), end.trim()]).await
}

pub async fn delete_partition(disk: &str, number: u32) -> bool {
    valid_disk(disk) && number >= 1 && ok(&["delete", disk, &number.to_string()]).await
}

pub async fn format_partition(partition: &str, fstype: &str) -> bool {
    valid_partition_dev(partition)
        && valid_format_fstype(fstype)
        && ok(&["format", partition, fstype]).await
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

#[cfg(test)]
mod tests {
    use super::{valid_disk, valid_partition_dev, valid_position};

    #[test]
    fn validates_partition_inputs() {
        assert!(valid_disk("/dev/sda"));
        assert!(valid_disk("/dev/nvme0n1"));
        assert!(!valid_disk("/dev/sda1"));
        assert!(!valid_disk("sda"));
        assert!(valid_partition_dev("/dev/sda1"));
        assert!(valid_partition_dev("/dev/nvme0n1p2"));
        assert!(!valid_partition_dev("/dev/sda"));
        assert!(valid_position("0%"));
        assert!(valid_position("100%"));
        assert!(valid_position("2048"));
        assert!(!valid_position("101%"));
        assert!(!valid_position("1GB;rm"));
    }
}
