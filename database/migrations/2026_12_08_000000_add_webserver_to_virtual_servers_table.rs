use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("virtual_servers", |table| {
            table.string("webserver").default("nginx");
        })
        .await
}
