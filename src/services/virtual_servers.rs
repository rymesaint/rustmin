use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-vservers";
const FILE_HELPER: &str = "/usr/local/sbin/rustmin-vsfiles";
pub const DIR: &str = "/opt/rustmin/vservers";

static INFO_CACHE: Mutex<Option<HashMap<String, (Instant, VsInfo)>>> = Mutex::new(None);
static FEATURES_CACHE: Mutex<Option<(Instant, Vec<FeatureDef>)>> = Mutex::new(None);
static AVAILABLE_SCRIPTS_CACHE: Mutex<Option<(Instant, Vec<AvailableScript>)>> = Mutex::new(None);
type CachedVersions = HashMap<String, (Instant, Vec<String>)>;

static PHP_VERSIONS_CACHE: Mutex<Option<CachedVersions>> = Mutex::new(None);

pub fn invalidate_info(domains: &[&str]) {
    if let Ok(mut cache) = INFO_CACHE.lock()
        && let Some(map) = cache.as_mut()
    {
        for domain in domains {
            map.remove(*domain);
        }
    }
}

pub const WATCHED_PHP_INI: [&str; 8] = [
    "memory_limit",
    "upload_max_filesize",
    "post_max_size",
    "max_execution_time",
    "max_input_time",
    "display_errors",
    "error_reporting",
    "date.timezone",
];

#[derive(Serialize, Clone, Default)]
pub struct VsInfo {
    pub domain: String,
    pub id: String,
    pub server_type: String,
    pub url: String,
    pub username: String,
    pub home: String,
    pub html_dir: String,
    pub created_on: String,
    pub ip_address: String,
    pub features: Vec<String>,
    pub php_mode: String,
    pub php_version: String,
    pub php_error_log: String,
    pub access_log: String,
    pub error_log: String,
    pub ssl_expiry: String,
    pub ssl_candidates: String,
    pub disabled: bool,
}

#[derive(Serialize, Clone)]
pub struct FeatureDef {
    pub code: String,
    pub description: String,
    pub enabled: String,
}

#[derive(Serialize, Clone)]
pub struct DnsRecord {
    pub name: String,
    pub record_type: String,
    pub value: String,
}

#[derive(Serialize, Clone)]
pub struct RedirectInfo {
    pub path: String,
    pub dest: String,
    pub raw: String,
}

#[derive(Serialize, Clone)]
pub struct ProxyInfo {
    pub path: String,
    pub url: String,
    pub raw: String,
}

#[derive(Serialize, Clone)]
pub struct InstalledScript {
    pub script_type: String,
    pub name: String,
    pub version: String,
    pub path: String,
    pub raw: String,
}

#[derive(Serialize, Clone)]
pub struct AvailableScript {
    pub script_type: String,
    pub name: String,
    pub description: String,
    pub versions: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct DiskUsage {
    pub updated: u64,
    pub home_bytes: Option<u64>,
    pub public_html_bytes: Option<u64>,
}

#[derive(Serialize, Clone, Default)]
pub struct SslInfo {
    pub cert_file: String,
    pub key_file: String,
    pub key_type: String,
    pub cn: String,
    pub issuer_cn: String,
    pub issuer_o: String,
    pub not_after: String,
    pub cert_type: String,
    pub alt_names: Vec<String>,
}

pub fn valid_cert_path(value: &str) -> bool {
    value.starts_with('/')
        && !value.contains("..")
        && value.len() <= 512
        && !value.contains('\n')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
}

pub fn valid_cert_field(value: &str, max: usize) -> bool {
    value.len() <= max
        && !value.contains('\n')
        && !value.contains('"')
        && !value.contains('\'')
        && !value.contains(';')
        && !value.contains('$')
        && !value.contains('`')
}

pub fn valid_domain(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.split('.').count() >= 2
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

pub fn valid_user(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

pub fn valid_feature(value: &str) -> bool {
    matches!(
        value,
        "unix"
            | "dir"
            | "webmin"
            | "web"
            | "dns"
            | "mail"
            | "mysql"
            | "postgres"
            | "logrotate"
            | "spam"
            | "ftp"
            | "ssl"
            | "virus"
            | "webalizer"
    )
}

pub fn valid_ip(value: &str) -> bool {
    value.parse::<std::net::Ipv4Addr>().is_ok()
}

pub fn valid_url(value: &str) -> bool {
    (value.starts_with("http://") || value.starts_with("https://"))
        && value.len() <= 1024
        && !value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, ';' | '|' | '&' | '$' | '`' | '"' | '\''))
}

pub fn valid_redirect_path(value: &str) -> bool {
    value.starts_with('/')
        && value.len() <= 512
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.' | '~'))
}

pub fn valid_dns_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && (value == "@"
            || value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '*')))
}

