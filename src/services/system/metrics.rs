use std::sync::Mutex;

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

static LAST_CPU: Mutex<Option<(u64, u64)>> = Mutex::new(None);

fn cpu_percent(previous: (u64, u64), current: (u64, u64)) -> f64 {
    let total = current.1.saturating_sub(previous.1);
    let idle = current.0.saturating_sub(previous.0);

    if total == 0 {
        return 0.0;
    }

    round_one_decimal(100.0 * (total - idle) as f64 / total as f64)
}

/// Persentase CPU dari delta jiffies sejak panggilan sebelumnya, tanpa
/// sleep sampling. Panggilan pertama setelah proses start mengembalikan
/// 0.0 dan hanya menanamkan titik awal pengukuran.
pub async fn cpu_usage() -> f64 {
    let Some(current) = cpu_times() else {
        return 0.0;
    };

    let mut last = LAST_CPU.lock().unwrap_or_else(|err| err.into_inner());
    let previous = last.replace(current);

    match previous {
        Some(previous) => cpu_percent(previous, current),
        None => 0.0,
    }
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
    let output = tokio::process::Command::new("df").args(["-kP", "/"]).output().await;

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

#[cfg(test)]
mod tests {
    use super::cpu_percent;

    #[test]
    fn cpu_percent_uses_delta_between_samples() {
        // total +1000 jiffies, idle +750 -> 25% busy
        assert_eq!(cpu_percent((750, 1000), (1500, 2000)), 25.0);
        assert_eq!(cpu_percent((1000, 1000), (2000, 2000)), 0.0);
        assert_eq!(cpu_percent((0, 1000), (0, 2000)), 100.0);
        assert_eq!(cpu_percent((500, 1000), (500, 1000)), 0.0);
    }
}
