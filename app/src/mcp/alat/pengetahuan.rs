//! Tool MCP pengetahuan & sinonim: baca `pengetahuan_cari` +
//! `sinonim_daftar`; ubah `tambah_sinonim`, `tambah_dokumen`,
//! `hapus_dokumen` (alasan wajib, ditegakkan di dalam tool — pola yang
//! sama dengan tool ubah lain; jejak dicatat handler MCP).

use laravel::model::create;
use serde_json::{Value, json};

use crate::models::{DokumenPengetahuan, Usaha};
use crate::pengetahuan;

fn galat(pesan: &str) -> laravel::Error {
    laravel::Error::msg(pesan.to_owned())
}

fn arg_u64(arg: &Value, kunci: &str) -> laravel::Result<u64> {
    arg.get(kunci)
        .and_then(Value::as_u64)
        .ok_or_else(|| galat(&format!("argumen {kunci} wajib berupa angka")))
}

fn arg_str<'a>(arg: &'a Value, kunci: &str) -> Option<&'a str> {
    arg.get(kunci)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn wajib_alasan(arg: &Value) -> laravel::Result<()> {
    if arg_str(arg, "alasan").is_some() {
        Ok(())
    } else {
        Err(galat("argumen alasan wajib diisi untuk tool ini"))
    }
}

async fn wajib_usaha(usaha_id: u64) -> laravel::Result<Usaha> {
    Usaha::find(usaha_id)
        .await?
        .ok_or_else(|| galat("usaha tidak ditemukan"))
}

// ---------------- Baca ----------------

pub async fn pengetahuan_cari(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let kueri = arg_str(&arg, "kueri").ok_or_else(|| galat("argumen kueri wajib diisi"))?;
    let hasil = pengetahuan::cari(usaha_id, kueri, 6).await;
    Ok(json!({
        "potongan": hasil
            .iter()
            .map(|h| json!({
                "dokumen": h.nama_dokumen, "dokumen_id": h.dokumen_id,
                "seksi": h.judul_seksi, "isi": h.isi, "skor": h.skor,
            }))
            .collect::<Vec<_>>(),
    }))
}

pub async fn sinonim_daftar(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg.get("usaha_id").and_then(Value::as_u64);
    let mut grup = Vec::new();
    match usaha_id {
        Some(uid) => {
            wajib_usaha(uid).await?;
            for g in pengetahuan::semua_grup(uid).await {
                grup.push(json!({
                    "id": g.id, "usaha_id": g.usaha_id, "label": g.label,
                    "kata": g.daftar_kata(), "varian_typo": g.daftar_varian(),
                    "sumber": g.sumber, "aktif": g.aktif,
                }));
            }
        }
        None => {
            pengetahuan::pastikan_kamus_dasar().await;
            let global = crate::models::GrupSinonim::query()
                .filter(crate::models::GrupSinonim::usaha_id.is_null())
                .get()
                .await?;
            for g in &global {
                grup.push(json!({
                    "id": g.id, "usaha_id": g.usaha_id, "label": g.label,
                    "kata": g.daftar_kata(), "varian_typo": g.daftar_varian(),
                    "sumber": g.sumber, "aktif": g.aktif,
                }));
            }
        }
    }
    Ok(json!({ "grup": grup }))
}

// ---------------- Ubah (alasan wajib) ----------------

pub async fn tambah_sinonim(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let label = arg_str(&arg, "label").ok_or_else(|| galat("argumen label wajib diisi"))?;
    let kata: Vec<String> = arg
        .get("kata")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|k| k.as_str().map(str::trim).map(str::to_lowercase))
                .filter(|k| !k.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if kata.len() < 2 {
        return Err(galat("argumen kata wajib berisi minimal 2 kata/frasa setara"));
    }
    let kata_json = serde_json::to_string(&kata).unwrap_or_else(|_| "[]".to_owned());
    let g = create!(crate::models::GrupSinonim {
        usaha_id: Some(usaha_id),
        label: label,
        kata: kata_json.as_str(),
        varian_typo: None,
        sumber: "manual",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await?;
    let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
    Ok(json!({ "id": g.id, "label": g.label, "kata": g.daftar_kata() }))
}

pub async fn tambah_dokumen(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let nama = arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi"))?;
    let isi = arg_str(&arg, "isi").ok_or_else(|| galat("argumen isi (teks dokumen) wajib diisi"))?;
    let bytes = isi.as_bytes();
    if bytes.len() as u64 > pengetahuan::proses::MAKS_UKURAN_BERKAS {
        return Err(galat("isi dokumen melebihi batas 10 MB"));
    }
    let hash = pengetahuan::proses::hash_isi(bytes);
    let ada = DokumenPengetahuan::query()
        .filter(DokumenPengetahuan::usaha_id.eq(usaha_id) & DokumenPengetahuan::hash_isi.eq(hash.as_str()))
        .get()
        .await?;
    if ada.iter().any(|d| d.status != "gagal") {
        return Err(galat("dokumen dengan isi yang sama sudah ada untuk usaha ini"));
    }
    let dokumen = create!(DokumenPengetahuan {
        usaha_id: usaha_id,
        nama: nama,
        nama_file: format!("{}.txt", nama.to_lowercase().replace(' ', "-")),
        tipe: "txt",
        ukuran: bytes.len() as i64,
        hash_isi: hash.as_str(),
        status: "antre",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await?;
    pengetahuan::proses::simpan_berkas(usaha_id, dokumen.id, "txt", bytes)
        .await
        .map_err(|_| galat("berkas dokumen tidak bisa disimpan"))?;
    pengetahuan::proses::proses_dokumen(dokumen.id).await;
    let segar = DokumenPengetahuan::find(dokumen.id).await?.unwrap_or(dokumen);
    Ok(json!({
        "id": segar.id, "nama": segar.nama, "status": segar.status,
        "jumlah_potongan": segar.jumlah_potongan, "alasan_gagal": segar.alasan_gagal,
    }))
}

pub async fn hapus_dokumen(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "dokumen_id")?;
    let d = DokumenPengetahuan::find(id)
        .await?
        .ok_or_else(|| galat("dokumen tidak ditemukan"))?;
    let _ = pengetahuan::hapus_indeks_dokumen(d.id).await;
    pengetahuan::proses::hapus_berkas(d.usaha_id, d.id, &d.tipe).await;
    let nama = d.nama.clone();
    d.delete().await?;
    Ok(json!({ "terhapus": nama }))
}
