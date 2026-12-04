use laravel::console::{Console, command};

use crate::models::KoneksiKirim;

/// Tarik pesan masuk dari Kirim untuk semua koneksi (cadangan webhook).
/// Ringkasan hanya memuat hitungan — nomor pelanggan tidak pernah dicetak.
#[command("kirim:sinkron")]
pub async fn kirim_sinkron(console: &mut Console) -> laravel::Result<()> {
    let semua = KoneksiKirim::query().get().await?;
    let mut total = 0usize;
    for k in &semua {
        match crate::percakapan::sinkron_koneksi(k).await {
            Ok(n) => total += n,
            Err(e) => console.line(format!("koneksi {}: gagal ({e})", k.id)),
        }
    }
    console.line(format!("sinkron selesai: {total} pesan baru dari {} koneksi", semua.len()));
    Ok(())
}
