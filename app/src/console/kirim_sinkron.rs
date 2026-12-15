use laravel::console::{Console, command};

use laravel::model::update;

use crate::kirim::KlienKirim;
use crate::models::{KoneksiKirim, Nomor};

/// Baca `/me` lalu simpan daftar nomor workspace dan selaraskan baris nomor
/// official. Jalan di SETIAP sinkron (bukan hanya saat daftar masih NULL):
/// nomor yang ditambahkan di Kirim belakangan harus muncul sendiri tanpa
/// pemilik menyimpan ulang API key. Ok(true) = daftar berubah.
async fn lengkapi_daftar(k: &mut KoneksiKirim) -> laravel::Result<bool> {
    let profil = KlienKirim::baru(&k.api_key)
        .saya()
        .await
        .map_err(|_| laravel::Error::msg("Kirim /me gagal"))?;
    if profil.nomor != k.nomor {
        return Err(laravel::Error::msg("nomor utama Kirim berubah; simpan ulang API key"));
    }
    let daftar = profil.daftar_json();
    let berubah = k.daftar_nomor.as_deref() != Some(daftar.as_str());
    if berubah {
        update!(k { daftar_nomor: Some(daftar) }).await?;
    }
    Nomor::sinkron_koneksi(k).await?;
    Ok(berubah)
}

/// Tarik pesan masuk dari Kirim untuk semua koneksi (cadangan webhook).
/// Ringkasan hanya memuat hitungan — nomor pelanggan tidak pernah dicetak.
#[command("kirim:sinkron")]
pub async fn kirim_sinkron(console: &mut Console) -> laravel::Result<()> {
    let mut semua = KoneksiKirim::query().get().await?;
    for k in semua.iter_mut() {
        match lengkapi_daftar(k).await {
            Ok(true) => console.line(format!("koneksi {}: daftar nomor diperbarui ({} nomor)", k.id, k.nomor_list().len())),
            Ok(false) => {}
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
