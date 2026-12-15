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

    crate::kuota::catat_masuk(percakapan.usaha_id).await;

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

/// Impor + jalankan mesin auto-reply bila pesan benar-benar baru.
/// Inilah pintu bersama ketiga jalur masuk (webhook Kirim, sinkron Kirim,
/// endpoint internal gateway). Pesan grup dan pesan dari nomor sendiri
/// tidak pernah memicu auto-reply di Rencana 4.
pub async fn proses_masuk_baru(
    nomor: &Nomor,
    masuk: &PesanMasuk,
    id_eksternal: Option<&str>,
    nama_kontak: Option<&str>,
) -> laravel::Result<bool> {
    let baru = impor(nomor, masuk, id_eksternal, nama_kontak).await?;
    if let Some((percakapan, pesan)) = pesan_untuk_dibalas(nomor, masuk, baru).await {
        crate::autoreply::proses(nomor, &percakapan, &pesan).await;
    }
    Ok(baru)
}

/// Sama dengan [`proses_masuk_baru`], tetapi auto-reply jalan di latar.
/// Untuk webhook Kirim: Kirim memutus kiriman yang tidak dijawab 2xx dalam
/// 10 detik, sedangkan balasan AI bisa lebih lama. Request yang diputus ikut
/// membatalkan auto-reply di tengah jalan (tanpa balasan, tanpa log), dan
/// kiriman ulang Kirim dianggap duplikat, jadi pelanggan tidak pernah dibalas.
/// `laravel::task::background` membawa cakupan aplikasi (koneksi DB), dan
/// server menunggunya saat shutdown.
pub async fn proses_masuk_baru_latar(
    nomor: &Nomor,
    masuk: &PesanMasuk,
    id_eksternal: Option<&str>,
    nama_kontak: Option<&str>,
) -> laravel::Result<bool> {
    let baru = impor(nomor, masuk, id_eksternal, nama_kontak).await?;
    if let Some((percakapan, pesan)) = pesan_untuk_dibalas(nomor, masuk, baru).await {
        let nomor_id = nomor.id;
        laravel::task::background(async move {
            if let Some(nomor) = Nomor::find(nomor_id).await? {
                crate::autoreply::proses(&nomor, &percakapan, &pesan).await;
            }
            Ok(())
        })?;
    }
    Ok(baru)
}

/// Percakapan + pesan masuk terakhir yang perlu masuk mesin auto-reply, atau
/// `None` bila pesan duplikat, pesan grup, atau dari nomor sendiri.
async fn pesan_untuk_dibalas(nomor: &Nomor, masuk: &PesanMasuk, baru: bool) -> Option<(Percakapan, Pesan)> {
    if !baru || masuk.grup || masuk.pengirim == nomor.nomor {
        return None;
    }
    let percakapan = Percakapan::query()
        .filter(Percakapan::nomor_id.eq(nomor.id) & Percakapan::kontak.eq(masuk.pengirim.as_str()))
        .first()
        .await
        .ok()??;
    let pesan = Pesan::query()
        .filter(Pesan::percakapan_id.eq(percakapan.id) & Pesan::arah.eq("masuk"))
        .order_by(Pesan::id.desc())
        .first()
        .await
        .ok()??;
    Some((percakapan, pesan))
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
    crate::kuota::catat_keluar(percakapan.usaha_id).await;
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

// ---------- Sinkronisasi dari Kirim (cadangan webhook, PRD §7) ----------

fn ambil_str(v: &serde_json::Value, kunci: &[&str]) -> Option<String> {
    kunci
        .iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect())
}

fn ambil_teks(v: &serde_json::Value, kunci: &[&str]) -> Option<String> {
    kunci
        .iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn ambil_waktu(v: &serde_json::Value, kunci: &[&str]) -> Option<i64> {
    kunci.iter().find_map(|k| {
        let x = v.get(*k)?;
        x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))
    })
}

