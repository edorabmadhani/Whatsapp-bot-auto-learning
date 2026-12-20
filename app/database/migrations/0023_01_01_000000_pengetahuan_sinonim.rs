use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dokumen_pengetahuan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("nama");
            table.string("nama_file");
            table.string("tipe");
            table.integer("ukuran").default(0);
            table.string("hash_isi");
            table.string("status").default("antre");
            table.text("alasan_gagal").nullable();
            table.integer("jumlah_potongan").default(0);
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("potongan_dokumen", |table| {
            table.id();
            table
                .foreign_id("dokumen_id")
                .references("dokumen_pengetahuan")
                .cascade_on_delete();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.integer("urutan").default(0);
            table.string("judul_seksi").nullable();
            table.text("isi");
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    // Indeks teks penuh: baris FTS menunjuk potongan (rowid = id potongan);
    // usaha_id/dokumen_id UNINDEXED agar saringan isolasi per usaha bisa
    // ditegakkan di dalam kueri MATCH yang sama.
    tx.query(
        "CREATE VIRTUAL TABLE potongan_dokumen_fts USING fts5(\
            isi, judul_seksi, \
            usaha_id UNINDEXED, dokumen_id UNINDEXED, potongan_id UNINDEXED, \
            tokenize = 'unicode61 remove_diacritics 1')",
    )
    .statement()
    .await?;
    tx.schema()
        .create("grup_sinonim", |table| {
            table.id();
            // NULL = kamus dasar global (terkunci, tidak bisa diubah API).
            table.foreign_id("usaha_id").nullable().references("usaha").cascade_on_delete();
            table.string("label");
            table.text("kata");
            table.text("varian_typo").nullable();
            table.string("sumber").default("manual");
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("kata_kamus", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("kata");
            table.integer("frekuensi_dokumen").default(0);
            table.integer("frekuensi_chat").default(0);
            table.boolean("punya_grup").default(false);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("pertanyaan_tak_terjawab", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.text("teks");
            table.string("kunci");
            table.string("sumber").default("live");
            table.integer("jumlah_kejadian").default(1);
            table.string("status").default("baru");
            table.string("saran_typo").nullable();
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("usulan_sinonim", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("label");
            table.text("kata");
            table.string("sumber").default("ai_sapu");
            table.foreign_id("sesi_id").nullable().references("sesi_latihan").null_on_delete();
            table.string("status").default("menunggu");
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
