use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const HELPER: &str = "/usr/local/sbin/rustmin-postgres";

pub const PRIVILEGES: [&str; 17] = [
    "SELECT",
    "INSERT",
    "UPDATE",
    "DELETE",
    "TRUNCATE",
    "REFERENCES",
    "TRIGGER",
    "CREATE",
    "CONNECT",
    "TEMPORARY",
    "USAGE",
    "EXECUTE",
    "LOGIN",
    "CREATEDB",
    "CREATEROLE",
    "REPLICATION",
    "BYPASSRLS",
];

pub const SYSTEM_DATABASES: [&str; 3] = ["postgres", "template0", "template1"];

const CACHE_TTL: Duration = Duration::from_secs(60);
type CachedDatabases = HashMap<String, (Instant, Vec<DatabaseInfo>)>;
type CachedTables = HashMap<String, (Instant, Vec<TableInfo>)>;

static DATABASES_CACHE: Mutex<Option<CachedDatabases>> = Mutex::new(None);
static TABLES_CACHE: Mutex<Option<CachedTables>> = Mutex::new(None);

pub fn invalidate_cache() {
    if let Ok(mut cache) = DATABASES_CACHE.lock()
        && let Some(map) = cache.as_mut()
    {
        map.clear();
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
    pub schema: String,
    pub name: String,
    pub table_type: String,
    pub owner: String,
    pub size_mb: f64,
    pub rows: i64,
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
pub struct WalInfo {
    pub wal_level: String,
    pub archive_mode: String,
    pub max_wal_size: String,
    pub wal_keep_size: String,
    pub files: Vec<WalFile>,
}

#[derive(Serialize)]
pub struct WalFile {
    pub name: String,
    pub size: u64,
}

#[derive(Serialize)]
pub struct ConnectionInfo {
    pub version: String,
    pub port: String,
    pub socket: String,
    pub bind_address: String,
    pub threads_connected: String,
    pub max_connections: String,
    pub uptime_seconds: String,
    pub processes: Vec<ProcessInfo>,
}

#[derive(Serialize)]
pub struct ProcessInfo {
    pub pid: String,
    pub user: String,
    pub host: String,
    pub db: String,
    pub state: String,
    pub query_age_seconds: String,
    pub query: String,
}

#[derive(Serialize)]
pub struct SslInfo {
    pub have_ssl: String,
    pub ca: String,
    pub cert: String,
    pub key: String,
    pub tls_min: String,
    pub cert_expiry: String,
}

#[derive(Serialize, Clone)]
pub struct ClusterInfo {
    pub version: String,
    pub port: String,
    pub status: String,
}

pub async fn clusters() -> Vec<ClusterInfo> {
    let output = Command::new("pg_lsclusters").arg("-h").output().await;

    let Ok(output) = output else {
        return Vec::new();
    };

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 4 {
                return None;
            }
            Some(ClusterInfo {
                version: f[0].to_string(),
                port: f[2].to_string(),
                status: f[3].to_string(),
            })
        })
        .collect()
}

pub fn port_for_cluster(clusters: &[ClusterInfo], version: &str) -> Option<String> {
    clusters
        .iter()
        .find(|cluster| cluster.version == version)
        .map(|cluster| cluster.port.clone())
}

pub async fn ping(port: &str) -> String {
    match run(port, &["ping"], None).await {
        Some((true, stdout, _)) => stdout.trim().lines().next().unwrap_or("alive").to_string(),
        Some((false, _, stderr)) => format!("gagal: {}", stderr.trim()),
        None => "tidak dapat menghubungi server".to_string(),
    }
}

pub async fn databases(port: &str) -> Vec<DatabaseInfo> {
    if let Ok(cache) = DATABASES_CACHE.lock()
        && let Some(map) = cache.as_ref()
        && let Some((at, value)) = map.get(port)
        && at.elapsed() < CACHE_TTL
    {
        return value.clone();
    }

    let databases: Vec<DatabaseInfo> = lines(port, &["dbs"])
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
        let map = cache.get_or_insert_with(HashMap::new);
        map.insert(port.to_string(), (Instant::now(), databases.clone()));
    }

    databases
}

