use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-mysql";

pub const PRIVILEGES: [&str; 16] = [
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "CREATE",
    "DROP",
    "INDEX",
    "ALTER",
    "REFERENCES",
    "CREATE VIEW",
    "SHOW VIEW",
    "TRIGGER",
    "EVENT",
    "EXECUTE",
    "CREATE ROUTINE",
    "ALTER ROUTINE",
];

pub const SYSTEM_DATABASES: [&str; 4] = ["mysql", "sys", "information_schema", "performance_schema"];

const CACHE_TTL: Duration = Duration::from_secs(60);
static DATABASES_CACHE: Mutex<Option<(Instant, Vec<DatabaseInfo>)>> = Mutex::new(None);
type CachedTables = HashMap<String, (Instant, Vec<TableInfo>)>;

static TABLES_CACHE: Mutex<Option<CachedTables>> = Mutex::new(None);

pub fn invalidate_cache() {
    if let Ok(mut cache) = DATABASES_CACHE.lock() {
        *cache = None;
    }
    if let Ok(mut cache) = TABLES_CACHE.lock()
        && let Some(map) = cache.as_mut()
    {
        map.clear();
    }
}

#[derive(Serialize, Clone)]
pub struct DatabaseInfo {
    pub name: String,
    pub tables: u64,
    pub views: u64,
    pub indexes: u64,
    pub size_mb: f64,
}

#[derive(Serialize, Clone)]
pub struct TableInfo {
    pub name: String,
    pub table_type: String,
    pub engine: String,
    pub size_mb: f64,
    pub rows: u64,
    pub collation: String,
    pub indexes: u64,
}

#[derive(Serialize)]
pub struct ColumnInfo {
    pub name: String,
    pub column_type: String,
    pub nullable: String,
    pub key: String,
    pub default: String,
    pub extra: String,
}

#[derive(Serialize)]
pub struct DbUser {
    pub user: String,
    pub host: String,
    pub plugin: String,
}

#[derive(Serialize)]
pub struct BinlogInfo {
    pub enabled: bool,
    pub format: String,
    pub expire_days: String,
    pub max_size: String,
    pub files: Vec<BinlogFile>,
}

#[derive(Serialize)]
pub struct BinlogFile {
    pub name: String,
    pub size: u64,
}

#[derive(Serialize)]
pub struct ConnectionInfo {
    pub hostname: String,
    pub port: String,
    pub socket: String,
    pub bind_address: String,
    pub version: String,
    pub threads_connected: String,
    pub max_used_connections: String,
    pub uptime_seconds: String,
    pub total_connections: String,
    pub processes: Vec<ProcessInfo>,
}

#[derive(Serialize)]
pub struct ProcessInfo {
    pub id: String,
    pub user: String,
    pub host: String,
    pub db: String,
    pub command: String,
    pub time: String,
    pub state: String,
    pub info: String,
}

#[derive(Serialize)]
pub struct SslInfo {
    pub have_ssl: String,
    pub ca: String,
    pub cert: String,
    pub key: String,
    pub cipher: String,
    pub tls_version: String,
    pub cert_expiry: String,
}

pub async fn ping() -> String {
    let output = run(&["ping"], None).await;
    output
        .map(|(status, stdout, stderr)| {
            if status {
                stdout.trim().lines().next().unwrap_or("alive").to_string()
            } else {
                format!("gagal: {}", stderr.trim())
            }
        })
        .unwrap_or_else(|| "tidak dapat menghubungi server".to_string())
}

pub async fn databases() -> Vec<DatabaseInfo> {
    if let Ok(cache) = DATABASES_CACHE.lock()
        && let Some((at, value)) = cache.as_ref()
        && at.elapsed() < CACHE_TTL
    {
        return value.clone();
    }

    let databases: Vec<DatabaseInfo> = lines(&["dbs"])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 5 {
                return None;
            }
            Some(DatabaseInfo {
                name: f[0].to_string(),
                tables: f[1].parse().unwrap_or(0),
                views: f[2].parse().unwrap_or(0),
                indexes: f[3].parse().unwrap_or(0),
                size_mb: f[4].parse().unwrap_or(0.0),
            })
        })
        .collect();

    if let Ok(mut cache) = DATABASES_CACHE.lock() {
        *cache = Some((Instant::now(), databases.clone()));
    }

    databases
}

