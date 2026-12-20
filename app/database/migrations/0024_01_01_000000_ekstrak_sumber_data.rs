use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Antrean usulan fakta hasil ekstrak AI dari dokumen. Tidak ada fakta
    // yang menjadi resmi tanpa persetujuan pemilik.
    tx.schema()
        .create("usulan_sumber_data", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table
                .foreign_id("dokumen_id")
                .references("dokumen_pengetahuan")
                .cascade_on_delete();
            table
                .foreign_id("potongan_id")
                .nullable()
                .references("potongan_dokumen")
                .null_on_delete();
            table.string("kunci");
            table.string("label");
            table.text("nilai");
            table.text("kutipan_sumber");
            // false = kutipan tidak ditemukan verbatim di dokumen (AI
            // mungkin mengarang) — ditandai jelas di antrean, tidak lolos
            // diam-diam.
            table.boolean("kutipan_valid").default(true);
            table.text("fokus").nullable();
            table.string("status").default("menunggu");
            table.timestamp("dibuat_pada");
            table.timestamp("diputuskan_pada").nullable();
            table.timestamps();
        })
        .await?;
    // Fakta resmi hasil persetujuan. Tersimpan di bawah satu sumber_data
    // internal per usaha (jenis "dokumen") dan diatasi lewat mekanisme
    // placeholder yang sama (sumber::ambil_nilai).
    tx.schema()
        .create("fakta_sumber_data", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table
                .foreign_id("sumber_data_id")
                .references("sumber_data")
                .cascade_on_delete();
            table.string("kunci");
            table.string("label");
            table.text("nilai");
            table
                .foreign_id("dokumen_id")
                .nullable()
                .references("dokumen_pengetahuan")
                .null_on_delete();
            table
                .foreign_id("potongan_id")
                .nullable()
                .references("potongan_dokumen")
                .null_on_delete();
            table.text("kutipan_sumber").nullable();
            table.boolean("perlu_ditinjau").default(false);
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    tx.query("CREATE UNIQUE INDEX fakta_sumber_data_usaha_kunci ON fakta_sumber_data (usaha_id, kunci)")
        .statement()
        .await?;
    Ok(())
}
