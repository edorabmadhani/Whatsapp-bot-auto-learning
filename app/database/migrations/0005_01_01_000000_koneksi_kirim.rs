use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("koneksi_kirim", |table| {
            table.id();
            table.string("nomor").unique();
            table.text("api_key");
            table.text("webhook_secret");
            table.text("cakupan");
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
