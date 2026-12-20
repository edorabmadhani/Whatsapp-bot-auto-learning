use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sesi_latihan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("mode").default("latihan");
            table.string("topik").nullable();
            table.string("status").default("berjalan");
            table.float("skor").nullable();
            table.boolean("lulus").nullable();
            table.text("ringkasan_juri").nullable();
            table.integer("jumlah_giliran").default(5);
            table.timestamp("dibuat_pada");
            table.timestamp("selesai_pada").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("pesan_latihan", |table| {
            table.id();
            table.foreign_id("sesi_id").references("sesi_latihan").cascade_on_delete();
            table.string("peran");
            table.text("isi");
            table.float("skor_giliran").nullable();
            table.timestamp("waktu");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("usulan_bank", |table| {
            table.id();
            table.foreign_id("sesi_id").references("sesi_latihan").cascade_on_delete();
            table.text("pemicu");
            table.text("jawaban");
            table.string("kata_unit").nullable();
            table.string("status").default("menunggu");
            table.foreign_id("bank_jawaban_id").nullable().references("bank_jawaban").null_on_delete();
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
