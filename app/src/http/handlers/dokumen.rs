use laravel::auth::Auth;
use laravel::http::{StatusCode, UploadedFile};
use laravel::model::{create, update};
use laravel::prelude::*;

use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{DokumenPengetahuan, PotonganDokumen, Usaha, User};
use crate::{akses_login, saring_tenant};
use crate::pengetahuan::ekstrak;
use crate::pengetahuan::proses::{self, ProsesDokumen};

pub fn ringkasan(d: &DokumenPengetahuan) -> serde_json::Value {
    json!({
        "id": d.id, "usaha_id": d.usaha_id, "nama": d.nama, "nama_file": d.nama_file,
        "tipe": d.tipe, "ukuran": d.ukuran, "status": d.status,
        "alasan_gagal": d.alasan_gagal, "jumlah_potongan": d.jumlah_potongan,
        "aktif": d.aktif, "dibuat_pada": d.dibuat_pada.as_second(),
    })
}

#[laravel::query]
pub struct ParamDokumen {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub usaha_id: Option<u64>,
    pub termasuk_nonaktif: Option<bool>,
}

/// Muat dokumen + periksa hak; dokumen tenant lain = 404.
async fn muat(akses: &Akses, id: u64, minimum: PeranTenant) -> Result<DokumenPengetahuan, Response> {
    match DokumenPengetahuan::find(id).await {
        Ok(Some(d)) if akses.boleh(d.usaha_id, minimum) => Ok(d),
        Ok(_) => Err(balasan::galat(404, "Dokumen tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Dokumen tidak bisa dibaca")),
    }
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDokumen>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: param.termasuk_nonaktif,
    };
    let mut q = saring_tenant!(DokumenPengetahuan::query(), DokumenPengetahuan::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(DokumenPengetahuan::usaha_id.eq(uid));
    }
    if param.termasuk_nonaktif != Some(true) {
        q = q.filter(DokumenPengetahuan::aktif.eq(true));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(DokumenPengetahuan::nama.contains(c));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Dokumen tidak bisa dibaca"),
    };
    match q
        .order_by(DokumenPengetahuan::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Dokumen tidak bisa dibaca"),
    }
}

pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    match muat(&akses, id, PeranTenant::Staf).await {
        Ok(d) => balasan::ok(ringkasan(&d)).into_response(),
        Err(r) => r,
    }
}

pub async fn potongan(auth: Auth<User>, Params(id): Params<u64>, Query(param): Query<ParamDokumen>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    if let Err(r) = muat(&akses, id, PeranTenant::Staf).await {
        return r;
    }
    let mut q = PotonganDokumen::query().filter(PotonganDokumen::dokumen_id.eq(id));
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Potongan tidak bisa dibaca"),
    };
    q = q.order_by(PotonganDokumen::urutan.asc());
    match q.limit(daftar.per_halaman()).offset(daftar.offset()).get().await {
        Ok(semua) => {
            let items: Vec<_> = semua
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id, "urutan": p.urutan, "judul_seksi": p.judul_seksi, "isi": p.isi,
                    })
                })
                .collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Potongan tidak bisa dibaca"),
    }
}

/// Validasi berkas unggahan bersama (store + ganti-berkas): format,
/// ukuran, dan duplikat hash dalam satu usaha.
async fn validasi_berkas(
    usaha_id: u64,
    nama_file: &str,
    berkas: &[u8],
    kecuali_id: Option<u64>,
) -> Result<String, Response> {
    let Some(tipe) = ekstrak::tipe_dari_nama(nama_file) else {
        return Err(balasan::galat(
            422,
            "Format berkas tidak didukung — gunakan pdf, docx, txt, md, atau csv",
        ));
    };
    if berkas.len() as u64 > proses::MAKS_UKURAN_BERKAS {
        return Err(balasan::galat(422, "Ukuran berkas melebihi batas 10 MB"));
    }
    let hash = proses::hash_isi(berkas);
    let ada = DokumenPengetahuan::query()
        .filter(DokumenPengetahuan::usaha_id.eq(usaha_id) & DokumenPengetahuan::hash_isi.eq(hash.as_str()))
        .get()
        .await
        .unwrap_or_default();
    if let Some(dob) = ada
        .iter()
        .find(|d| d.status != "gagal" && kecuali_id.map(|k| d.id != k).unwrap_or(true))
    {
        return Err(balasan::galat(
            422,
            &format!("Dokumen yang sama sudah diunggah sebagai \"{}\"", dob.nama),
        ));
    }
    Ok(tipe)
}