pub fn valid_record_type(value: &str) -> bool {
    matches!(
        value,
        "A" | "AAAA" | "CNAME" | "MX" | "TXT" | "NS" | "PTR" | "SRV" | "CAA"
    )
}

pub fn valid_record_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1024
        && !value.contains('\n')
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '@' | '/' | ' ' | '"' | '=' | '+')
        })
}

pub fn valid_php_directive(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn valid_php_value(value: &str) -> bool {
    value.len() <= 512
        && !value.contains('\n')
        && !value.contains('"')
        && !value.contains('\'')
        && !value.contains(';')
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '.' | '-' | '/' | ':' | ' ' | '&' | '|' | '~' | '(' | ')' | ',')
        })
}

pub fn valid_pem_pair(cert: &str, key: &str) -> bool {
    cert.contains("-----BEGIN CERTIFICATE-----")
        && key.contains("PRIVATE KEY-----")
        && cert.len() <= 64 * 1024
        && key.len() <= 64 * 1024
}

pub fn valid_script_type(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

fn parse_blocks(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut blocks: Vec<(String, Vec<(String, String)>)> = Vec::new();

    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(|c: char| c.is_whitespace()) {
            blocks.push((line.trim().to_string(), Vec::new()));
            continue;
        }
        if let Some((key, value)) = line.trim().split_once(':')
            && let Some(block) = blocks.last_mut()
        {
            block.1.push((key.trim().to_string(), value.trim().to_string()));
        }
    }

    blocks
}

fn block_value(fields: &[(String, String)], key: &str) -> String {
    fields
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.clone())
        .unwrap_or_default()
}

pub fn parse_info(text: &str) -> Option<VsInfo> {
    let blocks = parse_blocks(text);
    let (domain, fields) = blocks.into_iter().next()?;

    let disabled = fields.iter().any(|(key, value)| {
        (key.eq_ignore_ascii_case("Disabled") && matches!(value.to_lowercase().as_str(), "yes" | "true" | "1"))
            || (key.eq_ignore_ascii_case("Status") && value.to_lowercase().contains("disabled"))
    });

    Some(VsInfo {
        domain,
        id: block_value(&fields, "ID"),
        server_type: block_value(&fields, "Type"),
        url: block_value(&fields, "URL"),
        username: block_value(&fields, "Username"),
        home: block_value(&fields, "Home directory"),
        html_dir: block_value(&fields, "HTML directory"),
        created_on: block_value(&fields, "Created on"),
        ip_address: block_value(&fields, "IP address"),
        features: block_value(&fields, "Features")
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        php_mode: block_value(&fields, "PHP execution mode"),
        php_version: block_value(&fields, "PHP version"),
        php_error_log: block_value(&fields, "PHP error log"),
        access_log: block_value(&fields, "Access log"),
        error_log: block_value(&fields, "Error log"),
        ssl_expiry: block_value(&fields, "SSL cert expiry"),
        ssl_candidates: block_value(&fields, "SSL candidate hostnames"),
        disabled,
    })
}

pub async fn info(domain: &str) -> Option<VsInfo> {
    if !valid_domain(domain) {
        return None;
    }

    if let Ok(cache) = INFO_CACHE.lock()
        && let Some((at, info)) = cache.as_ref().and_then(|map| map.get(domain))
        && at.elapsed() < Duration::from_secs(45)
    {
        return Some(info.clone());
    }

    let (_, out) = run(&["list-domains", "--multiline", "--domain", domain], None).await;
    let info = parse_info(&out)?;

    if let Ok(mut cache) = INFO_CACHE.lock() {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(domain.to_string(), (Instant::now(), info.clone()));
    }

    Some(info)
}

pub async fn features() -> Vec<FeatureDef> {
    if let Ok(cache) = FEATURES_CACHE.lock()
        && let Some((at, features)) = &*cache
        && at.elapsed() < Duration::from_secs(300)
    {
        return features.clone();
    }

    let (_, out) = run(&["list-features"], None).await;
    let features: Vec<FeatureDef> = out
        .lines()
        .filter_map(|line| {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with("Code") || line.starts_with("---") {
                return None;
            }
            let code = line.split_whitespace().next()?;
            if !valid_feature(code)
                && code != "virtualmin-nginx"
                && code != "virtualmin-nginx-ssl"
                && code != "virtualmin-awstats"
            {
                return None;
            }
            let enabled = line.split_whitespace().last()?;
            let desc_start = line.find(code)? + code.len();
            let desc_end = line.rfind(enabled)?;
            let description = if desc_end > desc_start {
                line[desc_start..desc_end].trim().to_string()
            } else {
                String::new()
            };
            Some(FeatureDef {
                code: code.to_string(),
                description,
                enabled: enabled.to_string(),
            })
        })
        .collect();

    if !features.is_empty()
        && let Ok(mut cache) = FEATURES_CACHE.lock()
    {
        *cache = Some((Instant::now(), features.clone()));
    }

    features
}

