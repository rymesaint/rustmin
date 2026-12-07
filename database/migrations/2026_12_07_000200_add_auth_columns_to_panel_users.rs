use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("panel_users", |table| {
            table.string("password_hash").nullable();
            table.text("totp_secret").nullable();
            table.boolean("totp_enabled").default(false);
            table.text("totp_recovery_hashes").nullable();
        })
        .await
}