pub async fn tables(db: &str) -> Vec<TableInfo> {
    if !valid_ident(db) {
        return Vec::new();
    }

    if let Ok(cache) = TABLES_CACHE.lock()
        && let Some(map) = cache.as_ref()
        && let Some((at, value)) = map.get(db)
        && at.elapsed() < CACHE_TTL
    {
        return value.clone();
    }

    let tables: Vec<TableInfo> = lines(&["tables", db])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 7 {
                return None;
            }
            Some(TableInfo {
                name: f[0].to_string(),
                table_type: f[1].to_string(),
                engine: f[2].to_string(),
                size_mb: f[3].parse().unwrap_or(0.0),
                rows: f[4].parse().unwrap_or(0),
                collation: f[5].to_string(),
                indexes: f[6].parse().unwrap_or(0),
            })
        })
        .collect();

    if let Ok(mut cache) = TABLES_CACHE.lock() {
        let map = cache.get_or_insert_with(HashMap::new);
        map.insert(db.to_string(), (Instant::now(), tables.clone()));
    }

    tables
}

pub async fn columns(db: &str, table: &str) -> Vec<ColumnInfo> {
    if !valid_ident(db) || !valid_ident(table) {
        return Vec::new();
    }

    lines(&["columns", db, table])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 6 {
                return None;
            }
            Some(ColumnInfo {
                name: f[0].to_string(),
                column_type: f[1].to_string(),
                nullable: f[2].to_string(),
                key: f[3].to_string(),
                default: f[4].to_string(),
                extra: f[5].to_string(),
            })
        })
        .collect()
}

pub async fn primary_key(db: &str, table: &str) -> Vec<String> {
    if !valid_ident(db) || !valid_ident(table) {
        return Vec::new();
    }

    lines(&["pk", db, table]).await
}

pub async fn rows(db: &str, table: &str, offset: u32) -> Vec<Vec<Option<String>>> {
    if !valid_ident(db) || !valid_ident(table) {
        return Vec::new();
    }

    lines(&["rows", db, table, "100", &offset.to_string()])
        .await
        .into_iter()
        .map(|line| line.split('\t').map(decode_cell).collect())
        .collect()
}

fn decode_cell(field: &str) -> Option<String> {
    if field == "NULL" {
        return None;
    }

    let Some(hex) = field.strip_prefix("H:") else {
        return Some(field.to_string());
    };

    let padded;

    let hex = if hex.len() % 2 == 1 {
        padded = format!("0{hex}");
        &padded
    } else {
        hex
    };

    let bytes = hex
        .as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect::<Vec<u8>>();

    Some(String::from_utf8_lossy(&bytes).to_string())
}

pub fn hex_encode(value: &str) -> String {
    value.bytes().map(|b| format!("{b:02x}")).collect()
}

pub async fn update_cell(db: &str, table: &str, column: &str, pk_column: &str, pk_value: &str, value: &str) -> bool {
    if !valid_ident(db) || !valid_ident(table) || !valid_ident(column) || !valid_ident(pk_column) {
        return false;
    }

    ok(&[
        "update-cell",
        db,
        table,
        column,
        pk_column,
        &hex_encode(pk_value),
        &hex_encode(value),
    ])
    .await
}

pub async fn delete_row(db: &str, table: &str, pk_column: &str, pk_value: &str) -> bool {
    if !valid_ident(db) || !valid_ident(table) || !valid_ident(pk_column) {
        return false;
    }

    ok(&["delete-row", db, table, pk_column, &hex_encode(pk_value)]).await
}