pub async fn dns_records(domain: &str) -> Vec<DnsRecord> {
    if !valid_domain(domain) {
        return Vec::new();
    }
    let (_, out) = run(&["get-dns", "--multiline", "--domain", domain], None).await;
    parse_blocks(&out)
        .iter()
        .filter_map(|(name, fields)| {
            let record_type = block_value(fields, "Type");
            if record_type.is_empty() {
                return None;
            }
            let values: Vec<String> = fields
                .iter()
                .filter(|(key, _)| key.eq_ignore_ascii_case("Value"))
                .map(|(_, value)| value.clone())
                .collect();
            Some(DnsRecord {
                name: name.trim_end_matches('.').to_string(),
                record_type,
                value: values.join(" "),
            })
        })
        .collect()
}

pub async fn redirects(domain: &str) -> Vec<RedirectInfo> {
    if !valid_domain(domain) {
        return Vec::new();
    }
    let (_, out) = run(&["list-redirects", "--multiline", "--domain", domain], None).await;
    parse_blocks(&out)
        .iter()
        .map(|(path, fields)| {
            let dest = fields
                .iter()
                .find(|(key, _)| {
                    let key = key.to_lowercase();
                    key.contains("redirect") || key.contains("alias") || key == "to" || key.contains("destination")
                })
                .map(|(_, value)| value.clone())
                .unwrap_or_default();
            RedirectInfo {
                path: path.clone(),
                dest,
                raw: fields
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" · "),
            }
        })
        .collect()
}

pub async fn proxies(domain: &str) -> Vec<ProxyInfo> {
    if !valid_domain(domain) {
        return Vec::new();
    }
    let (_, out) = run(&["list-proxies", "--multiline", "--domain", domain], None).await;
    parse_blocks(&out)
        .iter()
        .map(|(path, fields)| ProxyInfo {
            path: path.clone(),
            url: block_value(fields, "URL"),
            raw: fields
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect::<Vec<_>>()
                .join(" · "),
        })
        .collect()
}

pub async fn installed_scripts(domain: &str) -> Vec<InstalledScript> {
    if !valid_domain(domain) {
        return Vec::new();
    }
    let (_, out) = run(&["list-scripts", "--multiline", "--domain", domain], None).await;
    parse_blocks(&out)
        .iter()
        .map(|(header, fields)| InstalledScript {
            script_type: header.clone(),
            name: block_value(fields, "Name"),
            version: block_value(fields, "Version"),
            path: block_value(fields, "Path"),
            raw: fields
                .iter()
                .map(|(k, v)| format!("{k}: {v}"))
                .collect::<Vec<_>>()
                .join(" · "),
        })
        .collect()
}

pub async fn available_scripts() -> Vec<AvailableScript> {
    if let Ok(cache) = AVAILABLE_SCRIPTS_CACHE.lock()
        && let Some((at, scripts)) = &*cache
        && at.elapsed() < Duration::from_secs(300)
    {
        return scripts.clone();
    }

    let (_, out) = run(&["list-available-scripts", "--multiline"], None).await;
    let scripts: Vec<AvailableScript> = parse_blocks(&out)
        .iter()
        .filter_map(|(header, fields)| {
            if !valid_script_type(header) {
                return None;
            }
            Some(AvailableScript {
                script_type: header.clone(),
                name: block_value(fields, "Name"),
                description: block_value(fields, "Description"),
                versions: block_value(fields, "Available versions")
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
            })
        })
        .collect();

    if !scripts.is_empty()
        && let Ok(mut cache) = AVAILABLE_SCRIPTS_CACHE.lock()
    {
        *cache = Some((Instant::now(), scripts.clone()));
    }

    scripts
}

