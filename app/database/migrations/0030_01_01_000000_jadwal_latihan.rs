use laravel::db::AnyTransaction;

/// Jadwal Latihan 24 Jam (perintah pemilik 2026-12-05): sesi latihan/ujian
/// berjalan otomatis terjadwal tanpa menekan Mulai Sesi. `jadwal_latihan`
/// menyimpan pola (interval tiap N jam atau harian pada jam WIB), status
/// aktif, dan cap waktu jalan terakhir/berikutnya (epoch UTC di kolom
/// timestamp seperti tabel lain). `sesi_latihan.jadwal_id` menandai sesi
/// yang dibuat jadwal (NULL = manual/impor) untuk lencana panel.
/// `kegagalan_beruntun` + `sesi_dievaluasi_id` mendukung peringatan
/// 3 kegagalan beruntun tanpa mengulang evaluasi sesi yang sama.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("jadwal_latihan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("mode").default("latihan");
            table.string("topik").nullable();
            table.integer("jumlah_giliran").default(5);
            table.string("jenis").default("interval");
            table.integer("interval_jam").nullable();
            table.string("jam_harian").nullable();
            table.boolean("aktif").default(true);
            table.timestamp("terakhir_jalan_pada").nullable();
            table.timestamp("berikutnya_jalan_pada").nullable();
            table.integer("kegagalan_beruntun").default(0);
            table.big_integer("sesi_dievaluasi_id").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .alter("sesi_latihan", |table| {
            table.big_integer("jadwal_id").nullable();
        })
        .await
}
