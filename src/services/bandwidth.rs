use std::time::Duration;

use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct InterfaceStat {
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_rate_kbps: f64,
    pub tx_rate_kbps: f64,
}

#[derive(Serialize)]
pub struct BandwidthSample {
    pub interfaces: Vec<InterfaceStat>,
    pub sampled_secs: u64,
}

fn read_counters() -> Vec<(String, u64, u64, u64, u64)> {
    let content = std::fs::read_to_string("/proc/net/dev").unwrap_or_default();
    let mut result = Vec::new();

    for line in content.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else {
            continue;
        };
        let fields: Vec<u64> = rest.split_whitespace().filter_map(|f| f.parse().ok()).collect();
        if fields.len() < 9 {
            continue;
        }
        result.push((
            name.trim().to_string(),
            fields[0],
            fields[1],
            fields[8],
            fields[9.min(fields.len() - 1)],
        ));
    }

    result
}

pub async fn sample() -> BandwidthSample {
    let first = read_counters();
    let started = std::time::Instant::now();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let second = read_counters();
    let elapsed = started.elapsed().as_secs_f64().max(0.001);

    let interfaces: Vec<InterfaceStat> = second
        .iter()
        .map(|(name, rx, rx_packets, tx, tx_packets)| {
            let prev = first.iter().find(|(n, _, _, _, _)| n == name);
            let rate = |now: u64, before: u64| -> f64 {
                ((now.saturating_sub(before)) as f64 / elapsed / 1024.0 * 10.0).round() / 10.0
            };
            let (prev_rx, prev_tx) = prev.map(|(_, r, _, t, _)| (*r, *t)).unwrap_or((*rx, *tx));

            InterfaceStat {
                name: name.clone(),
                rx_bytes: *rx,
                tx_bytes: *tx,
                rx_packets: *rx_packets,
                tx_packets: *tx_packets,
                rx_rate_kbps: rate(*rx, prev_rx),
                tx_rate_kbps: rate(*tx, prev_tx),
            }
        })
        .collect();

    BandwidthSample {
        interfaces,
        sampled_secs: elapsed as u64,
    }
}