async fn cek_kuota(usaha_id: u64, tambahan: u64) -> Result<(), Response> {
    let semua = DokumenPengetahuan::query()
        .filter(DokumenPengetahuan::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    if semua.len() >= proses::MAKS_DOKUMEN_PER_USAHA {
        return Err(balasan::galat(
            422,
            "Kuota dokumen per usaha tercapai (maks 20 dokumen)",
        ));
    }
    let total: u64 = semua.iter().map(|d| d.ukuran.max(0) as u64).sum();
    if total + tambahan > proses::MAKS_TOTAL_PER_USAHA {
        return Err(balasan::galat(
            422,
            "Kuota penyimpanan per usaha tercapai (maks 100 MB)",
        ));
    }
    Ok(())
}

#[laravel::input]
#[validate(anyone)]
pub struct UnggahDokumen {
    #[validate(required)]
    pub usaha_id: u64,
    pub nama: Option<String>,
    #[validate(required)]
    pub berkas: UploadedFile,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<UnggahDokumen>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(422, "usaha_id tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Dokumen tidak bisa disimpan"),
    }
    if let Err(k) = crate::kuota::cek_dokumen(input.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let (maks, jendela) = crate::batas::bawaan::UPLOAD;
    if !crate::batas::izinkan(&format!("upload:{}", input.usaha_id), maks, jendela) {
        return balasan::galat(429, "Terlalu banyak unggahan — coba lagi beberapa menit lagi");
    }
    let nama_file = input.berkas.client_name().to_owned();
    let bytes = match input.berkas.bytes().await {
        Ok(b) => b,
        Err(_) => return balasan::galat(500, "Berkas tidak bisa dibaca"),
    };
    let tipe = match validasi_berkas(input.usaha_id, &nama_file, &bytes, None).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    if let Err(r) = cek_kuota(input.usaha_id, bytes.len() as u64).await {
        return r;
    }
    let nama = input
        .nama
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&nama_file)
        .to_owned();
    let dibuat = create!(DokumenPengetahuan {
        usaha_id: input.usaha_id,
        nama: nama.as_str(),
        nama_file: nama_file.as_str(),
        tipe: tipe.as_str(),
        ukuran: bytes.len() as i64,
        hash_isi: proses::hash_isi(&bytes).as_str(),
        status: "antre",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await;
    let dokumen = match dibuat {
        Ok(d) => d,
        Err(_) => return balasan::galat(500, "Dokumen tidak bisa disimpan"),
    };
    if proses::simpan_berkas(dokumen.usaha_id, dokumen.id, &dokumen.tipe, &bytes)
        .await
        .is_err()
    {
        let mut d = dokumen;
        let _ = update!(d {
            status: "gagal",
            alasan_gagal: Some("Berkas tidak bisa disimpan ke penyimpanan"),
        })
        .await;
        return balasan::galat(500, "Berkas tidak bisa disimpan ke penyimpanan");
    }
    crate::audit::catat(&akses, "dokumen.unggah", Some(dokumen.usaha_id), Some(("dokumen", dokumen.id)), None).await;
    let _ = ProsesDokumen { dokumen_id: dokumen.id }.dispatch().await;
    let segar = DokumenPengetahuan::find(dokumen.id)
        .await
        .ok()
        .flatten()
        .unwrap_or(dokumen);
    (StatusCode::CREATED, balasan::ok(ringkasan(&segar))).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahDokumen {
    pub nama: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahDokumen>) -> Response {
    let akses = akses_login!(auth);
    let mut d = match muat(&akses, id, PeranTenant::Admin).await {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(v) = input.nama.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(d { nama: v }).await.is_err() {
            return balasan::galat(500, "Dokumen tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(d { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Dokumen tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&d)).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct GantiBerkas {
    #[validate(required)]
    pub berkas: UploadedFile,
}

pub async fn ganti_berkas(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<GantiBerkas>) -> Response {
    let akses = akses_login!(auth);
    let mut d = match muat(&akses, id, PeranTenant::Admin).await {
        Ok(d) => d,
        Err(r) => return r,
    };
    let nama_file = input.berkas.client_name().to_owned();
    let bytes = match input.berkas.bytes().await {
        Ok(b) => b,
        Err(_) => return balasan::galat(500, "Berkas tidak bisa dibaca"),
    };
    let tipe = match validasi_berkas(d.usaha_id, &nama_file, &bytes, Some(id)).await {
        Ok(t) => t,
        Err(r) => return r,
    };
    let tipe_lama = d.tipe.clone();
    let usaha_id = d.usaha_id;
    let hash_baru = proses::hash_isi(&bytes);
    if update!(d {
        nama_file: nama_file.as_str(),
        tipe: tipe.as_str(),
        ukuran: bytes.len() as i64,
        hash_isi: hash_baru.as_str(),
        status: "antre",
        alasan_gagal: None::<&str>,
    })
    .await
    .is_err()
    {
        return balasan::galat(500, "Dokumen tidak bisa disimpan");
    }
    if proses::simpan_berkas(usaha_id, id, &tipe, &bytes).await.is_err() {
        return balasan::galat(500, "Berkas tidak bisa disimpan ke penyimpanan");
    }
    if tipe_lama != tipe {
        proses::hapus_berkas(usaha_id, id, &tipe_lama).await;
    }
    let _ = ProsesDokumen { dokumen_id: id }.dispatch().await;
    let segar = DokumenPengetahuan::find(id).await.ok().flatten().unwrap_or(d);
    balasan::ok(ringkasan(&segar)).into_response()
}

/// Proses ulang berkas yang sudah ada di penyimpanan (untuk dokumen
/// `gagal` — mis. setelah ekstraktor diperbaiki, tanpa unggah ulang).
pub async fn proses_ulang(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let mut d = match muat(&akses, id, PeranTenant::Admin).await {
        Ok(d) => d,
        Err(r) => return r,
    };
    if update!(d {
        status: "antre",
        alasan_gagal: None::<&str>,
    })
    .await
    .is_err()
    {
        return balasan::galat(500, "Dokumen tidak bisa disimpan");
    }
    let _ = ProsesDokumen { dokumen_id: id }.dispatch().await;
    let segar = DokumenPengetahuan::find(id).await.ok().flatten().unwrap_or(d);
    balasan::ok(ringkasan(&segar)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let d = match muat(&akses, id, PeranTenant::Admin).await {
        Ok(d) => d,
        Err(r) => return r,
    };
    crate::audit::catat(&akses, "dokumen.hapus", Some(d.usaha_id), Some(("dokumen", d.id)), None).await;
    // Fakta sumber data dari dokumen ini TIDAK ikut terhapus — semuanya
    // ditandai perlu ditinjau karena asal-usulnya hilang.
    crate::sumber::ekstrak::tandai_drift_dokumen(d.id).await;
    // HAPUS permanen: indeks FTS + berkas + baris (potongan ikut cascade).
    let _ = crate::pengetahuan::hapus_indeks_dokumen(d.id).await;
    proses::hapus_berkas(d.usaha_id, d.id, &d.tipe).await;
    match d.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Dokumen tidak bisa dihapus"),
    }
}
