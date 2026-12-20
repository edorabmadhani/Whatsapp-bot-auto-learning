use laravel::db::AnyTransaction;

/// Nomor multi-usaha (perintah pemilik 2026-12-05): satu nomor boleh
/// ditempel ke BANYAK usaha sekaligus (panel: multi-select + "Pilih
/// semua"). Routing yang dipilih pemilik: GABUNG PENGETAHUAN — bank,
/// dokumen, dan sinonim dicari lintas semua usaha yang ditempel,
/// sedangkan persona + pengaturan non-pengetahuan mengikuti usaha
/// UTAMA (primary).
///
/// `nomor_usaha` adalah sumber kebenaran untuk HIMPUNAN tempelan;
/// `nomor.usaha_id` tetap dipertahankan sebagai CERMIN usaha utama
/// (percakapan, auto-reply, dan laporan grup sudah memperlakukannya
/// sebagai primary). Lapisan API menjaga keduanya konsisten dalam satu
/// transaksi (lihat `Nomor::tetapkan_usaha`). Tepat satu baris
/// `utama = 1` per nomor ditegakkan di lapisan API.
///
/// Backfill: setiap nomor yang sudah punya usaha_id menjadi satu baris
/// pivot dengan utama = 1 — perilaku lama tidak berubah sama sekali.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("nomor_usaha", |table| {
            table.id();
            table.foreign_id("nomor_id").references("nomor").cascade_on_delete();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.boolean("utama").default(false);
            table.timestamps();
            table.unique(["nomor_id", "usaha_id"]);
        })
        .await?;
    tx.query(
        "INSERT INTO nomor_usaha (nomor_id, usaha_id, utama, created_at, updated_at) \
         SELECT id, usaha_id, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP \
         FROM nomor WHERE usaha_id IS NOT NULL",
    )
    .statement()
    .await?;
    Ok(())
}
