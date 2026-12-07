use laravel::http::File;
use laravel::http::sse::EventStream;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::services::{mysql, system};

#[laravel::query]
#[derive(Serialize)]
pub struct MysqlFilters {
    pub db: Option<String>,
    pub table: Option<String>,
    pub offset: Option<u32>,
    pub grant_user: Option<String>,
    pub grant_host: Option<String>,
}

fn session_user(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

pub async fn show(session: Session) -> Page {
    let (databases, users, binlog, connection) = tokio::join!(
        mysql::databases(),
        mysql::users(),
        mysql::binlog(),
        mysql::connection(),
    );

    inertia::render(
        "MysqlDatabases",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            databases,
            userCount => users.len(),
            binlogEnabled => binlog.enabled,
            threadsConnected => connection.threads_connected,
            dumps => mysql::list_dumps(),
        },
    )
}

pub async fn show_tables(session: Session, Query(filters): Query<MysqlFilters>) -> Page {
    let requested = filters.db.clone().filter(|db| mysql::valid_ident(db));

    let (databases, fetched) = tokio::join!(
        mysql::databases(),
        async {
            match &requested {
                Some(db) => mysql::tables(db).await,
                None => Vec::new(),
            }
        },
    );

    let selected_db = requested.filter(|db| databases.iter().any(|entry| &entry.name == db));
    let tables = if selected_db.is_some() { fetched } else { Vec::new() };

    inertia::render(
        "MysqlTables",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            databases,
            selectedDb => selected_db,
            tables,
        },
    )
}

pub async fn show_data(session: Session, Query(filters): Query<MysqlFilters>) -> Page {
    let requested = filters.db.clone().filter(|db| mysql::valid_ident(db));

    let (databases, fetched) = tokio::join!(
        mysql::databases(),
        async {
            match &requested {
                Some(db) => mysql::tables(db).await,
                None => Vec::new(),
            }
        },
    );

    let selected_db = requested.filter(|db| databases.iter().any(|entry| &entry.name == db));
    let tables = if selected_db.is_some() { fetched } else { Vec::new() };

    let selected_table = filters.table.clone().filter(|table| {
        mysql::valid_ident(table) && tables.iter().any(|entry| &entry.name == table)
    });

    let (columns, pk, rows_data) = match (&selected_db, &selected_table) {
        (Some(db), Some(table)) => {
            let offset = filters.offset.unwrap_or(0);
            tokio::join!(
                mysql::columns(db, table),
                mysql::primary_key(db, table),
                mysql::rows(db, table, offset),
            )
        }
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };

    inertia::render(
        "MysqlData",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            databases,
            selectedDb => selected_db,
            tables,
            selectedTable => selected_table,
            columns,
            pk,
            rows => rows_data,
            offset => filters.offset.unwrap_or(0),
        },
    )
}

pub async fn show_users(session: Session, Query(filters): Query<MysqlFilters>) -> Page {
    let (users, grants) = tokio::join!(
        mysql::users(),
        async {
            match (&filters.grant_user, &filters.grant_host) {
                (Some(user), Some(host)) => mysql::grants(user, host).await,
                _ => Vec::new(),
            }
        },
    );

    inertia::render(
        "MysqlUsers",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            users,
            privileges => mysql::PRIVILEGES,
            grantUser => filters.grant_user.clone(),
            grantHost => filters.grant_host.clone(),
            grants,
        },
    )
}

pub async fn show_grants(session: Session, Query(filters): Query<MysqlFilters>) -> Page {
    let (users, databases, grants) = tokio::join!(
        mysql::users(),
        mysql::databases(),
        async {
            match (&filters.grant_user, &filters.grant_host) {
                (Some(user), Some(host)) => mysql::grants(user, host).await,
                _ => Vec::new(),
            }
        },
    );

    inertia::render(
        "MysqlGrants",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            users,
            databases,
            privileges => mysql::PRIVILEGES,
            grantUser => filters.grant_user.clone(),
            grantHost => filters.grant_host.clone(),
            grants,
        },
    )
}

pub async fn show_binlog(session: Session) -> Page {
    inertia::render(
        "MysqlBinlog",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            binlog => mysql::binlog().await,
        },
    )
}

pub async fn show_connection(session: Session) -> Page {
    inertia::render(
        "MysqlConnection",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            connection => mysql::connection().await,
        },
    )
}

pub async fn show_ssl(session: Session) -> Page {
    inertia::render(
        "MysqlSsl",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
            ssl => mysql::ssl().await,
        },
    )
}