/// Normalisasi satu pesan mentah Kirim → (PesanMasuk, id eksternal, nama kontak).
fn normalisasi_pesan(
    nomor_id: u64,
    kontak: &str,
    nama: Option<&str>,
    m: &serde_json::Value,
) -> Option<(PesanMasuk, Option<String>, Option<String>)> {
    let teks = m
        .get("text")
        .and_then(|t| t.get("body"))
        .and_then(|x| x.as_str())
        .map(str::to_owned)
        .or_else(|| ambil_teks(m, &["text", "body", "isi", "caption"]));
    let media = ["image", "document", "audio", "video", "sticker"]
        .iter()
        .find_map(|k| m.get(*k).map(|v| serde_json::json!({ *k: v })));
    if teks.is_none() && media.is_none() {
        return None;
    }
    let waktu = ambil_waktu(m, &["timestamp", "waktu", "created_at"])
        .unwrap_or_else(|| laravel::now().timestamp().as_second());
    let id = ambil_teks(m, &["id", "message_id", "wamid"]);
    Some((
        PesanMasuk {
            nomor_id,
            pengirim: kontak.to_owned(),
            grup: false,
            grup_id: None,
            teks,
            media,
            waktu,
        },
        id,
        nama.map(str::to_owned),
    ))
}

/// Impor semua pesan masuk dari GET /conversations satu koneksi.
/// Mengembalikan jumlah pesan yang benar-benar baru.
pub async fn sinkron_koneksi(k: &crate::models::KoneksiKirim) -> laravel::Result<usize> {
    let semua_nomor = Nomor::sinkron_koneksi(k).await?;
    let Some(bawaan) = semua_nomor.first() else {
        return Ok(0);
    };
    let klien = crate::kirim::KlienKirim::baru(&k.api_key);
    let daftar = klien
        .daftar_percakapan()
        .await
        .map_err(|_| laravel::Error::msg("Kirim tidak bisa dihubungi saat sinkron"))?;

    let mut baru = 0usize;
    for conv in &daftar {
        let Some(kontak) = ambil_str(conv, &["wa_id", "kontak", "phone", "contact", "from"]) else {
            continue;
        };
        if kontak.is_empty() || semua_nomor.iter().any(|n| n.nomor == kontak) {
            continue;
        }
        // Workspace multi-nomor: percakapan milik nomor `phone_number_id`-nya.
        // phone_number_id yang belum dikenal dilewati (bukan dialihkan ke
        // nomor bawaan) supaya balasan tidak keluar dari nomor yang salah;
        // sinkron berikutnya mengimpornya setelah `/me` memperbarui daftar.
        let nomor = match ambil_teks(conv, &["phone_number_id"]) {
            Some(pnid) => match k
                .nomor_untuk_phone_number_id(&pnid)
                .and_then(|no| semua_nomor.iter().find(|n| n.nomor == no))
            {
                Some(n) => n,
                None if semua_nomor.len() == 1 && k.phone_number_id_untuk(&bawaan.nomor).is_none() => bawaan,
                None => continue,
            },
            // Tanpa phone_number_id, pemilik percakapan hanya pasti bila
            // koneksi punya satu nomor.
            None if semua_nomor.len() == 1 => bawaan,
            None => continue,
        };
        let nama = ambil_teks(conv, &["nama", "name", "profile_name"]);

        // Bentuk A: ada daftar "messages". Bentuk B: hanya pesan terakhir.
        let mut kandidat: Vec<&serde_json::Value> = Vec::new();
        if let Some(arr) = conv.get("messages").and_then(|m| m.as_array()) {
            kandidat.extend(arr.iter());
        }
        if let Some(terakhir) = conv.get("last_message").or_else(|| conv.get("pesan_terakhir")) {
            kandidat.push(terakhir);
        }
        if kandidat.is_empty() {
            // Percakapan itu sendiri mungkin sekaligus pesan terakhirnya.
            kandidat.push(conv);
        }

        for m in kandidat {
            // Lewati pesan keluar bila arahnya ditandai.
            let arah = ambil_teks(m, &["arah", "direction", "from_me"]);
            if arah.as_deref() == Some("keluar") || arah.as_deref() == Some("outbound") {
                continue;
            }
            if let Some((masuk, id, nama_k)) = normalisasi_pesan(nomor.id, &kontak, nama.as_deref(), m) {
                if proses_masuk_baru(nomor, &masuk, id.as_deref(), nama_k.as_deref()).await? {
                    baru += 1;
                }
            }
        }
    }
    Ok(baru)
}
