use laravel::db::AnyTransaction;

/// Keputusan pemilik 2026-12-05: satu nomor boleh terdaftar di DUA jalur
/// sekaligus — baris official (Kirim) dan baris unofficial (Baileys sebagai
/// linked device terpisah) untuk nomor yang sama. Indeks unik lama hanya
/// pada kolom `nomor` melarang itu; ganti dengan unik komposit
/// (nomor, jalur) — duplikat di jalur yang sama tetap tertolak.
///
/// Sengaja SQL mentah (bukan schema alter): alter membangun ulang tabel dan
/// menjalankan cek FK menyeluruh, yang gagal oleh SATU baris yatim lama di
/// log_error (nomor_id menunjuk nomor yang sudah dihapus jauh sebelum
/// migrasi ini). DROP/CREATE INDEX murni operasi indeks — tidak menyentuh
/// baris mana pun.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("DROP INDEX nomor_nomor_unique").statement().await?;
    tx.query("CREATE UNIQUE INDEX nomor_nomor_jalur_unique ON nomor (nomor, jalur)")
        .statement()
        .await?;
    Ok(())
}
