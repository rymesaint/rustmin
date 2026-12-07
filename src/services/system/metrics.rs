use std::time::Duration;

use serde::Serialize;

use super::read;

#[derive(Serialize, Clone, Copy)]
pub struct Usage {
    pub used_mb: u64,
    pub total_mb: u64,
    pub percent: f64,
}

#[derive(Serialize)]
pub struct Metrics {
    pub cpu: f64,
    pub memory: Usage,
    pub swap: Usage,
    pub disk: Usage,
}

pub async fn metrics() -> Metrics {
    Metrics {
        cpu: cpu_usage().await,
        memory: memory(),
        swap: swap(),
        disk: disk_summary().await,
    }
}

pub async fn cpu_usage() -> f64 {
    let Some(first) = cpu_times() else {
        return 0.0;
    };

    tokio::time::sleep(Duration::from_millis(200)).await;

    let Some(second) = cpu_times() else {
        return 0.0;
    };

    let total = second.1.saturating_sub(first.1);
    let idle = second.0.saturating_sub(first.0);

    if total == 0 {
        return 0.0;
    }

    round_one_decimal(100.0 * (total - idle) as f64 / total as f64)
}

/// Total and idle jiffies from the aggregate `cpu` line of `/proc/stat`.
fn cpu_times() -> Option<(u64, u64)> {
    let stat = read("/proc/stat");
    let values: Vec<u64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .filter_map(|value| value.parse().ok())
        .take(8)
        .collect();

    if values.len() < 4 {
        return None;
    }

    let idle = values[3] + values.get(4).copied().unwrap_or(0);

    Some((idle, values.iter().sum()))
}

pub fn memory() -> Usage {
    usage_from_meminfo("MemTotal:", "MemAvailable:")
}

pub fn swap() -> Usage {
    usage_from_meminfo("SwapTotal:", "SwapFree:")
}

fn usage_from_meminfo(total_key: &str, free_key: &str) -> Usage {
    let info = read("/proc/meminfo");

    let value = |key: &str| {
        info.lines()
            .find(|line| line.starts_with(key))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0)
    };

    let total = value(total_key);
    let free = value(free_key);
    let used = total.saturating_sub(free);

    Usage {
        used_mb: used / 1024,
        total_mb: total / 1024,
        percent: if total == 0 {
            0.0
        } else {
            round_one_decimal(used as f64 * 100.0 / total as f64)
        },
    }
}

pub async fn disk_summary() -> Usage {
    let output = tokio::process::Command::new("df")
        .args(["-kP", "/"])
        .output()
        .await;

    let Ok(output) = output else {
        return empty_usage();
    };

    let text = String::from_utf8_lossy(&output.stdout);
    let Some(line) = text.lines().nth(1) else {
        return empty_usage();
    };

    let fields: Vec<&str> = line.split_whitespace().collect();
    let total_kb: u64 = fields.get(1).and_then(|value| value.parse().ok()).unwrap_or(0);
    let used_kb: u64 = fields.get(2).and_then(|value| value.parse().ok()).unwrap_or(0);

    Usage {
        used_mb: used_kb / 1024,
        total_mb: total_kb / 1024,
        percent: if total_kb == 0 {
            0.0
        } else {
            round_one_decimal(used_kb as f64 * 100.0 / total_kb as f64)
        },
    }
}

fn empty_usage() -> Usage {
    Usage {
        used_mb: 0,
        total_mb: 0,
        percent: 0.0,
    }
}

fn round_one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}