pub async fn php_versions(domain: &str) -> Vec<String> {
    if let Ok(cache) = PHP_VERSIONS_CACHE.lock()
        && let Some((at, versions)) = cache.as_ref().and_then(|map| map.get(domain))
        && at.elapsed() < Duration::from_secs(300)
    {
        return versions.clone();
    }

    let mut args: Vec<&str> = vec!["list-php-versions", "--name-only"];
    if valid_domain(domain) {
        args.push("--domain");
        args.push(domain);
    }
    let (_, out) = run(&args, None).await;
    let versions: Vec<String> = out
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();

    if !versions.is_empty()
        && let Ok(mut cache) = PHP_VERSIONS_CACHE.lock()
    {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(domain.to_string(), (Instant::now(), versions.clone()));
    }

    versions
}

pub async fn php_ini_values(domain: &str) -> Vec<(String, String)> {
    if !valid_domain(domain) {
        return Vec::new();
    }
    let mut args: Vec<&str> = vec!["list-php-ini", "--domain", domain];
    for name in WATCHED_PHP_INI {
        args.push("--ini-name");
        args.push(name);
    }
    let (_, out) = run(&args, None).await;
    let blocks = parse_blocks(&out);
    match blocks.first() {
        Some((_, fields)) => fields.clone(),
        None => Vec::new(),
    }
}

pub async fn create_top(domain: &str, user: &str, password: &str, desc: &str, features: &[String], ip: &str) -> bool {
    if !valid_domain(domain) || !valid_user(user) || features.iter().any(|f| !valid_feature(f)) {
        return false;
    }
    if !ip.is_empty() && !valid_ip(ip) {
        return false;
    }
    if desc.len() > 255 || desc.contains('\n') {
        return false;
    }
    let mut args: Vec<String> = vec![
        "create-domain".into(),
        "--domain".into(),
        domain.into(),
        "--user".into(),
        user.into(),
    ];
    if !desc.trim().is_empty() {
        args.push("--desc".into());
        args.push(desc.trim().to_string());
    }
    if !ip.is_empty() {
        args.push("--ip".into());
        args.push(ip.to_string());
    }
    for feature in features {
        args.push(format!("--{feature}"));
    }
    start_background("create", &args, Some(password)).await
}

pub async fn create_subserver(parent: &str, domain: &str, features: &[String]) -> bool {
    if !valid_domain(parent) || !valid_domain(domain) || features.iter().any(|f| !valid_feature(f)) {
        return false;
    }
    let mut args: Vec<String> = vec![
        "create-domain".into(),
        "--parent".into(),
        parent.into(),
        "--domain".into(),
        domain.into(),
    ];
    for feature in features {
        args.push(format!("--{feature}"));
    }
    start_background("create", &args, None).await
}

pub async fn create_subdomain(parent: &str, domain: &str, features: &[String]) -> bool {
    if !valid_domain(parent)
        || !valid_domain(domain)
        || !domain.ends_with(parent)
        || domain == parent
        || features.iter().any(|f| !valid_feature(f))
    {
        return false;
    }
    let mut args: Vec<String> = vec![
        "create-domain".into(),
        "--subdom".into(),
        parent.into(),
        "--domain".into(),
        domain.into(),
    ];
    for feature in features {
        args.push(format!("--{feature}"));
    }
    start_background("create", &args, None).await
}

pub async fn create_alias(target: &str, domain: &str, mode: &str) -> bool {
    let flag = match mode {
        "mail" => "--alias-with-mail",
        "dns" => "--alias-with-dns",
        _ => "--alias",
    };
    if !valid_domain(target) || !valid_domain(domain) {
        return false;
    }
    let args: Vec<String> = vec![
        "create-domain".into(),
        flag.into(),
        target.into(),
        "--domain".into(),
        domain.into(),
    ];
    start_background("create", &args, None).await
}

pub async fn clone(domain: &str, new_domain: &str, new_user: &str, password: &str, ip: &str) -> bool {
    if !valid_domain(domain) || !valid_domain(new_domain) || !valid_user(new_user) {
        return false;
    }
    if !ip.is_empty() && !valid_ip(ip) {
        return false;
    }
    let mut args: Vec<String> = vec![
        "clone-domain".into(),
        "--domain".into(),
        domain.into(),
        "--newdomain".into(),
        new_domain.into(),
        "--newuser".into(),
        new_user.into(),
    ];
    if !ip.is_empty() {
        args.push("--ip".into());
        args.push(ip.to_string());
    }
    start_background("clone", &args, Some(password)).await
}

pub async fn rename(domain: &str, new_domain: &str) -> bool {
    valid_domain(domain)
        && valid_domain(new_domain)
        && ok(&["rename-domain", "--domain", domain, "--new-domain", new_domain]).await
}

