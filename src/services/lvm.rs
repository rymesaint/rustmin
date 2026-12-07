use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-lvm";

#[derive(Serialize, Clone)]
pub struct PhysicalVolume {
    pub name: String,
    pub vg: String,
    pub size: String,
    pub free: String,
    pub format: String,
}

#[derive(Serialize, Clone)]
pub struct VolumeGroup {
    pub name: String,
    pub size: String,
    pub free: String,
    pub pv_count: String,
    pub lv_count: String,
}

#[derive(Serialize, Clone)]
pub struct LogicalVolume {
    pub name: String,
    pub vg: String,
    pub path: String,
    pub size: String,
    pub attrs: String,
}

pub fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('.')
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '.' | '-'))
}

pub fn valid_device(value: &str) -> bool {
    value.starts_with("/dev/")
        && value.len() <= 256
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.' | '+'))
        && !value.contains("..")
}

pub fn parse_size_mb(value: &str) -> Option<u64> {
    let parsed: u64 = value.trim().parse().ok()?;
    (1..=16_777_216).contains(&parsed).then_some(parsed)
}

fn field(value: &serde_json::Value, key: &str) -> String {
    value.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string()
}

async fn report(kind: &str) -> Vec<serde_json::Value> {
    let (ok, stdout) = run(&[kind]).await;
    if !ok {
        return Vec::new();
    }
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&stdout) else {
        return Vec::new();
    };
    parsed
        .get("report")
        .and_then(|r| r.as_array())
        .and_then(|reports| reports.first())
        .and_then(|report| report.get(kind))
        .and_then(|items| items.as_array())
        .cloned()
        .unwrap_or_default()
}

pub async fn physical_volumes() -> Vec<PhysicalVolume> {
    report("pv")
        .await
        .iter()
        .map(|item| PhysicalVolume {
            name: field(item, "pv_name"),
            vg: field(item, "vg_name"),
            size: field(item, "pv_size"),
            free: field(item, "pv_free"),
            format: field(item, "pv_fmt"),
        })
        .collect()
}

pub async fn volume_groups() -> Vec<VolumeGroup> {
    report("vg")
        .await
        .iter()
        .map(|item| VolumeGroup {
            name: field(item, "vg_name"),
            size: field(item, "vg_size"),
            free: field(item, "vg_free"),
            pv_count: field(item, "pv_count"),
            lv_count: field(item, "lv_count"),
        })
        .collect()
}

pub async fn logical_volumes() -> Vec<LogicalVolume> {
    report("lv")
        .await
        .iter()
        .map(|item| LogicalVolume {
            name: field(item, "lv_name"),
            vg: field(item, "vg_name"),
            path: field(item, "lv_path"),
            size: field(item, "lv_size"),
            attrs: field(item, "lv_attr"),
        })
        .collect()
}

pub async fn pvcreate(devices: &[String]) -> bool {
    !devices.is_empty() && devices.len() <= 16 && devices.iter().all(|dev| valid_device(dev)) && okpv(devices).await
}

async fn okpv(devices: &[String]) -> bool {
    let mut args: Vec<&str> = vec!["pvcreate"];
    args.extend(devices.iter().map(|dev| dev.as_str()));
    ok(&args).await
}

pub async fn vgcreate(name: &str, devices: &[String]) -> bool {
    if !valid_name(name) || devices.is_empty() || devices.len() > 16 {
        return false;
    }
    if !devices.iter().all(|dev| valid_device(dev)) {
        return false;
    }
    let mut args: Vec<&str> = vec!["vgcreate", name];
    args.extend(devices.iter().map(|dev| dev.as_str()));
    ok(&args).await
}

pub async fn lvcreate_size(vg: &str, name: &str, size_mb: &str) -> bool {
    valid_name(vg)
        && valid_name(name)
        && parse_size_mb(size_mb).is_some()
        && ok(&["lvcreate-size", vg, name, size_mb.trim()]).await
}

pub async fn lvcreate_percent(vg: &str, name: &str, percent: &str) -> bool {
    let valid = percent.trim().parse::<u64>().is_ok_and(|n| (1..=100).contains(&n));
    valid_name(vg) && valid_name(name) && valid && ok(&["lvcreate-percent", vg, name, percent.trim()]).await
}

pub async fn lvremove(vg: &str, name: &str) -> bool {
    valid_name(vg) && valid_name(name) && ok(&["lvremove", vg, name]).await
}

pub async fn vgremove(vg: &str) -> bool {
    valid_name(vg) && ok(&["vgremove", vg]).await
}

pub async fn lvextend(vg: &str, name: &str, size_mb: &str) -> bool {
    valid_name(vg)
        && valid_name(name)
        && parse_size_mb(size_mb).is_some()
        && ok(&["lvextend", vg, name, size_mb.trim()]).await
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

#[cfg(test)]
mod tests {
    use super::{parse_size_mb, valid_device, valid_name};

    #[test]
    fn validates_lvm_inputs() {
        assert!(valid_name("vg0"));
        assert!(valid_name("data-1"));
        assert!(!valid_name("-bad"));
        assert!(!valid_name(".bad"));
        assert!(!valid_name("bad;rm"));
        assert!(valid_device("/dev/sdb1"));
        assert!(!valid_device("sdb1"));
        assert_eq!(parse_size_mb("1024"), Some(1024));
        assert_eq!(parse_size_mb("0"), None);
        assert_eq!(parse_size_mb("abc"), None);
    }
}
