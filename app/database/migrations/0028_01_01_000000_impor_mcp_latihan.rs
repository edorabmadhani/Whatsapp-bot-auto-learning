use laravel::db::AnyTransaction;

/// Impor massal lewat MCP (perintah pemilik 2026-12-05, kendala migrasi
/// data dari sistem lama/OSC): kolom `id_sumber` pada tabel-tabel latihan
/// yang bisa diimpor — sesi_latihan (skenario + nilai ujian), pesan_latihan
/// (riwayat), usulan_bank (koreksi). Indeks unik parsial per lingkup
/// (usaha untuk sesi; sesi untuk pesan & usulan) membuat impor ULANG
/// bersifat idempoten: migrator aman menjalankan batch yang sama dua kali,
/// duplikat dilewati/ditimpa menurut mode, bukan diduplikat. Baris lama
/// (bukan hasil impor) punya id_sumber NULL dan tidak terpengaruh.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sesi_latihan", |table| {
            table.string("id_sumber").nullable();
        })
        .await?;
    tx.schema()
        .alter("pesan_latihan", |table| {
            table.string("id_sumber").nullable();
        })
        .await?;
    tx.schema()
        .alter("usulan_bank", |table| {
            table.string("id_sumber").nullable();
        })
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX sesi_latihan_usaha_id_sumber_unique \
         ON sesi_latihan (usaha_id, id_sumber) WHERE id_sumber IS NOT NULL",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX pesan_latihan_sesi_id_sumber_unique \
         ON pesan_latihan (sesi_id, id_sumber) WHERE id_sumber IS NOT NULL",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE UNIQUE INDEX usulan_bank_sesi_id_sumber_unique \
         ON usulan_bank (sesi_id, id_sumber) WHERE id_sumber IS NOT NULL",
    )
    .statement()
    .await?;
    Ok(())
}