pub async fn set_ip(domain: &str, ip: &str) -> bool {
    if !valid_domain(domain) {
        return false;
    }
    if ip == "default" {
        ok(&["modify-domain", "--domain", domain, "--default-ip"]).await
    } else if valid_ip(ip) {
        ok(&["modify-domain", "--domain", domain, "--ip", ip]).await
    } else {
        false
    }
}

pub async fn enable(domain: &str) -> bool {
    valid_domain(domain) && ok(&["enable-domain", "--domain", domain]).await
}

pub async fn disable(domain: &str) -> bool {
    valid_domain(domain) && ok(&["disable-domain", "--domain", domain]).await
}

pub async fn start_delete(domain: &str) -> bool {
    valid_domain(domain)
        && start_background(
            "delete",
            &["delete-domain".into(), "--domain".into(), domain.into()],
            None,
        )
        .await
}

pub async fn ssl_info(domain: &str) -> Option<SslInfo> {
    if !valid_domain(domain) {
        return None;
    }
    let (_, out) = run(&["get-ssl", "--domain", domain], None).await;
    if out.trim().is_empty() {
        return None;
    }

    let mut info = SslInfo::default();
    for line in out.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "cert" => info.cert_file = value.to_string(),
            "key" => info.key_file = value.to_string(),
            "type" if info.key_type.is_empty() => info.key_type = value.to_string(),
            "type" => info.cert_type = value.to_string(),
            "cn" => info.cn = value.to_string(),
            "issuer_cn" => info.issuer_cn = value.to_string(),
            "issuer_o" => info.issuer_o = value.to_string(),
            "notafter" => info.not_after = value.to_string(),
            "alt" => info.alt_names.push(value.to_string()),
            _ => {}
        }
    }

    if info.cn.is_empty() && info.cert_file.is_empty() {
        None
    } else {
        Some(info)
    }
}

pub fn valid_cert_only(cert: &str) -> bool {
    cert.contains("-----BEGIN CERTIFICATE-----") && cert.len() <= 64 * 1024 && !cert.is_empty()
}

pub async fn install_cert_newkey(domain: &str, cert: &str) -> bool {
    valid_domain(domain) && valid_cert_only(cert) && run(&["install-cert-newkey", domain], Some(cert)).await.0
}

pub async fn install_cert_path_newkey(domain: &str, cert_path: &str) -> bool {
    valid_domain(domain)
        && valid_cert_path(cert_path)
        && run(&["install-cert-path-newkey", domain, cert_path], None).await.0
}

pub async fn install_cert_paths(domain: &str, cert_path: &str, key_path: &str, chain_path: &str) -> bool {
    if !valid_domain(domain)
        || !valid_cert_path(cert_path)
        || !valid_cert_path(key_path)
        || (!chain_path.is_empty() && !valid_cert_path(chain_path))
    {
        return false;
    }
    let mut args: Vec<&str> = vec!["install-cert-paths", domain, cert_path, key_path];
    if !chain_path.is_empty() {
        args.push(chain_path);
    }
    run(&args, None).await.0
}

pub async fn remove_cert(domain: &str) -> bool {
    valid_domain(domain) && run(&["remove-cert", domain], None).await.0
}

pub struct CertFields {
    pub org: String,
    pub unit: String,
    pub country: String,
    pub state: String,
    pub locality: String,
    pub email: String,
    pub cn: String,
    pub sha2: bool,
    pub ec: bool,
}

pub async fn generate_cert(domain: &str, csr: bool, fields: &CertFields) -> bool {
    if !valid_domain(domain) {
        return false;
    }
    if !fields.country.is_empty()
        && !(fields.country.len() == 2 && fields.country.chars().all(|c| c.is_ascii_alphabetic()))
    {
        return false;
    }
    if !fields.cn.is_empty() && !valid_domain(&fields.cn.to_lowercase()) && fields.cn != domain {
        // CN boleh berupa wildcard/single-label juga; batasi karakter saja di sini.
        if fields.cn.len() > 253
            || !fields
                .cn
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '*'))
        {
            return false;
        }
    }
    for value in [&fields.org, &fields.unit, &fields.state, &fields.locality] {
        if !valid_cert_field(value, 128) {
            return false;
        }
    }
    if !fields.email.is_empty()
        && !(fields.email.contains('@') && fields.email.split('@').count() == 2 && valid_cert_field(&fields.email, 254))
    {
        return false;
    }

    let mut args: Vec<String> = vec![
        "generate-cert".into(),
        "--domain".into(),
        domain.into(),
        if csr { "--csr".into() } else { "--self".into() },
    ];
    for (flag, value) in [
        ("--o", &fields.org),
        ("--ou", &fields.unit),
        ("--c", &fields.country),
        ("--st", &fields.state),
        ("--l", &fields.locality),
        ("--email", &fields.email),
        ("--cn", &fields.cn),
    ] {
        if !value.trim().is_empty() {
            args.push(flag.into());
            args.push(value.trim().to_string());
        }
    }
    if fields.sha2 {
        args.push("--sha2".into());
    }
    if fields.ec {
        args.push("--ec".into());
    }
    ok(&args.iter().map(|arg| arg.as_str()).collect::<Vec<_>>()).await
}