pub async fn show_admin_password(session: Session) -> Page {
    inertia::render(
        "MysqlAdminPassword",
        props! {
            user => session_user(&session),
            hostname => system::hostname(),
        },
    )
}

fn actor(session: &Session) -> String {
    session.get::<String>("webmin_user").unwrap_or_default()
}

#[laravel::input]
#[validate(anyone)]
pub struct DatabaseChange {
    #[validate(required)]
    pub name: String,
    #[validate(required)]
    pub charset: String,
    #[validate(required)]
    pub collation: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct DropDatabase {
    #[validate(required)]
    pub name: String,
}

pub async fn create_database(
    session: Session,
    Valid(form): Valid<DatabaseChange>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !mysql::valid_ident(&name) {
        invalid!(name => "Nama database tidak valid.");
    }

    let ok = mysql::create_database(&name, &form.charset, &form.collation).await;
    tracing::info!(actor = %actor(&session), database = %name, ok, "database create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {name} dibuat."))),
        false => invalid!(name => "Pembuatan database gagal."),
    }
}

pub async fn alter_database(
    session: Session,
    Valid(form): Valid<DatabaseChange>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if !mysql::valid_ident(&name) {
        invalid!(name => "Nama database tidak valid.");
    }

    let ok = mysql::alter_database(&name, &form.charset, &form.collation).await;
    tracing::info!(actor = %actor(&session), database = %name, ok, "database alter");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {name} diperbarui."))),
        false => invalid!(name => "Perubahan database gagal."),
    }
}

pub async fn drop_database(
    session: Session,
    Valid(form): Valid<DropDatabase>,
) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_string();

    if mysql::SYSTEM_DATABASES.contains(&name.as_str()) {
        invalid!(name => "Database sistem tidak dapat dihapus.");
    }

    let ok = mysql::drop_database(&name).await;
    tracing::info!(actor = %actor(&session), database = %name, ok, "database drop");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Database {name} dihapus."))),
        false => invalid!(name => "Penghapusan database gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateUser {
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub host: String,
    pub password: Option<String>,
    pub privileges: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct DropUser {
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub host: String,
}

pub async fn create_user(session: Session, Valid(form): Valid<CreateUser>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();
    let host = form.host.trim().to_string();
    let password = form.password.unwrap_or_default();
    let privileges = form.privileges.unwrap_or_default();

    if !mysql::valid_user(&username) || !mysql::valid_host(&host) {
        invalid!(username => "Username atau host tidak valid.");
    }

    let ok = mysql::create_user(&username, &host, &password, &privileges).await;
    tracing::info!(actor = %actor(&session), target = %format!("{username}@{host}"), ok, "db user create");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Pengguna database {username}@{host} dibuat."))),
        false => invalid!(username => "Pembuatan pengguna database gagal."),
    }
}

