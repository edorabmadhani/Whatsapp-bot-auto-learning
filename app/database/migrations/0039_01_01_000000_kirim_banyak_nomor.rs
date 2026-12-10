use laravel::db::AnyTransaction;

/// Satu API key Kirim bisa membawa beberapa nomor official (`/me` →
/// `data.phones`). Indeks unik nomor(koneksi_kirim_id) dari 0008 melarang
/// itu, jadi dibuang dan diganti indeks biasa. `daftar_nomor` menyimpan
/// daftar nomor koneksi (JSON) agar GET /api/nomor tidak memanggil Kirim;
/// NULL = belum diketahui, diisi ulang oleh `kirim:sinkron` atau saat key
/// disimpan ulang.
///
/// SQL mentah seperti 0032: alter schema membangun ulang tabel dan cek FK
/// menyeluruh gagal oleh baris yatim lama.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("DROP INDEX nomor_koneksi_kirim_id_unique").statement().await?;
    tx.query("CREATE INDEX nomor_koneksi_kirim_id_index ON nomor (koneksi_kirim_id)")
        .statement()
        .await?;
    tx.query("ALTER TABLE koneksi_kirim ADD COLUMN daftar_nomor TEXT NULL")
        .statement()
        .await?;
    Ok(())
}
