use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("template_pesan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("nama");
            table.string("bahasa").default("id");
            table.text("isi");
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
            table.unique(["usaha_id", "nama", "bahasa"]);
        })
        .await
}
