use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("serah_terima", |table| {
            table.id();
            table.foreign_id("percakapan_id").references("percakapan").cascade_on_delete();
            table.string("alasan");
            table.string("kata_pemicu").nullable();
            table.timestamp("waktu");
            table.timestamp("diberitahu_pada").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("log_autoreply", |table| {
            table.id();
            table.foreign_id("percakapan_id").references("percakapan").cascade_on_delete();
            table.foreign_id("pesan_id").nullable().references("pesan").null_on_delete();
            table.string("keputusan");
            table.text("alasan");
            table.float("skor_bank").nullable();
            table.timestamp("waktu");
            table.timestamps();
        })
        .await
}
