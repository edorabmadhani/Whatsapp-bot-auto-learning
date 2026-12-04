use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("nomor", |table| {
            table.id();
            table.string("nomor").unique();
            table.string("jalur");
            table.foreign_id("usaha_id").nullable().references("usaha").null_on_delete();
            table
                .foreign_id("koneksi_kirim_id")
                .nullable()
                .unique()
                .references("koneksi_kirim")
                .null_on_delete();
            table.string("label").nullable();
            table.boolean("dipakai_sistem_lama").default(false);
            table.boolean("auto_reply").default(false);
            table.string("status").default("belum-terhubung");
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
