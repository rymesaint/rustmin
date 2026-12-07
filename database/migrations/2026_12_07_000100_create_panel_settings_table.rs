use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("panel_settings", |table| {
            table.id();
            table.string("key").unique();
            table.text("value");
            table.timestamps();
        })
        .await
}
