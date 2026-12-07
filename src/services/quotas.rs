use serde::Serialize;
use tokio::process::Command;

#[derive(Serialize)]
pub struct QuotaRow {
    pub user: String,
    pub blocks_used_kb: u64,
    pub blocks_soft_kb: u64,
    pub blocks_hard_kb: u64,
    pub inodes_used: u64,
    pub inodes_soft: u64,
    pub inodes_hard: u64,
}

pub async fn report() -> Vec<QuotaRow> {
    let output = Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-quota")
        .arg("report")
        .output()
        .await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(parse_row)
        .collect()
}

fn parse_row(line: &str) -> Option<QuotaRow> {
    let fields: Vec<&str> = line.split_whitespace().collect();

    // user blocks-used blocks-soft blocks-hard [grace] inodes-used inodes-soft inodes-hard [grace]
    if fields.len() < 7 {
        return None;
    }

    let numbers: Option<Vec<u64>> = fields[1..]
        .iter()
        .take_while(|field| field.chars().all(|c| c.is_ascii_digit()))
        .map(|field| field.parse().ok())
        .collect();

    let numbers = numbers?;
    if numbers.len() < 6 {
        return None;
    }

    Some(QuotaRow {
        user: fields[0].to_string(),
        blocks_used_kb: numbers[0],
        blocks_soft_kb: numbers[1],
        blocks_hard_kb: numbers[2],
        inodes_used: numbers[numbers.len() - 3],
        inodes_soft: numbers[numbers.len() - 2],
        inodes_hard: numbers[numbers.len() - 1],
    })
}

pub async fn set(username: &str, soft_kb: u64, hard_kb: u64) -> bool {
    Command::new("sudo")
        .arg("-n")
        .arg("/usr/local/sbin/rustmin-quota")
        .args(["set", username, &soft_kb.to_string(), &hard_kb.to_string()])
        .status()
        .await
        .map(|status| status.success())
        .unwrap_or(false)
}
