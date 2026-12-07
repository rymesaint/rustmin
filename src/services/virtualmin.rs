use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Domains {
    pub available: bool,
    pub names: Vec<String>,
}

static CACHE: Mutex<Option<(Instant, Domains)>> = Mutex::new(None);
const CACHE_TTL: Duration = Duration::from_secs(120);

pub fn invalidate_cache() {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = None;
    }
}

/// Reads the domain list from the Virtualmin CLI (cached for two minutes).
///
/// The panel is a reader by default: Webmin/Virtualmin stays the source of
/// truth. Write actions also go through Virtualmin (see virtual_servers).
pub async fn domains() -> Domains {
    if let Ok(cache) = CACHE.lock() {
        if let Some((at, domains)) = &*cache {
            if at.elapsed() < CACHE_TTL {
                return domains.clone();
            }
        }
    }

    let result = match tokio::process::Command::new("sudo")
        .args(["-n", "/usr/sbin/virtualmin", "list-domains", "--name-only"])
        .output()
        .await
    {
        Ok(output) if output.status.success() => Domains {
            available: true,
            names: String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect(),
        },
        _ => Domains {
            available: false,
            names: Vec::new(),
        },
    };

    if result.available {
        if let Ok(mut cache) = CACHE.lock() {
            *cache = Some((Instant::now(), result.clone()));
        }
    }

    result
}
