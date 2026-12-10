use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::PeranTenant;
use crate::latihan::jadwal::{hitung_berikutnya, validasi};
use crate::models::{JadwalLatihan, Usaha, User};
use crate::{akses_login, saring_tenant};

pub fn ringkasan(j: &JadwalLatihan) -> serde_json::Value {
    json!({
        "id": j.id, "usaha_id": j.usaha_id, "mode": j.mode, "topik": j.topik,
        "jumlah_giliran": j.jumlah_giliran, "jenis": j.jenis,
        "interval_jam": j.interval_jam, "jam_harian": j.jam_harian,
        "aktif": j.aktif, "kegagalan_beruntun": j.kegagalan_beruntun,
        "terakhir_jalan_pada": j.terakhir_jalan_pada.as_ref().map(|t| t.as_second()),
        "berikutnya_jalan_pada": j.berikutnya_jalan_pada.as_ref().map(|t| t.as_second()),
    })
}

fn cap_dari(epoch: i64) -> laravel::time::Timestamp {
    laravel::time::Timestamp::from_second(epoch).unwrap_or_else(|_| laravel::now().into())
}

/// Titik jalan berikutnya dihitung ulang dari sekarang setiap jadwal
/// dibuat, diubah polanya, atau diaktifkan kembali.
fn berikutnya_baru(
    jenis: &str,
    interval_jam: Option<i64>,
    jam_harian: Option<&str>,
) -> Option<laravel::time::Timestamp> {
    let sekarang = laravel::now().timestamp().as_second();
    hitung_berikutnya(jenis, interval_jam, jam_harian, sekarang).map(cap_dari)
}

#[laravel::query]
pub struct ParamJadwal {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub usaha_id: Option<u64>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamJadwal>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(JadwalLatihan::query(), JadwalLatihan::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(JadwalLatihan::usaha_id.eq(uid));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Jadwal latihan tidak bisa dibaca"),
    };
    match q
        .order_by(JadwalLatihan::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Jadwal latihan tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct BuatJadwal {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub mode: String,
    pub topik: Option<String>,
    pub jumlah_giliran: Option<i64>,
    #[validate(required)]
    pub jenis: String,
    pub interval_jam: Option<i64>,
    pub jam_harian: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<BuatJadwal>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    let jumlah = input.jumlah_giliran.unwrap_or(5);
    let jam_harian = input.jam_harian.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Err(pesan) = validasi(&input.mode, &input.jenis, input.interval_jam, jam_harian, jumlah) {
        return balasan::galat(422, &pesan);
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(422, "usaha_id tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Jadwal latihan tidak bisa dibuat"),
    }
    let aktif = input.aktif.unwrap_or(true);
    let berikutnya = if aktif {
        berikutnya_baru(&input.jenis, input.interval_jam, jam_harian)
    } else {
        None
    };
    match create!(JadwalLatihan {
        usaha_id: input.usaha_id,
        mode: input.mode.as_str(),
        topik: input.topik.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        jumlah_giliran: jumlah,
        jenis: input.jenis.as_str(),
        interval_jam: if input.jenis == "interval" {
            input.interval_jam
        } else {
            None
        },
        jam_harian: if input.jenis == "harian" { jam_harian } else { None },
        aktif: aktif,
        berikutnya_jalan_pada: berikutnya,
    })
    .await
    {
        Ok(j) => (StatusCode::CREATED, balasan::ok(ringkasan(&j))).into_response(),
        Err(_) => balasan::galat(500, "Jadwal latihan tidak bisa dibuat"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahJadwal {
    pub mode: Option<String>,
    pub topik: Option<String>,
    pub jumlah_giliran: Option<i64>,
    pub jenis: Option<String>,
    pub interval_jam: Option<i64>,
    pub jam_harian: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahJadwal>) -> Response {
    let akses = akses_login!(auth);
    let mut j = match JadwalLatihan::find(id).await {
        Ok(Some(j)) if akses.boleh(j.usaha_id, PeranTenant::Admin) => j,
        Ok(_) => return balasan::galat(404, "Jadwal latihan tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Jadwal latihan tidak bisa dibaca"),
    };
    // Gabung nilai lama + masukan, validasi gabungannya, baru simpan.
    let mode = input.mode.clone().unwrap_or_else(|| j.mode.clone());
    let jenis = input.jenis.clone().unwrap_or_else(|| j.jenis.clone());
    let interval_jam = input.interval_jam.or(j.interval_jam);
    let jam_harian_teks = input
        .jam_harian
        .clone()
        .or_else(|| j.jam_harian.clone())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let jumlah = input.jumlah_giliran.unwrap_or(j.jumlah_giliran);
    if let Err(pesan) = validasi(&mode, &jenis, interval_jam, jam_harian_teks.as_deref(), jumlah) {
        return balasan::galat(422, &pesan);
    }
    let pola_berubah =
        mode != j.mode || jenis != j.jenis || interval_jam != j.interval_jam || jam_harian_teks != j.jam_harian;
    let aktif_baru = input.aktif.unwrap_or(j.aktif);
    let diaktifkan = aktif_baru && !j.aktif;
    let topik_baru: Option<String> = input
        .topik
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| j.topik.clone());
    if update!(j {
        mode: mode.as_str(),
        topik: topik_baru.as_deref(),
        jumlah_giliran: jumlah,
        jenis: jenis.as_str(),
        interval_jam: if jenis == "interval" { interval_jam } else { None },
        jam_harian: if jenis == "harian" {
            jam_harian_teks.as_deref()
        } else {
            None
        },
        aktif: aktif_baru,
    })
    .await
    .is_err()
    {
        return balasan::galat(500, "Jadwal latihan tidak bisa disimpan");
    }
    if pola_berubah || diaktifkan {
        let b = if aktif_baru {
            berikutnya_baru(&jenis, interval_jam, jam_harian_teks.as_deref())
        } else {
            None
        };
        let _ = update!(j {
            berikutnya_jalan_pada: b
        })
        .await;
    }
    balasan::ok(ringkasan(&j)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let j = match JadwalLatihan::find(id).await {
        Ok(Some(j)) if akses.boleh(j.usaha_id, PeranTenant::Admin) => j,
        Ok(_) => return balasan::galat(404, "Jadwal latihan tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Jadwal latihan tidak bisa dibaca"),
    };
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match j.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Jadwal latihan tidak bisa dihapus"),
    }
}
