use laravel::console::{Console, command};

use laravel::model::update;

use crate::kirim::KlienKirim;
use crate::models::{KoneksiKirim, Nomor};

/// Koneksi dari sebelum migrasi 0039 belum tahu nomor tambahannya: baca
/// `/me` sekali, simpan daftarnya, lalu buat baris nomor official.
async fn lengkapi_daftar(k: &mut KoneksiKirim) -> laravel::Result<()> {
    let profil = KlienKirim::baru(&k.api_key)
        .saya()
        .await
        .map_err(|_| laravel::Error::msg("Kirim /me gagal"))?;
    if profil.nomor != k.nomor {
        return Err(laravel::Error::msg("nomor utama Kirim berubah; simpan ulang API key"));
    }
    let daftar = profil.daftar_json();
    update!(k { daftar_nomor: Some(daftar) }).await?;
    Nomor::sinkron_koneksi(k).await?;
    Ok(())
}

/// Tarik pesan masuk dari Kirim untuk semua koneksi (cadangan webhook).
/// Ringkasan hanya memuat hitungan — nomor pelanggan tidak pernah dicetak.
#[command("kirim:sinkron")]
pub async fn kirim_sinkron(console: &mut Console) -> laravel::Result<()> {
    let mut semua = KoneksiKirim::query().get().await?;
    for k in semua.iter_mut().filter(|k| k.daftar_nomor.is_none()) {
        match lengkapi_daftar(k).await {
            Ok(()) => console.line(format!("koneksi {}: daftar nomor dilengkapi ({} nomor)", k.id, k.nomor_list().len())),
            Err(e) => console.line(format!("koneksi {}: daftar nomor belum bisa dibaca ({e})", k.id)),
        }
    }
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
