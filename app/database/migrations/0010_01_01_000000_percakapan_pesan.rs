use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("percakapan", |table| {
            table.id();
            table.foreign_id("nomor_id").references("nomor").cascade_on_delete();
            table.foreign_id("usaha_id").nullable().references("usaha").null_on_delete();
            table.string("kontak");
            table.string("nama_kontak").nullable();
            table.timestamp("terakhir_masuk_pada").nullable();
            table.timestamp("terakhir_pesan_pada").nullable();
            table.timestamp("jendela_kedaluwarsa_pada").nullable();
            table.string("status_bot").default("aktif");
            table.timestamp("dibuat_pada");
            table.timestamps();
            table.unique(["nomor_id", "kontak"]);
        })
        .await?;
    tx.schema()
        .create("pesan", |table| {
            table.id();
            table.foreign_id("percakapan_id").references("percakapan").cascade_on_delete();
            table.string("arah");
            table.text("isi").nullable();
            table.text("media").nullable();
            table.string("id_eksternal").nullable().unique();
            table.timestamp("waktu");
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
