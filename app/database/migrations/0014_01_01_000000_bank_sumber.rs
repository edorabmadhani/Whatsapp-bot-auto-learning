use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bank_jawaban", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.text("pemicu");
            table.text("jawaban");
            table.string("kata_unit").nullable();
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("sumber_data", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("nama");
            table.string("jenis").default("http");
            table.string("url");
            table.text("token").nullable();
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
