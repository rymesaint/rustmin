use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("virtual_servers", |table| {
            table.string("webserver").default("nginx");
        })
        .await
}