pub async fn install_cert(domain: &str, cert: &str, key: &str, chain: &str) -> bool {
    if !valid_domain(domain) || !valid_pem_pair(cert, key) {
        return false;
    }
    let mut payload = format!("{cert}\n===KEY===\n{key}");
    if !chain.trim().is_empty() {
        payload.push_str(&format!("\n===CHAIN===\n{chain}"));
    }
    run(&["install-cert-file", domain], Some(&payload)).await.0
}

pub async fn self_signed(domain: &str) -> bool {
    valid_domain(domain) && ok(&["generate-cert", "--domain", domain, "--self"]).await
}

pub async fn start_letsencrypt(domain: &str, check_first: bool) -> bool {
    if !valid_domain(domain) {
        return false;
    }
    let mut args: Vec<String> = vec!["generate-letsencrypt-cert".into(), "--domain".into(), domain.into()];
    if check_first {
        args.push("--check-first".into());
    }
    start_background("letsencrypt", &args, None).await
}

pub async fn dns_add(domain: &str, name: &str, record_type: &str, value: &str, ttl: u32) -> bool {
    if !valid_domain(domain) || !valid_dns_name(name) || !valid_record_type(record_type) || !valid_record_value(value) {
        return false;
    }
    if !(60..=86_400).contains(&ttl) {
        return false;
    }
    let record = format!("{name} {record_type} {ttl} {value}");
    ok(&["modify-dns", "--domain", domain, "--add-record-with-ttl", &record]).await
}

pub async fn dns_remove(domain: &str, name: &str, record_type: &str, value: &str) -> bool {
    if !valid_domain(domain) || !valid_dns_name(name) || !valid_record_type(record_type) {
        return false;
    }
    let record = if value.trim().is_empty() {
        format!("{name} {record_type}")
    } else if valid_record_value(value) {
        format!("{name} {record_type} {value}")
    } else {
        return false;
    };
    ok(&["modify-dns", "--domain", domain, "--remove-record", &record]).await
}

pub async fn dns_option(domain: &str, option: &str, enabled: bool) -> bool {
    let flag = match (option, enabled) {
        ("spf", true) => "--spf",
        ("spf", false) => "--no-spf",
        ("dmarc", true) => "--dmarc",
        ("dmarc", false) => "--no-dmarc",
        _ => return false,
    };
    valid_domain(domain) && ok(&["modify-dns", "--domain", domain, flag]).await
}

pub async fn web_proxy(domain: &str, url: &str) -> bool {
    if !valid_domain(domain) {
        return false;
    }
    if url.is_empty() {
        ok(&["modify-web", "--domain", domain, "--no-proxy"]).await
    } else if valid_url(url) {
        ok(&["modify-web", "--domain", domain, "--proxy", url]).await
    } else {
        false
    }
}

pub async fn php_version(domain: &str, version: &str) -> bool {
    let valid =
        version.split('.').collect::<Vec<_>>().len() == 2 && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    valid_domain(domain) && valid && ok(&["modify-web", "--domain", domain, "--php-version", version]).await
}

pub async fn php_mode(domain: &str, mode: &str, fpm_mode: &str) -> bool {
    if !valid_domain(domain) || !matches!(mode, "none" | "mod_php" | "cgi" | "fcgid" | "fpm") {
        return false;
    }
    if mode == "fpm" {
        if !matches!(fpm_mode, "dynamic" | "static" | "ondemand") {
            return false;
        }
        ok(&[
            "modify-web",
            "--domain",
            domain,
            "--mode",
            mode,
            "--php-fpm-mode",
            fpm_mode,
        ])
        .await
    } else {
        ok(&["modify-web", "--domain", domain, "--mode", mode]).await
    }
}

pub async fn php_log(domain: &str, enabled: bool) -> bool {
    let flag = if enabled { "--default-php-log" } else { "--no-php-log" };
    valid_domain(domain) && ok(&["modify-web", "--domain", domain, flag]).await
}

