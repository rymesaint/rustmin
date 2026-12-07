use laravel::http::File;
use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{postgres, system};

#[laravel::query]
#[derive(Serialize)]
pub struct PostgresFilters {
    pub cluster: Option<String>,
    pub db: Option<String>,
    pub schema: Option<String>,
    pub table: Option<String>,
    pub offset: Option<u32>,
    pub grant_user: Option<String>,
}

fn session_user(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

async fn resolve_cluster(requested: Option<String>) -> (Vec<postgres::ClusterInfo>, String, String) {
    let clusters = postgres::clusters().await;
    let version = requested
        .filter(|value| clusters.iter().any(|cluster| &cluster.version == value))
        .unwrap_or_else(|| clusters.first().map(|c| c.version.clone()).unwrap_or_else(|| "16".to_string()));
    let port = postgres::port_for_cluster(&clusters, &version).unwrap_or_else(|| "5432".to_string());

    (clusters, version, port)
}

fn effective_schema(filters: &PostgresFilters) -> String {
    filters
        .schema
        .clone()
        .filter(|schema| postgres::valid_ident(schema))
        .unwrap_or_else(|| "public".to_string())
}

pub async fn show(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    let (databases, users, wal, connection) = tokio::join!(
        postgres::databases(&port),
        postgres::users(&port),
        postgres::wal(&port),
        postgres::connection(&port),
    );

    inertia::render(
        "PostgresDatabases",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            databases,
            userCount => users.len(),
            walLevel => wal.wal_level,
            threadsConnected => connection.threads_connected,
            dumps => postgres::list_dumps(),
        },
    )
}

pub async fn show_tables(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    let requested = filters.db.clone().filter(|db| postgres::valid_ident(db));

    let (databases, fetched) = tokio::join!(
        postgres::databases(&port),
        async {
            match &requested {
                Some(db) => postgres::tables(&port, db).await,
                None => Vec::new(),
            }
        },
    );

    let selected_db = requested.filter(|db| databases.iter().any(|entry| &entry.name == db));
    let tables = if selected_db.is_some() { fetched } else { Vec::new() };

    inertia::render(
        "PostgresTables",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            databases,
            selectedDb => selected_db,
            tables,
        },
    )
}

pub async fn show_data(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    let requested = filters.db.clone().filter(|db| postgres::valid_ident(db));

    let (databases, fetched) = tokio::join!(
        postgres::databases(&port),
        async {
            match &requested {
                Some(db) => postgres::tables(&port, db).await,
                None => Vec::new(),
            }
        },
    );

    let selected_db = requested.filter(|db| databases.iter().any(|entry| &entry.name == db));
    let tables = if selected_db.is_some() { fetched } else { Vec::new() };
    let schema = effective_schema(&filters);

    let selected_table = filters.table.clone().filter(|table| {
        postgres::valid_ident(table) && tables.iter().any(|entry| &entry.name == table && entry.schema == schema)
    });

    let (mut columns, pk, rows_data) = match (&selected_db, &selected_table) {
        (Some(db), Some(table)) => {
            let offset = filters.offset.unwrap_or(0);
            tokio::join!(
                postgres::columns(&port, db, &schema, table),
                postgres::primary_key(&port, db, &schema, table),
                postgres::rows(&port, db, &schema, table, offset),
            )
        }
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };

    for column in &mut columns {
        if pk.contains(&column.name) {
            column.key = "PRI".to_string();
        }
    }

    inertia::render(
        "PostgresData",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            databases,
            selectedDb => selected_db,
            schema => schema,
            tables,
            selectedTable => selected_table,
            columns,
            pk,
            rows => rows_data,
            offset => filters.offset.unwrap_or(0),
        },
    )
}

pub async fn show_users(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    let (users, grants) = tokio::join!(
        postgres::users(&port),
        async {
            match &filters.grant_user {
                Some(user) => postgres::grants(&port, user).await,
                None => Vec::new(),
            }
        },
    );

    inertia::render(
        "PostgresUsers",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            users,
            privileges => postgres::PRIVILEGES,
            grantUser => filters.grant_user.clone(),
            grants,
        },
    )
}

pub async fn show_grants(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    let (users, databases, grants) = tokio::join!(
        postgres::users(&port),
        postgres::databases(&port),
        async {
            match &filters.grant_user {
                Some(user) => postgres::grants(&port, user).await,
                None => Vec::new(),
            }
        },
    );

    inertia::render(
        "PostgresGrants",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            users,
            databases,
            privileges => postgres::PRIVILEGES,
            grantUser => filters.grant_user.clone(),
            grants,
        },
    )
}