pub async fn drop_user(session: Session, Valid(form): Valid<DropUser>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();
    let host = form.host.trim().to_string();

    if (username == "root" && host == "localhost") || username == "debian-sys-maint" {
        invalid!(username => "Pengguna sistem tidak dapat dihapus.");
    }

    let ok = mysql::drop_user(&username, &host).await;
    tracing::info!(actor = %actor(&session), target = %format!("{username}@{host}"), ok, "db user drop");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Pengguna database {username}@{host} dihapus."))),
        false => invalid!(username => "Penghapusan pengguna database gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GrantChange {
    #[validate(required)]
    pub username: String,
    #[validate(required)]
    pub host: String,
    #[validate(required)]
    pub scope: String,
    #[validate(required)]
    pub action: String,
    pub db: Option<String>,
    pub table: Option<String>,
    pub columns: Option<String>,
    pub privileges: Option<String>,
    pub grant_option: Option<String>,
}

pub async fn grant_change(session: Session, Valid(form): Valid<GrantChange>) -> laravel::Result<Redirect> {
    let username = form.username.trim().to_string();
    let host = form.host.trim().to_string();
    let scope = form.scope.trim().to_lowercase();
    let revoke = form.action.trim().to_lowercase() == "revoke";
    let privileges = form.privileges.unwrap_or_default();
    let grant_option = matches!(form.grant_option.as_deref(), Some("1" | "true" | "True"));

    if !matches!(scope.as_str(), "global" | "database" | "table" | "field") {
        invalid!(scope => "Ruang lingkup izin tidak valid.");
    }

    if privileges.trim().is_empty() {
        invalid!(privileges => "Pilih minimal satu izin.");
    }

    let ok = mysql::grant(
        &username,
        &host,
        &scope,
        form.db.as_deref().unwrap_or_default(),
        form.table.as_deref().unwrap_or_default(),
        form.columns.as_deref().unwrap_or_default(),
        &privileges,
        grant_option,
        revoke,
    )
    .await;

    tracing::info!(
        actor = %actor(&session),
        target = %format!("{username}@{host}"),
        scope,
        revoke,
        ok,
        "db grant change"
    );

    match ok {
        true => Ok(Redirect::back().with("status", "Izin database diperbarui.")),
        false => invalid!(privileges => "Perubahan izin gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateCell {
    #[validate(required)]
    pub db: String,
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
    let ok = mysql::update_cell(
        &form.db,
        &form.table,
        &form.column,
        &form.pk_column,
        &form.pk_value,
        form.value.as_deref().unwrap_or_default(),
    )
    .await;

    tracing::info!(
        actor = %actor(&session),
        db = %form.db,
        table = %form.table,
        column = %form.column,
        ok,
        "db cell update"
    );

    match ok {
        true => Ok(Redirect::back().with("status", "Sel diperbarui.")),
        false => invalid!(value => "Pembaruan sel gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteRow {
    #[validate(required)]
    pub db: String,
    #[validate(required)]
    pub table: String,
    #[validate(required)]
    pub pk_column: String,
    #[validate(required)]
    pub pk_value: String,
}

pub async fn delete_row(session: Session, Valid(form): Valid<DeleteRow>) -> laravel::Result<Redirect> {
    let ok = mysql::delete_row(&form.db, &form.table, &form.pk_column, &form.pk_value).await;

    tracing::info!(actor = %actor(&session), db = %form.db, table = %form.table, ok, "db row delete");

    match ok {
        true => Ok(Redirect::back().with("status", "Baris dihapus.")),
        false => invalid!(pk_value => "Penghapusan baris gagal."),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct AdminPassword {
    #[validate(required)]
    pub password: String,
    #[validate(required)]
    pub password_confirmation: String,
}

pub async fn admin_password(
    session: Session,
    Valid(form): Valid<AdminPassword>,
) -> laravel::Result<Redirect> {
    if form.password != form.password_confirmation {
        invalid!(password_confirmation => "Konfirmasi password tidak cocok.");
    }

    if form.password.len() < 8 {
        invalid!(password => "Password admin minimal 8 karakter.");
    }

    let ok = mysql::change_admin_password(&form.password).await;
    tracing::info!(actor = %actor(&session), ok, "db admin password change");

    match ok {
        true => Ok(Redirect::back().with(
            "status",
            "Password admin database diubah. Aplikasi yang memakai password root lama perlu diperbarui.",
        )),
        false => invalid!(password => "Perubahan password admin gagal."),
    }
}

pub async fn test_connection(session: Session) -> laravel::Result<Redirect> {
    let result = mysql::ping().await;
    tracing::info!(actor = %actor(&session), result, "db connection test");

    Ok(Redirect::back().with("status", format!("Tes koneksi: {result}")))
}

#[laravel::input]
#[validate(anyone)]
pub struct BackupDatabase {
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
    let name = form.name.trim().to_string();

    if mysql::SYSTEM_DATABASES.contains(&name.as_str()) {
        return Ok(Json(BackupResponse {
            started: false,
            name: None,
            message: "Database sistem tidak perlu dibackup dari panel.".to_string(),
        }));
    }

    let exists = mysql::databases().await.iter().any(|db| db.name == name);

    if !exists {
        return Ok(Json(BackupResponse {
            started: false,
            name: None,
            message: "Database tidak ditemukan.".to_string(),
        }));
    }

    let started_name = mysql::start_dump(&name).await;
    tracing::info!(actor = %actor(&session), database = %name, started = started_name.is_some(), "db backup start");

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

    if !mysql::valid_dump_name(&name) {
        return EventStream::channel(async move |_| Ok(()));
    }

    let path = std::path::Path::new(mysql::DUMP_DIR).join(format!("{name}.log"));
    let pid_path = std::path::Path::new(mysql::DUMP_DIR).join(format!("{name}.pid"));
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
    let Some(path) = mysql::dump_path(&name) else {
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
    let ok = mysql::delete_dump(&name);

    tracing::info!(actor = %actor(&session), file = %name, ok, "db backup delete");

    match ok {
        true => Ok(Redirect::back().with("status", format!("Backup {name} dihapus."))),
        false => invalid!(name => "Penghapusan backup gagal."),
    }
}