pub async fn php_ini_set(domain: &str, directive: &str, value: &str) -> bool {
    valid_domain(domain) && valid_php_directive(directive) && (value.is_empty() || valid_php_value(value)) && {
        let mut args: Vec<&str> = vec!["modify-php-ini", "--domain", domain, "--ini-name", directive];
        let owned: String;
        if value.is_empty() {
            args.push("--no-ini-value");
            ok(&args).await
        } else {
            owned = value.to_string();
            args.push("--ini-value");
            args.push(&owned);
            ok(&args).await
        }
    }
}

pub async fn redirect_create(domain: &str, path: &str, dest: &str, exact: bool) -> bool {
    if !valid_domain(domain) || !valid_redirect_path(path) || !(valid_url(dest) || valid_redirect_path(dest)) {
        return false;
    }
    let mut args: Vec<&str> = vec![
        "create-redirect",
        "--domain",
        domain,
        "--path",
        path,
        "--redirect",
        dest,
        "--fix-wellknown",
    ];
    if exact {
        args.push("--exact");
    }
    ok(&args).await
}

pub async fn redirect_delete(domain: &str, path: &str) -> bool {
    valid_domain(domain)
        && valid_redirect_path(path)
        && ok(&["delete-redirect", "--domain", domain, "--path", path]).await
}

pub async fn proxy_create(domain: &str, path: &str, url: &str) -> bool {
    valid_domain(domain)
        && valid_redirect_path(path)
        && valid_url(url)
        && ok(&["create-proxy", "--domain", domain, "--path", path, "--url", url]).await
}

pub async fn proxy_delete(domain: &str, path: &str) -> bool {
    valid_domain(domain) && valid_redirect_path(path) && ok(&["delete-proxy", "--domain", domain, "--path", path]).await
}

pub async fn start_script(
    domain: &str,
    script_type: &str,
    path: &str,
    db_type: &str,
    db_name: &str,
    new_db: bool,
) -> bool {
    if !valid_domain(domain) || !valid_script_type(script_type) || !valid_redirect_path(path) {
        return false;
    }
    let mut args: Vec<String> = vec![
        "install-script".into(),
        "--domain".into(),
        domain.into(),
        "--type".into(),
        script_type.into(),
        "--version".into(),
        "latest".into(),
        "--path".into(),
        path.into(),
    ];
    if !db_name.trim().is_empty() {
        if !matches!(db_type, "mysql" | "postgres") {
            return false;
        }
        args.push("--db".into());
        args.push(db_type.into());
        args.push(db_name.trim().to_string());
        if new_db {
            args.push("--newdb".into());
        }
    }
    start_background("script", &args, None).await
}

pub async fn disk_cached(user: &str) -> Option<DiskUsage> {
    if !valid_user(user) {
        return None;
    }
    let (_, out) = run_files(&["disk-cached", user], None).await;
    let mut usage = DiskUsage {
        updated: 0,
        home_bytes: None,
        public_html_bytes: None,
    };
    let mut found = false;
    for line in out.lines() {
        let mut parts = line.split('\t');
        match (parts.next(), parts.next()) {
            (Some("updated"), Some(value)) => {
                usage.updated = value.parse().unwrap_or(0);
                found = true;
            }
            (Some("home"), Some(value)) => usage.home_bytes = value.parse().ok(),
            (Some("public_html"), Some(value)) => usage.public_html_bytes = value.parse().ok(),
            _ => {}
        }
    }
    found.then_some(usage)
}

pub async fn start_disk_calc(user: &str) -> bool {
    if !valid_user(user) {
        return false;
    }
    start_background_files("disk", &["disk-calc", user]).await
}

pub async fn tail_log(domain: &str, kind: &str) -> String {
    let Some(info) = info(domain).await else {
        return String::new();
    };
    let path = match kind {
        "access" => &info.access_log,
        "error" => &info.error_log,
        "php" => &info.php_error_log,
        _ => return String::new(),
    };
    if path.is_empty() {
        return String::new();
    }
    run_files(&["tail-log", path], None).await.1
}

pub async fn action_log(domain: &str) -> String {
    if !valid_domain(domain) {
        return String::new();
    }
    run_files(&["action-log", domain], None).await.1
}

pub async fn nginx_content(domain: &str) -> String {
    if !valid_domain(domain) {
        return String::new();
    }
    run_files(&["read-nginx", domain], None).await.1
}

pub fn nginx_path(domain: &str) -> String {
    format!("/etc/nginx/sites-available/{domain}.conf")
}

