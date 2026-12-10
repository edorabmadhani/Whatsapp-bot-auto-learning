use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{DokumenPengetahuan, FaktaSumberData, User, UsulanSumberData};
use crate::{akses_login, saring_tenant};
use crate::sumber::ekstrak;

fn ringkasan_usulan(u: &UsulanSumberData, nama_dokumen: Option<&str>) -> serde_json::Value {
    json!({
        "id": u.id, "usaha_id": u.usaha_id, "dokumen_id": u.dokumen_id,
        "nama_dokumen": nama_dokumen, "potongan_id": u.potongan_id,
        "kunci": u.kunci, "label": u.label, "nilai": u.nilai,
        "kutipan_sumber": u.kutipan_sumber, "kutipan_valid": u.kutipan_valid,
        "fokus": u.fokus, "status": u.status,
        "dibuat_pada": u.dibuat_pada.as_second(),
        "diputuskan_pada": u.diputuskan_pada.as_ref().map(|t| t.as_second()),
    })
}

fn ringkasan_fakta(f: &FaktaSumberData, nama_dokumen: Option<&str>) -> serde_json::Value {
    json!({
        "id": f.id, "usaha_id": f.usaha_id, "sumber_data_id": f.sumber_data_id,
        "kunci": f.kunci, "label": f.label, "nilai": f.nilai,
        "dokumen_id": f.dokumen_id, "nama_dokumen": nama_dokumen,
        "potongan_id": f.potongan_id, "kutipan_sumber": f.kutipan_sumber,
        "perlu_ditinjau": f.perlu_ditinjau, "aktif": f.aktif,
        "dibuat_pada": f.dibuat_pada.as_second(),
    })
}

async fn nama_dokumen(id: Option<u64>) -> Option<String> {
    match id {
        Some(id) => DokumenPengetahuan::find(id).await.ok().flatten().map(|d| d.nama),
        None => None,
    }
}

// ---------- Ekstraksi dari dokumen ----------

#[laravel::input]
#[validate(anyone)]
pub struct MintaEkstrak {
    pub fokus: Option<String>,
}

