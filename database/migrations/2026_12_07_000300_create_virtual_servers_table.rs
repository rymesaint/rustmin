use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("virtual_servers", |table| {
            table.id();
            table.string("domain").unique();
            table.string("username");
            table.string("server_type");
            table.string("parent_domain").nullable();
            table.string("target_domain").nullable();
            table.string("pool_id");
            table.string("home");
            table.string("html_dir");
            table.string("ip_address").default("");
            table.string("features").default("");
            table.string("description").default("");
            table.string("php_version").default("8.4");
            table.string("php_mode").default("fpm");
            table.string("fpm_mode").default("dynamic");
            table.text("php_ini").default("");
            table.boolean("php_log_enabled").default(false);
            table.boolean("ssl_enabled").default(false);
            table.string("ssl_expiry").nullable();
            table.boolean("disabled").default(false);
            table.timestamps();
        })
        .await
}