pub fn log_path(op: &str) -> Option<PathBuf> {
    match op {
        "create" | "clone" | "delete" | "script" | "letsencrypt" | "disk" => {
            Some(Path::new(DIR).join(format!("{op}.log")))
        }
        _ => None,
    }
}

pub fn pid_path(op: &str) -> Option<PathBuf> {
    log_path(op).map(|path| path.with_extension("pid"))
}

async fn start_background(op: &str, args: &[String], password: Option<&str>) -> bool {
    let Some(log_path) = log_path(op) else {
        return false;
    };
    let Some(dir) = log_path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let Ok(log) = std::fs::File::create(&log_path) else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let stdin_data = match password {
        Some(password) if !password.is_empty() => format!("{password}\n"),
        _ => String::new(),
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().map(|arg| arg.as_str()));
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(stdin_data.as_bytes()).await;
    }
    if let Some(pid_path) = pid_path(op) {
        let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
    }
    true
}

async fn start_background_files(op: &str, args: &[&str]) -> bool {
    let Some(log_path) = log_path(op) else {
        return false;
    };
    let Some(dir) = log_path.parent() else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let Ok(log) = std::fs::File::create(&log_path) else {
        return false;
    };
    let Ok(log_err) = log.try_clone() else {
        return false;
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(FILE_HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            if let Some(pid_path) = pid_path(op) {
                let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            }
            true
        }
        Err(_) => false,
    }
}

async fn ok(args: &[&str]) -> bool {
    run(args, None).await.0
}

async fn run(args: &[&str], stdin_data: Option<&str>) -> (bool, String) {
    exec(HELPER, args, stdin_data).await
}

async fn run_files(args: &[&str], stdin_data: Option<&str>) -> (bool, String) {
    exec(FILE_HELPER, args, stdin_data).await
}

async fn exec(helper: &str, args: &[&str], stdin_data: Option<&str>) -> (bool, String) {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(helper);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let Ok(mut child) = cmd.spawn() else {
        return (false, String::new());
    };
    if let Some(mut stdin) = child.stdin.take()
        && let Some(data) = stdin_data
    {
        let _ = stdin.write_all(data.as_bytes()).await;
    }

    match child.wait_with_output().await {
        Ok(output) => (
            output.status.success(),
            String::from_utf8_lossy(&output.stdout).to_string(),
        ),
        Err(_) => (false, String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        parse_info, valid_cert_path, valid_domain, valid_feature, valid_pem_pair, valid_php_directive,
        valid_record_value, valid_script_type, valid_url, valid_user,
    };

    #[test]
    fn validates_virtual_server_inputs() {
        assert!(valid_domain("app.example.co.id"));
        assert!(valid_domain("example.com"));
        assert!(!valid_domain("bad_domain"));
        assert!(!valid_domain("-bad.com"));
        assert!(!valid_domain("example"));
        assert!(valid_user("rumod"));
        assert!(!valid_user("root;x"));
        assert!(valid_feature("web"));
        assert!(!valid_feature("skip-warnings"));
        assert!(valid_url("https://example.com/app"));
        assert!(!valid_url("http://bad host"));
        assert!(valid_record_value("10 mail.example.com."));
        assert!(valid_php_directive("memory_limit"));
        assert!(!valid_php_directive("x;rm"));
        assert!(valid_script_type("wordpress"));
        assert!(valid_cert_path("/home/rumod/ssl/cert.pem"));
        assert!(!valid_cert_path("/home/rumod/../etc/shadow"));
        assert!(!valid_cert_path("relative/cert.pem"));
        assert!(valid_pem_pair(
            "-----BEGIN CERTIFICATE-----\nx\n-----END CERTIFICATE-----",
            "-----BEGIN PRIVATE KEY-----\nx\n-----END PRIVATE KEY-----"
        ));
    }

    #[test]
    fn parses_info_without_password_fields() {
        let sample = "example.com\n    ID: 123\n    Username: example\n    Hashed password: SECRET_HASH\n    Password for postgres: SECRET_PG\n    Features: unix web dns\n    PHP version: 8.4\n    Disabled: Yes\n";
        let info = parse_info(sample).expect("info parsed");
        assert_eq!(info.id, "123");
        assert_eq!(info.username, "example");
        assert_eq!(info.php_version, "8.4");
        assert!(info.disabled);
        assert_eq!(
            info.features,
            vec!["unix".to_string(), "web".to_string(), "dns".to_string()]
        );
        let serialized = serde_json::to_string(&info).expect("serializes");
        assert!(!serialized.contains("SECRET"));
    }
}