pub async fn ekstrak_sumber(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<MintaEkstrak>) -> Response {
    let akses = akses_login!(auth);
    let dokumen = match DokumenPengetahuan::find(id).await {
        Ok(Some(d)) if akses.boleh(d.usaha_id, PeranTenant::Admin) => d,
        Ok(_) => return balasan::galat(404, "Dokumen tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Dokumen tidak bisa dibaca"),
    };
    if let Err(k) = crate::kuota::pastikan_aktif(dokumen.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let (maks, jendela) = crate::batas::bawaan::AI;
    if !crate::batas::izinkan(&format!("ai_ekstrak:{}", dokumen.usaha_id), maks, jendela) {
        return balasan::galat(429, "Terlalu banyak permintaan AI — coba lagi sebentar lagi");
    }
    // Pemeriksaan awal sinkron (dokumen siap + fungsi terpasang) agar
    // pemilik langsung menerima 422 yang jujur; pekerjaan AI-nya sendiri
    // berjalan sebagai job antrean di worker — request HTTP tidak
    // menunggu model (batas middleware 30 detik).
    if let Err(pesan) = ekstrak::pastikan_bisa_ekstrak(id).await {
        return balasan::galat(422, &pesan);
    }
    let fokus = input.fokus.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let _ = ekstrak::EkstrakSumberData {
        dokumen_id: id,
        fokus,
    }
    .dispatch()
    .await;
    (StatusCode::ACCEPTED, balasan::ok(json!({ "status": "diproses" }))).into_response()
}

// ---------- Antrean usulan ----------

#[laravel::query]
pub struct ParamUsulan {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub usaha_id: Option<u64>,
    pub status: Option<String>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamUsulan>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(UsulanSumberData::query(), UsulanSumberData::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(UsulanSumberData::usaha_id.eq(uid));
    }
    if let Some(st) = param.status.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(UsulanSumberData::status.eq(st.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Usulan tidak bisa dibaca"),
    };
    match q
        .order_by(UsulanSumberData::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let mut items = Vec::new();
            for u in &semua {
                items.push(ringkasan_usulan(u, nama_dokumen(Some(u.dokumen_id)).await.as_deref()));
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Usulan tidak bisa dibaca"),
    }
}

async fn ambil_usulan(akses: &Akses, id: u64) -> Result<UsulanSumberData, Response> {
    match UsulanSumberData::find(id).await {
        Ok(Some(u)) if akses.boleh(u.usaha_id, PeranTenant::Admin) => Ok(u),
        Ok(_) => Err(balasan::galat(404, "Usulan tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Usulan tidak bisa dibaca")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahUsulan {
    pub kunci: Option<String>,
    pub label: Option<String>,
    pub nilai: Option<String>,
}

/// Edit usulan selama masih menunggu (pemilik menyesuaikan sebelum
/// menyetujui).
pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahUsulan>) -> Response {
    let akses = akses_login!(auth);
    let mut u = match ambil_usulan(&akses, id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if u.status != "menunggu" {
        return balasan::galat(422, "Usulan yang sudah diputuskan tidak bisa diubah");
    }
    if let Some(v) = input.kunci.as_deref() {
        let slug = ekstrak::slug_kunci(v);
        if slug.is_empty() {
            return balasan::galat(422, "kunci tidak boleh kosong");
        }
        if update!(u { kunci: slug.as_str() }).await.is_err() {
            return balasan::galat(500, "Usulan tidak bisa disimpan");
        }
    }
    if let Some(v) = input.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(u { label: v }).await.is_err() {
            return balasan::galat(500, "Usulan tidak bisa disimpan");
        }
    }
    if let Some(v) = input.nilai.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(u { nilai: v }).await.is_err() {
            return balasan::galat(500, "Usulan tidak bisa disimpan");
        }
    }
    let nama = nama_dokumen(Some(u.dokumen_id)).await;
    balasan::ok(ringkasan_usulan(&u, nama.as_deref())).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct PutusanSetujui {
    /// "ganti" | "nama_baru" — wajib bila kunci sudah dipakai fakta lain.
    pub konflik: Option<String>,
    pub kunci_baru: Option<String>,
}

pub async fn setujui(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<PutusanSetujui>) -> Response {
    let akses = akses_login!(auth);
    let mut u = match ambil_usulan(&akses, id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if u.status != "menunggu" {
        return balasan::galat(422, "Usulan yang sudah diputuskan tidak bisa disetujui lagi");
    }
    let ada = FaktaSumberData::query()
        .filter(FaktaSumberData::usaha_id.eq(u.usaha_id) & FaktaSumberData::kunci.eq(u.kunci.as_str()))
        .first()
        .await
        .ok()
        .flatten();
    let sumber = match ekstrak::sumber_internal(u.usaha_id).await {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Sumber internal tidak bisa disiapkan"),
    };
    let fakta: FaktaSumberData = match ada {
        None => {
            let dibuat = create!(FaktaSumberData {
                usaha_id: u.usaha_id,
                sumber_data_id: sumber.id,
                kunci: u.kunci.as_str(),
                label: u.label.as_str(),
                nilai: u.nilai.as_str(),
                dokumen_id: Some(u.dokumen_id),
                potongan_id: u.potongan_id,
                kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                perlu_ditinjau: false,
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await;
            match dibuat {
                Ok(f) => f,
                Err(_) => return balasan::galat(500, "Fakta tidak bisa disimpan"),
            }
        }
        Some(mut lama) => match input.konflik.as_deref() {
            Some("ganti") => {
                let hasil = update!(lama {
                    label: u.label.as_str(),
                    nilai: u.nilai.as_str(),
                    dokumen_id: Some(u.dokumen_id),
                    potongan_id: u.potongan_id,
                    kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                    perlu_ditinjau: false,
                })
                .await;
                match hasil {
                    Ok(_) => lama,
                    Err(_) => return balasan::galat(500, "Fakta tidak bisa disimpan"),
                }
            }
            Some("nama_baru") => {
                let kunci_baru = input
                    .kunci_baru
                    .as_deref()
                    .map(ekstrak::slug_kunci)
                    .filter(|s| !s.is_empty());
                let Some(kunci_baru) = kunci_baru else {
                    return balasan::galat(422, "kunci_baru wajib diisi untuk konflik nama_baru");
                };
                let tabrakan = FaktaSumberData::query()
                    .filter(FaktaSumberData::usaha_id.eq(u.usaha_id) & FaktaSumberData::kunci.eq(kunci_baru.as_str()))
                    .count()
                    .await
                    .unwrap_or(0);
                if tabrakan > 0 {
                    return balasan::galat(422, &format!("Kunci \"{kunci_baru}\" juga sudah dipakai"));
                }
                let dibuat = create!(FaktaSumberData {
                    usaha_id: u.usaha_id,
                    sumber_data_id: sumber.id,
                    kunci: kunci_baru.as_str(),
                    label: u.label.as_str(),
                    nilai: u.nilai.as_str(),
                    dokumen_id: Some(u.dokumen_id),
                    potongan_id: u.potongan_id,
                    kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                    perlu_ditinjau: false,
                    aktif: true,
                    dibuat_pada: laravel::now(),
                })
                .await;
                match dibuat {
                    Ok(f) => f,
                    Err(_) => return balasan::galat(500, "Fakta tidak bisa disimpan"),
                }
            }
            _ => {
                return (
                    StatusCode::CONFLICT,
                    Json(json!({
                        "success": false,
                        "data": {
                            "konflik": true,
                            "fakta_ada": {
                                "id": lama.id, "kunci": lama.kunci,
                                "label": lama.label, "nilai": lama.nilai,
                            },
                        },
                        "message": format!(
                            "Kunci \"{}\" sudah dipakai fakta lain (nilai saat ini: \"{}\"). Pilih ganti atau kunci baru.",
                            lama.kunci, lama.nilai
                        ),
                    })),
                )
                    .into_response();
            }
        },
    };
    let sekarang = laravel::now();
    let _ = update!(u {
        status: "disetujui",
        diputuskan_pada: Some(sekarang),
    })
    .await;
    let nama = nama_dokumen(fakta.dokumen_id).await;
    (
        StatusCode::CREATED,
        balasan::ok(ringkasan_fakta(&fakta, nama.as_deref())),
    )
        .into_response()
}

pub async fn tolak(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let mut u = match ambil_usulan(&akses, id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if u.status != "menunggu" {
        return balasan::galat(422, "Usulan yang sudah diputuskan tidak bisa ditolak lagi");
    }
    let sekarang = laravel::now();
    match update!(u {
        status: "ditolak",
        diputuskan_pada: Some(sekarang),
    })
    .await
    {
        Ok(_) => {
            let nama = nama_dokumen(Some(u.dokumen_id)).await;
            balasan::ok(ringkasan_usulan(&u, nama.as_deref())).into_response()
        }
        Err(_) => balasan::galat(500, "Status tidak bisa disimpan"),
    }
}

// ---------- Fakta resmi ----------

#[laravel::query]
pub struct ParamFakta {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub usaha_id: Option<u64>,
}

pub async fn fakta_index(auth: Auth<User>, Query(param): Query<ParamFakta>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(FaktaSumberData::query(), FaktaSumberData::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(FaktaSumberData::usaha_id.eq(uid));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Fakta tidak bisa dibaca"),
    };
    match q
        .order_by(FaktaSumberData::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let mut items = Vec::new();
            for f in &semua {
                items.push(ringkasan_fakta(f, nama_dokumen(f.dokumen_id).await.as_deref()));
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Fakta tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahFakta {
    pub nilai: Option<String>,
    pub label: Option<String>,
    pub aktif: Option<bool>,
    /// Kirim `false` lewat aksi "Tandai sudah ditinjau".
    pub perlu_ditinjau: Option<bool>,
}

pub async fn fakta_update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahFakta>) -> Response {
    let akses = akses_login!(auth);
    let mut f = match FaktaSumberData::find(id).await {
        Ok(Some(f)) if akses.boleh(f.usaha_id, PeranTenant::Admin) => f,
        Ok(_) => return balasan::galat(404, "Fakta tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Fakta tidak bisa dibaca"),
    };
    if let Some(v) = input.nilai.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // Nilai diganti manual oleh pemilik: tinjauan selesai sekalian.
        if update!(f {
            nilai: v,
            perlu_ditinjau: false
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Fakta tidak bisa disimpan");
        }
    }
    if let Some(v) = input.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(f { label: v }).await.is_err() {
            return balasan::galat(500, "Fakta tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(f { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Fakta tidak bisa disimpan");
        }
    }
    if let Some(tinjau) = input.perlu_ditinjau {
        if update!(f { perlu_ditinjau: tinjau }).await.is_err() {
            return balasan::galat(500, "Fakta tidak bisa disimpan");
        }
    }
    let nama = nama_dokumen(f.dokumen_id).await;
    balasan::ok(ringkasan_fakta(&f, nama.as_deref())).into_response()
}

pub async fn fakta_destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let f = match FaktaSumberData::find(id).await {
        Ok(Some(f)) if akses.boleh(f.usaha_id, PeranTenant::Admin) => f,
        Ok(_) => return balasan::galat(404, "Fakta tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Fakta tidak bisa dibaca"),
    };
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match f.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Fakta tidak bisa dihapus"),
    }
}