pub async fn show_wal(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    inertia::render(
        "PostgresWal",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            wal => postgres::wal(&port).await,
        },
    )
}

pub async fn show_connection(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    inertia::render(
        "PostgresConnection",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            connection => postgres::connection(&port).await,
        },
    )
}

pub async fn show_ssl(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    inertia::render(
        "PostgresSsl",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            ssl => postgres::ssl(&port).await,
        },
    )
}

pub async fn show_admin_password(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    inertia::render(
        "PostgresAdminPassword",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
        },
    )
}

fn actor(session: &Session) -> String {
    session_user(session)
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateDatabase {
    pub cluster: Option<String>,
    #[validate(required)]
    pub name: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct RenameDatabase {
    pub cluster: Option<String>,
    #[validate(required)]
    pub old_name: String,
    #[validate(required)]
    pub new_name: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct DropDatabase {
    pub cluster: Option<String>,
    #[validate(required)]
    pub name: String,
}

pub async fn create_database(
    session: Session,
    Valid(form): Valid<CreateDatabase>,
) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let name = form.name.trim().to_string();

    if !postgres::valid_ident(&name) {
        invalid!(name => "Nama database tidak valid.");
    }

    let ok = postgres::create_database(&port, &name).await;
    tracing::info!(actor = %actor(&session), database = %name, ok, "pg database create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {name} dibuat."))),
        false => invalid!(name => "Pembuatan database gagal."),
    }
}

pub async fn rename_database(
    session: Session,
    Valid(form): Valid<RenameDatabase>,
) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let old = form.old_name.trim().to_string();
    let new = form.new_name.trim().to_string();

    if !postgres::valid_ident(&old) || !postgres::valid_ident(&new) {
        invalid!(new_name => "Nama database tidak valid.");
    }

    if postgres::SYSTEM_DATABASES.contains(&old.as_str()) {
        invalid!(old_name => "Database sistem tidak dapat diubah namanya.");
    }

    let ok = postgres::rename_database(&port, &old, &new).await;
    tracing::info!(actor = %actor(&session), old, new, ok, "pg database rename");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {old} diganti nama menjadi {new}."))),
        false => invalid!(new_name => "Perubahan nama gagal (kemungkinan ada koneksi aktif ke database)."),
    }
}

pub async fn drop_database(
    session: Session,
    Valid(form): Valid<DropDatabase>,
) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let name = form.name.trim().to_string();

    if postgres::SYSTEM_DATABASES.contains(&name.as_str()) {
        invalid!(name => "Database sistem tidak dapat dihapus.");
    }

    let ok = postgres::drop_database(&port, &name).await;
    tracing::info!(actor = %actor(&session), database = %name, ok, "pg database drop");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {name} dihapus."))),
        false => invalid!(name => "Penghapusan database gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateUser {
    pub cluster: Option<String>,
    #[validate(required)]
    pub username: String,
    pub password: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct DropUser {
    pub cluster: Option<String>,
    #[validate(required)]
    pub username: String,
}

pub async fn create_user(session: Session, Valid(form): Valid<CreateUser>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let username = form.username.trim().to_string();
    let password = form.password.unwrap_or_default();

    if !postgres::valid_role(&username) {
        invalid!(username => "Nama role tidak valid.");
    }

    let ok = postgres::create_user(&port, &username, &password).await;
    tracing::info!(actor = %actor(&session), target = %username, ok, "pg user create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Role {username} dibuat."))),
        false => invalid!(username => "Pembuatan role gagal."),
    }
}