pub async fn create_database(name: &str, charset: &str, collation: &str) -> bool {
    let ok = valid_ident(name) && ok(&["create-db", name, charset, collation]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn alter_database(name: &str, charset: &str, collation: &str) -> bool {
    let ok = valid_ident(name) && ok(&["alter-db", name, charset, collation]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn drop_database(name: &str) -> bool {
    let ok = valid_ident(name) && !SYSTEM_DATABASES.contains(&name) && ok(&["drop-db", name]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn users() -> Vec<DbUser> {
    lines(&["users"])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 {
                return None;
            }
            Some(DbUser {
                user: f[0].to_string(),
                host: f[1].to_string(),
                plugin: f[2].to_string(),
            })
        })
        .collect()
}

pub async fn grants(user: &str, host: &str) -> Vec<String> {
    if !valid_user(user) || !valid_host(host) {
        return Vec::new();
    }

    lines(&["grants", user, host]).await
}

pub async fn create_user(user: &str, host: &str, password: &str, privileges: &str) -> bool {
    if !valid_user(user) || !valid_host(host) {
        return false;
    }

    let stdin = format!("{password}\n");
    ok_with_stdin(&["create-user", user, host, privileges], &stdin).await
}

pub async fn drop_user(user: &str, host: &str) -> bool {
    if !valid_user(user) || !valid_host(host) {
        return false;
    }

    if (user == "root" && host == "localhost") || user == "debian-sys-maint" {
        return false;
    }

    ok(&["drop-user", user, host]).await
}

#[allow(clippy::too_many_arguments)]
pub async fn grant(
    user: &str,
    host: &str,
    scope: &str,
    db: &str,
    table: &str,
    columns: &str,
    privileges: &str,
    grant_option: bool,
    revoke: bool,
) -> bool {
    if !valid_user(user) || !valid_host(host) {
        return false;
    }

    let verb = if revoke { "revoke" } else { "grant" };
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.arg(verb);
    cmd.args([user, host, scope, db, table, columns, privileges]);
    if !revoke {
        cmd.arg(if grant_option { "1" } else { "0" });
    }

    cmd.status().await.map(|s| s.success()).unwrap_or(false)
}

pub async fn binlog() -> BinlogInfo {
    let raw = lines(&["binlog"]).await;
    let mut info = BinlogInfo {
        enabled: false,
        format: String::new(),
        expire_days: String::new(),
        max_size: String::new(),
        files: Vec::new(),
    };
    let mut in_files = false;

    for line in raw {
        if line.trim() == "--FILES--" {
            in_files = true;
            continue;
        }

        if in_files {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 2 {
                info.files.push(BinlogFile {
                    name: f[0].to_string(),
                    size: f[1].parse().unwrap_or(0),
                });
            }
            continue;
        }

        let mut parts = line.splitn(2, '\t');
        match (parts.next(), parts.next()) {
            (Some("log_bin"), Some(v)) => info.enabled = v == "ON",
            (Some("binlog_format"), Some(v)) => info.format = v.to_string(),
            (Some("expire_logs_days"), Some(v)) => info.expire_days = v.to_string(),
            (Some("max_binlog_size"), Some(v)) => info.max_size = v.to_string(),
            _ => {}
        }
    }

    info
}

pub async fn connection() -> ConnectionInfo {
    let raw = lines(&["connection"]).await;
    let mut info = ConnectionInfo {
        hostname: String::new(),
        port: String::new(),
        socket: String::new(),
        bind_address: String::new(),
        version: String::new(),
        threads_connected: String::new(),
        max_used_connections: String::new(),
        uptime_seconds: String::new(),
        total_connections: String::new(),
        processes: Vec::new(),
    };
    let mut section = 0;

    for line in raw {
        if line.trim() == "--PROCESSLIST--" {
            section = 1;
            continue;
        }

        if section == 1 {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 8 {
                info.processes.push(ProcessInfo {
                    id: f[0].to_string(),
                    user: f[1].to_string(),
                    host: f[2].to_string(),
                    db: f[3].to_string(),
                    command: f[4].to_string(),
                    time: f[5].to_string(),
                    state: f[6].to_string(),
                    info: f[7].to_string(),
                });
            }
            continue;
        }

        let f: Vec<&str> = line.split('\t').collect();
        if f.len() == 5 && !f[0].is_empty() && f[0].chars().next().is_some_and(|c| c.is_alphabetic()) {
            info.hostname = f[0].to_string();
            info.port = f[1].to_string();
            info.socket = f[2].to_string();
            info.bind_address = f[3].to_string();
            info.version = f[4].to_string();
        } else if f.len() >= 2 {
            match f[0] {
                "Threads_connected" => info.threads_connected = f[1].to_string(),
                "Max_used_connections" => info.max_used_connections = f[1].to_string(),
                "Uptime" => info.uptime_seconds = f[1].to_string(),
                "Connections" => info.total_connections = f[1].to_string(),
                _ => {}
            }
        }
    }

    info
}

pub async fn ssl() -> SslInfo {
    let mut info = SslInfo {
        have_ssl: String::new(),
        ca: String::new(),
        cert: String::new(),
        key: String::new(),
        cipher: String::new(),
        tls_version: String::new(),
        cert_expiry: String::new(),
    };

    for line in lines(&["ssl"]).await {
        let mut parts = line.splitn(2, '\t');
        match (parts.next(), parts.next()) {
            (Some("have_ssl"), Some(v)) => info.have_ssl = v.to_string(),
            (Some("ssl_ca"), Some(v)) => info.ca = v.to_string(),
            (Some("ssl_cert"), Some(v)) => info.cert = v.to_string(),
            (Some("ssl_key"), Some(v)) => info.key = v.to_string(),
            (Some("ssl_cipher"), Some(v)) => info.cipher = v.to_string(),
            (Some("tls_version"), Some(v)) => info.tls_version = v.to_string(),
            _ => {}
        }
    }

    if !info.cert.is_empty()
        && std::path::Path::new(&info.cert).exists()
        && let Ok(output) = Command::new("openssl")
            .args(["x509", "-noout", "-enddate", "-in", &info.cert])
            .output()
            .await
    {
        info.cert_expiry = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches("notAfter=")
            .trim()
            .to_string();
    }

    info
}

pub async fn change_admin_password(password: &str) -> bool {
    let stdin = format!("{password}\n");
    ok_with_stdin(&["admin-password"], &stdin).await
}

pub fn valid_ident(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
}

pub fn valid_user(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$' | '-'))
}

pub fn valid_host(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 255
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | ':' | '-'))
}

async fn lines(args: &[&str]) -> Vec<String> {
    match run(args, None).await {
        Some((_, stdout, _)) => stdout.lines().map(str::to_string).collect(),
        None => Vec::new(),
    }
}

async fn ok(args: &[&str]) -> bool {
    run(args, None).await.map(|(status, _, _)| status).unwrap_or(false)
}

async fn ok_with_stdin(args: &[&str], stdin_data: &str) -> bool {
    run(args, Some(stdin_data))
        .await
        .map(|(status, _, _)| status)
        .unwrap_or(false)
}

async fn run(args: &[&str], stdin_data: Option<&str>) -> Option<(bool, String, String)> {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(args.iter().copied());
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().ok()?;

    if let Some(mut stdin) = child.stdin.take()
        && let Some(data) = stdin_data
    {
        let _ = stdin.write_all(data.as_bytes()).await;
    }

    let output = child.wait_with_output().await.ok()?;

    Some((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::decode_cell;

    #[test]
    fn decodes_hex_cells() {
        assert_eq!(decode_cell("NULL"), None);
        assert_eq!(decode_cell("H:32").as_deref(), Some("2"));
        assert_eq!(decode_cell("H:48656c6c6f").as_deref(), Some("Hello"));
        assert_eq!(decode_cell("plain").as_deref(), Some("plain"));
    }

    #[test]
    fn odd_length_hex_does_not_panic() {
        // MySQL HEX() of a numeric argument can have an odd number of digits.
        assert!(decode_cell("H:2").is_some());
        assert!(decode_cell("H:").is_some());
    }
}

pub const DUMP_DIR: &str = "/opt/rustmin/db-backups";
const DUMP_PREFIX: &str = "mysql-";

#[derive(Serialize)]
pub struct DumpInfo {
    pub name: String,
    pub size: u64,
    pub modified: u64,
    pub has_log: bool,
}

pub fn valid_dump_name(name: &str) -> bool {
    name.starts_with(DUMP_PREFIX)
        && name.ends_with(".sql.gz")
        && !name.contains("..")
        && !name.contains('/')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn list_dumps() -> Vec<DumpInfo> {
    let Ok(entries) = std::fs::read_dir(DUMP_DIR) else {
        return Vec::new();
    };

    let mut dumps: Vec<DumpInfo> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();

            if !valid_dump_name(&name) {
                return None;
            }

            let metadata = entry.metadata().ok()?;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);

            Some(DumpInfo {
                has_log: std::path::Path::new(DUMP_DIR).join(format!("{name}.log")).exists(),
                name,
                size: metadata.len(),
                modified,
            })
        })
        .collect();

    dumps.sort_by_key(|item| std::cmp::Reverse(item.modified));
    dumps
}

pub fn dump_path(name: &str) -> Option<std::path::PathBuf> {
    valid_dump_name(name).then(|| std::path::Path::new(DUMP_DIR).join(name))
}

pub async fn start_dump(db: &str) -> Option<String> {
    if !valid_ident(db) {
        return None;
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = format!("{DUMP_PREFIX}{db}-{stamp}.sql.gz");

    if std::fs::create_dir_all(DUMP_DIR).is_err() {
        return None;
    }

    let log_path = std::path::Path::new(DUMP_DIR).join(format!("{name}.log"));
    let Ok(log) = std::fs::File::create(&log_path) else {
        return None;
    };
    let Ok(log_err) = log.try_clone() else {
        return None;
    };

    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    cmd.args(["dump", db, &name]);
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::from(log));
    cmd.stderr(std::process::Stdio::from(log_err));

    match cmd.spawn() {
        Ok(child) => {
            let pid_path = std::path::Path::new(DUMP_DIR).join(format!("{name}.pid"));
            let _ = std::fs::write(&pid_path, child.id().map(|id| id.to_string()).unwrap_or_default());
            Some(name)
        }
        Err(_) => None,
    }
}

pub fn delete_dump(name: &str) -> bool {
    let Some(path) = dump_path(name) else {
        return false;
    };

    let _ = std::fs::remove_file(std::path::Path::new(DUMP_DIR).join(format!("{name}.log")));
    let _ = std::fs::remove_file(std::path::Path::new(DUMP_DIR).join(format!("{name}.pid")));
    std::fs::remove_file(path).is_ok()
}