pub async fn tables(port: &str, db: &str) -> Vec<TableInfo> {
    if !valid_ident(db) {
        return Vec::new();
    }

    let cache_key = format!("{port}:{db}");

    if let Ok(cache) = TABLES_CACHE.lock()
        && let Some(map) = cache.as_ref()
        && let Some((at, value)) = map.get(&cache_key)
        && at.elapsed() < CACHE_TTL
    {
        return value.clone();
    }

    let tables: Vec<TableInfo> = lines(port, &["tables", db])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 7 {
                return None;
            }
            Some(TableInfo {
                schema: f[0].to_string(),
                name: f[1].to_string(),
                table_type: f[2].to_string(),
                owner: f[3].to_string(),
                size_mb: f[4].parse().unwrap_or(0.0),
                rows: f[5].parse().unwrap_or(0),
                indexes: f[6].parse().unwrap_or(0),
            })
        })
        .collect();

    if let Ok(mut cache) = TABLES_CACHE.lock() {
        let map = cache.get_or_insert_with(HashMap::new);
        map.insert(cache_key, (Instant::now(), tables.clone()));
    }

    tables
}

pub async fn columns(port: &str, db: &str, schema: &str, table: &str) -> Vec<ColumnInfo> {
    if !valid_ident(db) || !valid_ident(schema) || !valid_ident(table) {
        return Vec::new();
    }

    lines(port, &["columns", db, schema, table])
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

pub async fn primary_key(port: &str, db: &str, schema: &str, table: &str) -> Vec<String> {
    if !valid_ident(db) || !valid_ident(schema) || !valid_ident(table) {
        return Vec::new();
    }

    lines(port, &["pk", db, schema, table]).await
}

pub async fn rows(port: &str, db: &str, schema: &str, table: &str, offset: u32) -> Vec<Vec<Option<String>>> {
    if !valid_ident(db) || !valid_ident(schema) || !valid_ident(table) {
        return Vec::new();
    }

    lines(port, &["rows", db, schema, table, "100", &offset.to_string()])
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

#[allow(clippy::too_many_arguments)]
pub async fn update_cell(
    port: &str,
    db: &str,
    schema: &str,
    table: &str,
    column: &str,
    pk_column: &str,
    pk_value: &str,
    value: &str,
) -> bool {
    if !valid_ident(db)
        || !valid_ident(schema)
        || !valid_ident(table)
        || !valid_ident(column)
        || !valid_ident(pk_column)
    {
        return false;
    }

    ok(
        port,
        &[
            "update-cell",
            db,
            schema,
            table,
            column,
            pk_column,
            &hex_encode(pk_value),
            &hex_encode(value),
        ],
    )
    .await
}

pub async fn delete_row(port: &str, db: &str, schema: &str, table: &str, pk_column: &str, pk_value: &str) -> bool {
    if !valid_ident(db) || !valid_ident(schema) || !valid_ident(table) || !valid_ident(pk_column) {
        return false;
    }

    ok(
        port,
        &["delete-row", db, schema, table, pk_column, &hex_encode(pk_value)],
    )
    .await
}

pub async fn create_database(port: &str, name: &str) -> bool {
    let ok = valid_ident(name) && ok(port, &["create-db", name]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn rename_database(port: &str, old: &str, new: &str) -> bool {
    let ok = valid_ident(old)
        && valid_ident(new)
        && !SYSTEM_DATABASES.contains(&old)
        && ok(port, &["rename-db", old, new]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn drop_database(port: &str, name: &str) -> bool {
    let ok = valid_ident(name) && !SYSTEM_DATABASES.contains(&name) && ok(port, &["drop-db", name]).await;
    if ok {
        invalidate_cache();
    }
    ok
}

pub async fn users(port: &str) -> Vec<DbUser> {
    lines(port, &["users"])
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

pub async fn grants(port: &str, user: &str) -> Vec<String> {
    if !valid_role(user) {
        return Vec::new();
    }

    lines(port, &["grants", user]).await
}

pub async fn create_user(port: &str, user: &str, password: &str) -> bool {
    if !valid_role(user) {
        return false;
    }

    ok_with_stdin(port, &["create-user", user], &format!("{password}\n")).await
}

pub async fn drop_user(port: &str, user: &str) -> bool {
    valid_role(user) && user != "postgres" && ok(port, &["drop-user", user]).await
}

#[allow(clippy::too_many_arguments)]
pub async fn grant(
    port: &str,
    user: &str,
    scope: &str,
    db: &str,
    schema: &str,
    table: &str,
    columns: &str,
    privileges: &str,
    grant_option: bool,
    revoke: bool,
) -> bool {
    if !valid_role(user) {
        return false;
    }

    let verb = if revoke { "revoke" } else { "grant" };
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    if !port.is_empty() {
        cmd.args(["--port", port]);
    }
    cmd.arg(verb);
    cmd.args([user, scope, db, schema, table, columns, privileges]);
    if !revoke {
        cmd.arg(if grant_option { "1" } else { "0" });
    }

    cmd.status().await.map(|s| s.success()).unwrap_or(false)
}

pub async fn wal(port: &str) -> WalInfo {
    let raw = lines(port, &["binlog"]).await;
    let mut info = WalInfo {
        wal_level: String::new(),
        archive_mode: String::new(),
        max_wal_size: String::new(),
        wal_keep_size: String::new(),
        files: Vec::new(),
    };
    let mut values = raw.iter().take_while(|line| line.trim() != "--FILES--");

    if let Some(v) = values.next() {
        info.wal_level = v.trim().to_string();
    }
    if let Some(v) = values.next() {
        info.archive_mode = v.trim().to_string();
    }
    if let Some(v) = values.next() {
        info.max_wal_size = v.trim().to_string();
    }
    if let Some(v) = values.next() {
        info.wal_keep_size = v.trim().to_string();
    }

    let mut in_files = false;
    for line in raw {
        if line.trim() == "--FILES--" {
            in_files = true;
            continue;
        }
        if in_files {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 2 {
                info.files.push(WalFile {
                    name: f[0].to_string(),
                    size: f[1].parse().unwrap_or(0),
                });
            }
        }
    }

    info
}

pub async fn connection(port: &str) -> ConnectionInfo {
    let raw = lines(port, &["connection"]).await;
    let mut info = ConnectionInfo {
        version: String::new(),
        port: String::new(),
        socket: String::new(),
        bind_address: String::new(),
        threads_connected: String::new(),
        max_connections: String::new(),
        uptime_seconds: String::new(),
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
                    pid: f[0].to_string(),
                    user: f[1].to_string(),
                    host: f[2].to_string(),
                    db: f[3].to_string(),
                    state: f[4].to_string(),
                    query_age_seconds: f[5].to_string(),
                    query: f[7].to_string(),
                });
            }
            continue;
        }

        let f: Vec<&str> = line.split('\t').collect();
        if f.len() >= 7 {
            info.version = f[0].to_string();
            info.port = f[1].to_string();
            info.socket = f[2].to_string();
            info.bind_address = f[3].to_string();
            info.threads_connected = f[4].to_string();
            info.max_connections = f[5].to_string();
            info.uptime_seconds = f[6].to_string();
        }
    }

    info
}

pub async fn ssl(port: &str) -> SslInfo {
    let mut info = SslInfo {
        have_ssl: String::new(),
        ca: String::new(),
        cert: String::new(),
        key: String::new(),
        tls_min: String::new(),
        cert_expiry: String::new(),
    };

    for line in lines(port, &["ssl"]).await {
        if let Some(expiry) = line.trim().strip_prefix("notAfter=") {
            info.cert_expiry = expiry.trim().to_string();
            continue;
        }

        let mut parts = line.splitn(2, '\t');
        match (parts.next(), parts.next()) {
            (Some("ssl"), Some(v)) => info.have_ssl = v.to_string(),
            (Some("ssl_cert_file"), Some(v)) => info.cert = v.to_string(),
            (Some("ssl_key_file"), Some(v)) => info.key = v.to_string(),
            (Some("ssl_ca_file"), Some(v)) => info.ca = v.to_string(),
            (Some("ssl_min_protocol_version"), Some(v)) => info.tls_min = v.to_string(),
            _ => {}
        }
    }

    info
}

pub async fn change_admin_password(port: &str, password: &str) -> bool {
    ok_with_stdin(port, &["admin-password"], &format!("{password}\n")).await
}

pub fn valid_ident(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 63
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'))
}

pub fn valid_role(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 63
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$' | '-'))
}

async fn lines(port: &str, args: &[&str]) -> Vec<String> {
    match run(port, args, None).await {
        Some((_, stdout, _)) => stdout.lines().map(str::to_string).collect(),
        None => Vec::new(),
    }
}

async fn ok(port: &str, args: &[&str]) -> bool {
    run(port, args, None)
        .await
        .map(|(status, _, _)| status)
        .unwrap_or(false)
}

async fn ok_with_stdin(port: &str, args: &[&str], stdin_data: &str) -> bool {
    run(port, args, Some(stdin_data))
        .await
        .map(|(status, _, _)| status)
        .unwrap_or(false)
}

async fn run(port: &str, args: &[&str], stdin_data: Option<&str>) -> Option<(bool, String, String)> {
    let mut cmd = Command::new("sudo");
    cmd.arg("-n").arg(HELPER);
    if !port.is_empty() {
        cmd.args(["--port", port]);
    }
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
    }

    #[test]
    fn odd_length_hex_does_not_panic() {
        assert!(decode_cell("H:2").is_some());
        assert!(decode_cell("H:").is_some());
    }
}

#[derive(Serialize)]
pub struct HbaRule {
    pub line: u32,
    pub kind: String,
    pub database: String,
    pub user: String,
    pub address: String,
    pub netmask: String,
    pub method: String,
    pub error: String,
}

pub async fn hba_rules(port: &str) -> Vec<HbaRule> {
    lines(port, &["hba-list"])
        .await
        .into_iter()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 8 {
                return None;
            }
            Some(HbaRule {
                line: f[0].parse().ok()?,
                kind: f[1].to_string(),
                database: f[2].to_string(),
                user: f[3].to_string(),
                address: f[4].to_string(),
                netmask: f[5].to_string(),
                method: f[6].to_string(),
                error: f[7].to_string(),
            })
        })
        .collect()
}