pub async fn drop_user(session: Session, Valid(form): Valid<DropUser>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let username = form.username.trim().to_string();

    if username == "postgres" {
        invalid!(username => "Role postgres sistem tidak dapat dihapus.");
    }

    let ok = postgres::drop_user(&port, &username).await;
    tracing::info!(actor = %actor(&session), target = %username, ok, "pg user drop");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Role {username} dihapus."))),
        false => invalid!(username => "Penghapusan role gagal (mungkin masih memiliki objek)."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GrantChange {
    pub cluster: Option<String>,
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub scope: String,
    #[validate(required)]
    pub action: String,
    pub db: Option<String>,
    pub schema: Option<String>,
    pub table: Option<String>,
    pub columns: Option<String>,
    pub privileges: Option<String>,
    pub grant_option: Option<String>,
}

pub async fn grant_change(session: Session, Valid(form): Valid<GrantChange>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let username = form.username.trim().to_string();
    let scope = form.scope.trim().to_lowercase();
    let revoke = form.action.trim().to_lowercase() == "revoke";
    let privileges = form.privileges.unwrap_or_default();
    let grant_option = matches!(form.grant_option.as_deref(), Some("1" | "true" | "True"));
    let schema = form
        .schema
        .clone()
        .filter(|value| postgres::valid_ident(value))
        .unwrap_or_else(|| "public".to_string());

    if !matches!(scope.as_str(), "global" | "database" | "schema" | "table" | "field") {
        invalid!(scope => "Ruang lingkup izin tidak valid.");
    }

    if privileges.trim().is_empty() {
        invalid!(privileges => "Pilih minimal satu izin.");
    }

    let ok = postgres::grant(
        &port,
        &username,
        &scope,
        form.db.as_deref().unwrap_or_default(),
        &schema,
        form.table.as_deref().unwrap_or_default(),
        form.columns.as_deref().unwrap_or_default(),
        &privileges,
        grant_option,
        revoke,
    )
    .await;

    tracing::info!(actor = %actor(&session), target = %username, scope, revoke, ok, "pg grant change");

    match ok {
        true => Ok(Redirect::back().with("status", "Izin PostgreSQL diperbarui.")),
        false => invalid!(privileges => "Perubahan izin gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateCell {
    pub cluster: Option<String>,
    #[validate(required)]
    pub db: String,
    #[validate(required)]
    pub schema: String,
    #[validate(required)]
    pub table: String,
    #[validate(required)]
    pub column: String,
    #[validate(required)]
    pub pk_column: String,
    #[validate(required)]
    pub pk_value: String,
    pub value: Option<String>,
}

pub async fn update_cell(session: Session, Valid(form): Valid<UpdateCell>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let ok = postgres::update_cell(
        &port,
        &form.db,
        &form.schema,
        &form.table,
        &form.column,
        &form.pk_column,
        &form.pk_value,
        form.value.as_deref().unwrap_or_default(),
    )
    .await;

    tracing::info!(actor = %actor(&session), db = %form.db, table = %form.table, column = %form.column, ok, "pg cell update");

    match ok {
        true => Ok(Redirect::back().with("status", "Sel diperbarui.")),
        false => invalid!(value => "Pembaruan sel gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteRow {
    pub cluster: Option<String>,
    #[validate(required)]
    pub db: String,
    #[validate(required)]
    pub schema: String,
    #[validate(required)]
    pub table: String,
    #[validate(required)]
    pub pk_column: String,
    #[validate(required)]
    pub pk_value: String,
}

pub async fn delete_row(session: Session, Valid(form): Valid<DeleteRow>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let ok = postgres::delete_row(&port, &form.db, &form.schema, &form.table, &form.pk_column, &form.pk_value).await;

    tracing::info!(actor = %actor(&session), db = %form.db, table = %form.table, ok, "pg row delete");

    match ok {
        true => Ok(Redirect::back().with("status", "Baris dihapus.")),
        false => invalid!(pk_value => "Penghapusan baris gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct AdminPassword {
    pub cluster: Option<String>,
    #[validate(required)]
    pub password: String,
    #[validate(required)]
    pub password_confirmation: String,
}


pub async fn admin_password(
    session: Session,
    Valid(form): Valid<AdminPassword>,
) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    if form.password != form.password_confirmation {
        invalid!(password_confirmation => "Konfirmasi password tidak cocok.");
    }

    if form.password.len() < 8 {
        invalid!(password => "Password admin minimal 8 karakter.");
    }

    let ok = postgres::change_admin_password(&port, &form.password).await;
    tracing::info!(actor = %actor(&session), ok, "pg admin password change");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            "Password role postgres diubah. Aplikasi yang memakai kredensial postgres lama perlu diperbarui.",
        )),
        false => invalid!(password => "Perubahan password admin gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct TestConnection {
    pub cluster: Option<String>,
}

pub async fn test_connection(
    session: Session,
    Valid(form): Valid<TestConnection>,
) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let result = postgres::ping(&port).await;
    tracing::info!(actor = %actor(&session), result, "pg connection test");

    Ok(Redirect::back().with("status", format!("Tes koneksi: {result}")))
}

pub async fn show_hba(session: Session, Query(filters): Query<PostgresFilters>) -> Page {
    let (clusters, cluster_version, port) = resolve_cluster(filters.cluster.clone()).await;
    inertia::render(
        "PostgresHba",
        props! {
            user => session_user(&session),
            clusters,
            selectedCluster => cluster_version,
            hostname => system::hostname(),
            rules => postgres::hba_rules(&port).await,
            hba_file => postgres::hba_file_path(&port).await,
        },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct HbaAdd {
    pub cluster: Option<String>,
    #[validate(required)]
    pub kind: String,
    #[validate(required)]
    pub database: String,
    #[validate(required)]
    pub user: String,
    pub address: Option<String>,
    #[validate(required)]
    pub method: String,
}

pub async fn hba_add(session: Session, Valid(form): Valid<HbaAdd>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let kind = form.kind.trim().to_lowercase();
    let method = form.method.trim().to_lowercase();

    if !matches!(kind.as_str(), "local" | "host" | "hostssl" | "hostnossl") {
        invalid!(kind => "Tipe koneksi tidak valid.");
    }

    let ok = postgres::hba_add(
        &port,
        &kind,
        form.database.trim(),
        form.user.trim(),
        form.address.as_deref().unwrap_or_default().trim(),
        &method,
    )
    .await;

    tracing::info!(actor = %actor(&session), kind, method, ok, "pg hba add");

    match ok {
        true => Ok(Redirect::back().with("status", "Aturan pg_hba ditambahkan dan dimuat ulang.")),
        false => invalid!(method => "Penambahan aturan pg_hba gagal atau ditolak validasi server."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct HbaDelete {
    pub cluster: Option<String>,
    pub line: u32,
}

pub async fn hba_delete(session: Session, Valid(form): Valid<HbaDelete>) -> laravel::Result<Redirect> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let ok = postgres::hba_delete(&port, form.line).await;

    tracing::info!(actor = %actor(&session), line = form.line, ok, "pg hba delete");

    match ok {
        true => Ok(Redirect::back().with("status", "Aturan pg_hba dihapus dan dimuat ulang.")),
        false => invalid!(line => "Penghapusan aturan pg_hba gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct BackupDatabase {
    pub cluster: Option<String>,
    #[validate(required)]
    pub name: String,
}

#[derive(Serialize)]
pub struct BackupResponse {
    pub started: bool,
    pub name: Option<String>,
    pub message: String,
}

pub async fn backup_start(
    session: Session,
    Valid(form): Valid<BackupDatabase>,
) -> laravel::Result<Json<BackupResponse>> {
    let (_, _, port) = resolve_cluster(form.cluster.clone()).await;
    let name = form.name.trim().to_string();

    if postgres::SYSTEM_DATABASES.contains(&name.as_str()) {
        return Ok(Json(BackupResponse {
            started: false,
            name: None,
            message: "Database sistem tidak perlu dibackup dari panel.".to_string(),
        }));
    }

    let exists = postgres::databases(&port).await.iter().any(|db| db.name == name);

    if !exists {
        return Ok(Json(BackupResponse {
            started: false,
            name: None,
            message: "Database tidak ditemukan.".to_string(),
        }));
    }

    let started_name = postgres::start_dump(&port, &name).await;
    tracing::info!(actor = %actor(&session), database = %name, started = started_name.is_some(), "pg backup start");

    Ok(Json(BackupResponse {
        started: started_name.is_some(),
        name: started_name.clone(),
        message: if started_name.is_some() {
            "Backup database dimulai di background.".to_string()
        } else {
            "Backup tidak dapat dimulai.".to_string()
        },
    }))
}

#[laravel::query]
pub struct BackupLogFilters {
    pub name: Option<String>,
}

pub async fn backup_log(Query(filters): Query<BackupLogFilters>) -> EventStream {
    let name = filters.name.unwrap_or_default();

    if !postgres::valid_dump_name(&name) {
        return EventStream::channel(async move |_| Ok(()));
    }

    let path = std::path::Path::new(postgres::DUMP_DIR).join(format!("{name}.log"));
    let pid_path = std::path::Path::new(postgres::DUMP_DIR).join(format!("{name}.pid"));
    let pid = crate::services::live_log::read_pid(&pid_path);

    crate::services::live_log::tail_stream(path, pid, || {})
}

#[laravel::query]
#[derive(Serialize)]
pub struct BackupDownloadFilters {
    pub name: Option<String>,
}

pub async fn backup_download(Query(filters): Query<BackupDownloadFilters>) -> laravel::Result<File> {
    let name = filters.name.unwrap_or_default();
    let Some(path) = postgres::dump_path(&name) else {
        laravel::abort!(404);
    };

    if !path.exists() {
        laravel::abort!(404);
    }

    Ok(File::download(path))
}

pub async fn backup_delete(
    session: Session,
    Valid(form): Valid<BackupDatabase>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();
    let ok = postgres::delete_dump(&name);

    tracing::info!(actor = %actor(&session), file = %name, ok, "pg backup delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Backup {name} dihapus."))),
        false => invalid!(name => "Penghapusan backup gagal."),
    }
}
