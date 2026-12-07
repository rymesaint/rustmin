use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("panel_users", |table| {
            table.id();
            table.string("username").unique();
            table.string("name");
            table.string("role");
            table.timestamp("last_login_at").nullable();
            table.timestamps();
        })
        .await
}
