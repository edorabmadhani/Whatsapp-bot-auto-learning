//! Layanan percakapan: impor pesan masuk (dipakai webhook Kirim DAN
//! `kirim:sinkron` — dedupe-nya satu, di sini) dan kirim pesan keluar.

use laravel::model::{create, update};

use crate::jalur::{GalatKirimPesan, PesanMasuk};
use crate::models::percakapan::dari_epoch;
use crate::models::{Nomor, Percakapan, Pesan};

pub async fn cari_atau_buat(nomor: &Nomor, kontak: &str) -> laravel::Result<Percakapan> {
    if let Some(p) = Percakapan::query()
        .filter(Percakapan::nomor_id.eq(nomor.id) & Percakapan::kontak.eq(kontak))
        .first()
        .await?
    {
        return Ok(p);
    }
    create!(Percakapan {
        nomor_id: nomor.id,
        usaha_id: nomor.usaha_id,
        kontak: kontak,
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
}

/// Impor satu pesan masuk. Mengembalikan `true` bila pesan benar-benar baru;
/// duplikat (id eksternal sama) dilewati dan mengembalikan `false`.
pub async fn impor(
    nomor: &Nomor,
    masuk: &PesanMasuk,
    id_eksternal: Option<&str>,
    nama_kontak: Option<&str>,
) -> laravel::Result<bool> {
    if masuk.grup {
        // Jalur official tidak punya grup; payload grup diabaikan di Rencana 2.
        return Ok(false);
    }
    if let Some(id) = id_eksternal {
        let sudah = Pesan::first_where(Pesan::id_eksternal.eq(id)).await?;
        if sudah.is_some() {
            return Ok(false);
        }
    }

    let mut percakapan = cari_atau_buat(nomor, &masuk.pengirim).await?;

    let media = masuk
        .media
        .as_ref()
        .map(|m| serde_json::to_string(m).unwrap_or_default());
    create!(Pesan {
        percakapan_id: percakapan.id,
        arah: "masuk",
        isi: masuk.teks.as_deref(),
        media: media.as_deref(),
        id_eksternal: id_eksternal,
        waktu: dari_epoch(masuk.waktu),
        dibuat_pada: laravel::now(),
    })
    .await?;

    let waktu = dari_epoch(masuk.waktu);
    let jendela = dari_epoch(masuk.waktu + 24 * 3600);
    let nama = nama_kontak.map(str::to_owned).or_else(|| percakapan.nama_kontak.clone());
    update!(percakapan {
        terakhir_masuk_pada: Some(waktu),
        terakhir_pesan_pada: Some(waktu),
        jendela_kedaluwarsa_pada: Some(jendela),
        nama_kontak: nama.as_deref(),
    })
    .await?;

    Ok(true)
}

/// Simpan pesan keluar yang baru terkirim dan majukan penanda percakapan.
pub async fn simpan_keluar(
    percakapan: &Percakapan,
    isi: &str,
    id_eksternal: &str,
) -> laravel::Result<Pesan> {
    let pesan = create!(Pesan {
        percakapan_id: percakapan.id,
        arah: "keluar",
        isi: Some(isi),
        id_eksternal: if id_eksternal.is_empty() { None } else { Some(id_eksternal) },
        waktu: laravel::now(),
        dibuat_pada: laravel::now(),
    })
    .await?;
    let mut p = Percakapan::find(percakapan.id).await?.unwrap_or_else(|| percakapan.clone());
    let tstamp = crate::models::percakapan::dari_epoch(laravel::now().timestamp().as_second());
    update!(p { terakhir_pesan_pada: Some(tstamp) }).await?;
    Ok(pesan)
}

/// Balas teks ke satu percakapan lewat kontrak jalur.
pub async fn balas_teks(
    percakapan: &Percakapan,
    nomor: &Nomor,
    isi: &str,
) -> Result<Pesan, GalatKirimPesan> {
    // Nomor unofficial tidak punya jendela; jendela hanya menahan official.
    let terbuka = !nomor.official() || percakapan.jendela_terbuka();
    let idempotensi = laravel::str::random(32);
    let id_eksternal =
        crate::jalur::kirim_pesan(nomor, &percakapan.kontak, isi, terbuka, &idempotensi).await?;
    simpan_keluar(percakapan, isi, &id_eksternal)
        .await
        .map_err(|_| GalatKirimPesan::Lain("Pesan terkirim tapi gagal disimpan".into()))
}

/// Balas dengan template (boleh di luar jendela).
pub async fn balas_template(
    percakapan: &Percakapan,
    nomor: &Nomor,
    template: &crate::models::TemplatePesan,
    parameter: &[String],
) -> Result<Pesan, GalatKirimPesan> {
    let idempotensi = laravel::str::random(32);
    let id_eksternal =
        crate::jalur::kirim_template(nomor, &percakapan.kontak, template, parameter, &idempotensi)
            .await?;
    let isi = template.render(parameter);
    simpan_keluar(percakapan, &isi, &id_eksternal)
        .await
        .map_err(|_| GalatKirimPesan::Lain("Template terkirim tapi gagal disimpan".into()))
}