fn valid_name_list(value: &str) -> bool {
    !value.is_empty()
        && value.split(',').all(|part| {
            let part = part.trim();
            part == "all" || valid_ident(part)
        })
}

pub async fn hba_add(port: &str, kind: &str, db: &str, user: &str, address: &str, method: &str) -> bool {
    if !matches!(kind, "local" | "host" | "hostssl" | "hostnossl") {
        return false;
    }

    if !valid_name_list(db) || !valid_name_list(user) {
        return false;
    }

    if kind != "local"
        && (address.is_empty()
            || !address
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '/' | '-')))
    {
        return false;
    }

    ok(port, &["hba-add", kind, db, user, address, method]).await
}

pub async fn hba_delete(port: &str, line: u32) -> bool {
    line > 0 && ok(port, &["hba-delete", &line.to_string()]).await
}

pub async fn hba_file_path(port: &str) -> String {
    lines(port, &["hba-file"])
        .await
        .into_iter()
        .next()
        .map(|line| line.trim().to_string())
        .unwrap_or_default()
}

pub const DUMP_DIR: &str = "/opt/rustmin/db-backups";
const DUMP_PREFIX: &str = "pg-";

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

pub async fn start_dump(port: &str, db: &str) -> Option<String> {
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
    if !port.is_empty() {
        cmd.args(["--port", port]);
    }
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
