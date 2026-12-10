use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::PeranTenant;
use crate::models::{LogError, User};
use crate::{akses_login, saring_tenant};

#[laravel::query]
pub struct ParamLogError {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub q: Option<String>,
    pub level: Option<String>,
    pub sumber: Option<String>,
    pub dari: Option<i64>,
    pub sampai: Option<i64>,
    pub hanya_belum_dibaca: Option<bool>,
}

fn ke_json(l: &LogError) -> Value {
    let konteks: Option<Value> = l.konteks.as_deref().and_then(|t| serde_json::from_str(t).ok());
    json!({
        "id": l.id,
        "dibuat_pada": l.dibuat_pada.as_second(),
        "level": l.level,
        "sumber": l.sumber,
        "pesan": l.pesan,
        "konteks": konteks,
        "usaha_id": l.usaha_id,
        "nomor_id": l.nomor_id,
        "sudah_dibaca": l.sudah_dibaca,
    })
}

/// GET /api/log-error — daftar tersaring (level/sumber/rentang waktu/
/// pencarian teks/belum dibaca) + paginasi standar panel.
pub async fn index(auth: Auth<User>, Query(param): Query<ParamLogError>) -> Response {
    let akses = akses_login!(auth);
    let daftar = ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(LogError::query(), LogError::usaha_id, &akses);
    if let Some(l) = param.level.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(LogError::level.eq(l.to_owned()));
    }
    if let Some(s) = param.sumber.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(LogError::sumber.eq(s.to_owned()));
    }
    if let Some(dari) = param.dari {
        if let Ok(ts) = laravel::time::Timestamp::from_second(dari) {
            q = q.filter(LogError::dibuat_pada.ge(ts));
        }
    }
    if let Some(sampai) = param.sampai {
        if let Ok(ts) = laravel::time::Timestamp::from_second(sampai) {
            q = q.filter(LogError::dibuat_pada.le(ts));
        }
    }
    if param.hanya_belum_dibaca == Some(true) {
        q = q.filter(LogError::sudah_dibaca.eq(false));
    }
    let kata = param
        .q
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| param.cari.as_deref().filter(|s| !s.trim().is_empty()));
    if let Some(c) = kata {
        q = q.filter(LogError::pesan.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Log error tidak bisa dibaca"),
    };
    match q
        .order_by(LogError::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<Value> = semua.iter().map(ke_json).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Log error tidak bisa dibaca"),
    }
}

/// GET /api/log-error/ringkasan — hitungan untuk lencana navigasi panel.
pub async fn ringkasan(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    let dasar = || saring_tenant!(LogError::query(), LogError::usaha_id, &akses);
    let belum = dasar()
        .filter(LogError::sudah_dibaca.eq(false))
        .count()
        .await
        .unwrap_or(0);
    let error_belum = dasar()
        .filter(LogError::sudah_dibaca.eq(false) & LogError::level.eq("error"))
        .count()
        .await
        .unwrap_or(0);
    let total = dasar().count().await.unwrap_or(0);
    balasan::ok(json!({
        "belum_dibaca": belum,
        "error_belum_dibaca": error_belum,
        "total": total,
    }))
    .into_response()
}

/// GET /api/log-error/{id}
pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    match LogError::find(id).await {
        Ok(Some(l)) if akses.boleh_opt(l.usaha_id, PeranTenant::Staf) => balasan::ok(ke_json(&l)).into_response(),
        Ok(_) => balasan::galat(404, "Log error tidak ditemukan"),
        Err(_) => balasan::galat(500, "Log error tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct MintaTandai {
    pub ids: Option<Vec<u64>>,
    pub semua: Option<bool>,
}

/// POST /api/log-error/tandai-dibaca — massal per ids, atau semua
/// (`semua: true`). Mengembalikan jumlah yang ditandai.
pub async fn tandai_dibaca(auth: Auth<User>, Valid(input): Valid<MintaTandai>) -> Response {
    let akses = akses_login!(auth);
    let mut sasaran: Vec<LogError> = Vec::new();
    if input.semua == Some(true) {
        match saring_tenant!(LogError::query(), LogError::usaha_id, &akses)
            .filter(LogError::sudah_dibaca.eq(false))
            .limit(100_000)
            .get()
            .await
        {
            Ok(rows) => sasaran = rows,
            Err(_) => return balasan::galat(500, "Log error tidak bisa dibaca"),
        }
    } else if let Some(ids) = input.ids.as_ref().filter(|v| !v.is_empty()) {
        for id in ids {
            if let Ok(Some(l)) = LogError::find(*id).await {
                if !l.sudah_dibaca && akses.boleh_opt(l.usaha_id, PeranTenant::Staf) {
                    sasaran.push(l);
                }
            }
        }
    } else {
        return balasan::galat(422, "Isi ids atau semua: true");
    }
    let mut ditandai = 0u64;
    for mut l in sasaran {
        if update!(l { sudah_dibaca: true }).await.is_ok() {
            ditandai += 1;
        }
    }
    balasan::ok(json!({ "ditandai": ditandai })).into_response()
}

/// DELETE /api/log-error/{id} — hapus permanen satu baris.
pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let l = match LogError::find(id).await {
        Ok(Some(l)) if akses.boleh_opt(l.usaha_id, PeranTenant::Admin) => l,
        Ok(_) => return balasan::galat(404, "Log error tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Log error tidak bisa dibaca"),
    };
    match l.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Log error tidak bisa dihapus"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct MintaBersihkan {
    /// Hapus baris yang lebih tua dari sekian hari.
    pub lebih_dari_hari: Option<i64>,
    /// Hapus SEMUA baris — harus dinyatakan eksplisit `true`.
    pub semua: Option<bool>,
}

/// POST /api/log-error/bersihkan — hapus massal terkendali: semua
/// (`semua: true`) atau yang lebih tua dari `lebih_dari_hari` hari
/// (bawaan 30). Tanpa salah satu penanda itu ditolak 422.
pub async fn bersihkan(auth: Auth<User>, Valid(input): Valid<MintaBersihkan>) -> Response {
    let akses = akses_login!(auth);
    let mut q = saring_tenant!(LogError::query(), LogError::usaha_id, &akses);
    if input.semua == Some(true) {
        // Tanpa saringan: semua baris.
    } else if let Some(hari) = input.lebih_dari_hari.filter(|h| *h >= 1) {
        let sekarang = laravel::now().timestamp().as_second();
        let batas = laravel::time::Timestamp::from_second(sekarang - hari * 24 * 3600)
            .unwrap_or_else(|_| laravel::now().into());
        q = q.filter(LogError::dibuat_pada.lt(batas));
    } else {
        return balasan::galat(422, "Tentukan semua: true atau lebih_dari_hari (>= 1)");
    }
    let rows = match q.limit(100_000).get().await {
        Ok(rows) => rows,
        Err(_) => return balasan::galat(500, "Log error tidak bisa dibaca"),
    };
    let mut terhapus = 0u64;
    for l in rows {
        if l.delete().await.is_ok() {
            terhapus += 1;
        }
    }
    balasan::ok(json!({ "terhapus": terhapus })).into_response()
}
