use serde::Serialize;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-hardware";

#[derive(Serialize, Clone)]
pub struct DmiSection {
    pub name: String,
    pub content: String,
}

#[derive(Serialize, Clone)]
pub struct PciDevice {
    pub slot: String,
    pub class: String,
    pub device: String,
    pub driver: String,
}

#[derive(Serialize, Clone)]
pub struct UsbDevice {
    pub bus: String,
    pub device: String,
    pub id: String,
    pub name: String,
}

#[derive(Serialize, Clone)]
pub struct StorageDevice {
    pub name: String,
    pub path: String,
    pub device_type: String,
    pub size: String,
    pub model: String,
    pub serial: String,
    pub tran: String,
    pub fstype: String,
    pub mountpoint: String,
    pub children: Vec<StorageDevice>,
}

#[derive(Serialize, Clone)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
}

const DMI_TYPES: [(&str, &str); 6] = [
    ("system", "System"),
    ("baseboard", "Baseboard"),
    ("bios", "BIOS"),
    ("chassis", "Chassis"),
    ("processor", "Processor"),
    ("memory", "Memory"),
];

pub async fn dmidecode_sections() -> Vec<DmiSection> {
    let mut sections = Vec::new();
    for (kind, label) in DMI_TYPES {
        let content = run(&[kind]).await;
        sections.push(DmiSection {
            name: label.to_string(),
            content,
        });
    }
    sections
}

pub async fn pci_devices() -> Vec<PciDevice> {
    let output = Command::new("lspci").args(["-nnk"]).output().await;
    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };

    let mut devices: Vec<PciDevice> = Vec::new();
    for line in text.lines() {
        if line.starts_with('\t') || line.starts_with(' ') {
            let trimmed = line.trim();
            if let Some(driver) = trimmed.strip_prefix("Kernel driver in use:") {
                if let Some(device) = devices.last_mut() {
                    device.driver = driver.trim().to_string();
                }
            }
            continue;
        }
        let mut parts = line.splitn(2, ' ');
        let Some(slot) = parts.next() else {
            continue;
        };
        let desc = parts.next().unwrap_or_default().trim();
        let (class, device) = match desc.split_once(": ") {
            Some((class, device)) => (class.trim().to_string(), device.trim().to_string()),
            None => (String::new(), desc.to_string()),
        };
        devices.push(PciDevice {
            slot: slot.to_string(),
            class,
            device,
            driver: String::new(),
        });
    }

    devices
}

pub async fn usb_devices() -> Vec<UsbDevice> {
    let output = Command::new("lsusb").output().await;
    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };

    text.lines()
        .filter_map(|line| {
            // Bus 001 Device 002: ID 8087:0026 Intel Corp.
            let mut parts = line.splitn(6, ' ');
            let _bus_label = parts.next()?;
            let bus = parts.next()?;
            let _device_label = parts.next()?;
            let device_token = parts.next()?;
            let _id_label = parts.next()?;
            let rest = parts.next()?;
            let (id, name) = rest.split_once(' ').unwrap_or((rest, ""));
            Some(UsbDevice {
                bus: bus.to_string(),
                device: device_token.trim_end_matches(':').to_string(),
                id: id.to_string(),
                name: name.trim().to_string(),
            })
        })
        .collect()
}

pub async fn storage_devices() -> Vec<StorageDevice> {
    let output = Command::new("lsblk")
        .args([
            "-J",
            "-o",
            "NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,FSTYPE,MOUNTPOINTS",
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

    devices.iter().filter_map(parse_storage).collect()
}

fn parse_storage(value: &serde_json::Value) -> Option<StorageDevice> {
    let text = |key: &str| -> String {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    let mountpoint = value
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
        .unwrap_or_default();

    Some(StorageDevice {
        name: text("name"),
        path: text("path"),
        device_type: text("type"),
        size: text("size"),
        model: text("model").trim().to_string(),
        serial: text("serial").trim().to_string(),
        tran: text("tran"),
        fstype: text("fstype"),
        mountpoint,
        children: value
            .get("children")
            .and_then(|v| v.as_array())
            .map(|children| children.iter().filter_map(parse_storage).collect())
            .unwrap_or_default(),
    })
}

pub async fn disk_only() -> Vec<StorageDevice> {
    storage_devices()
        .await
        .into_iter()
        .filter(|device| device.device_type == "disk")
        .collect()
}

pub async fn processors() -> Vec<KeyValue> {
    let output = Command::new("lscpu").args(["-J"]).output().await;
    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };

    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
        if let Some(fields) = value.get("lscpu").and_then(|v| v.as_array()) {
            let entries: Vec<KeyValue> = fields
                .iter()
                .filter_map(|field| {
                    Some(KeyValue {
                        key: field.get("field")?.as_str()?.trim_end_matches(':').to_string(),
                        value: field.get("data")?.as_str().unwrap_or_default().to_string(),
                    })
                })
                .collect();
            if !entries.is_empty() {
                return entries;
            }
        }
    }

    // Fallback to plain lscpu output.
    let output = Command::new("lscpu").output().await;
    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => String::new(),
    };
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            Some(KeyValue {
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            })
        })
        .collect()
}

async fn run(args: &[&str]) -> String {
    let output = Command::new("sudo")
        .arg("-n")
        .arg(HELPER)
        .arg("dmidecode")
        .args(args.iter().copied())
        .output()
        .await;

    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).to_string(),
        _ => String::new(),
    }
}
