use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::models::{LogAutoreply, Percakapan, SerahTerima, User};
use crate::{akses_login, saring_tenant};

#[laravel::query]
pub struct ParamLog {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub keputusan: Option<String>,
    pub percakapan_id: Option<u64>,
}

fn daftar_dari(param: &ParamLog) -> crate::http::daftar::ParamDaftar {
    crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    }
}

/// GET /api/log-autoreply — read-only, filter keputusan/percakapan.
pub async fn log_index(auth: Auth<User>, Query(param): Query<ParamLog>) -> Response {
    let akses = akses_login!(auth);
    let daftar = daftar_dari(&param);
    let mut q = saring_tenant!(LogAutoreply::query(), LogAutoreply::usaha_id, &akses);
    if let Some(k) = param.keputusan.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(LogAutoreply::keputusan.eq(k.to_owned()));
    }
    if let Some(pid) = param.percakapan_id {
        q = q.filter(LogAutoreply::percakapan_id.eq(pid));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Log auto-reply tidak bisa dibaca"),
    };
    match q
        .order_by(LogAutoreply::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua
                .iter()
                .map(|l| {
                    json!({
                        "id": l.id, "percakapan_id": l.percakapan_id, "pesan_id": l.pesan_id,
                        "keputusan": l.keputusan, "alasan": l.alasan, "skor_bank": l.skor_bank,
                        "waktu": l.waktu.as_second(),
                    })
                })
                .collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Log auto-reply tidak bisa dibaca"),
    }
}

/// GET /api/serah-terima — daftar handoff (yang belum diberitahu dulu).
pub async fn serah_index(auth: Auth<User>, Query(param): Query<ParamLog>) -> Response {
    let akses = akses_login!(auth);
    let daftar = daftar_dari(&param);
    let mut q = saring_tenant!(SerahTerima::query(), SerahTerima::usaha_id, &akses);
    if let Some(pid) = param.percakapan_id {
        q = q.filter(SerahTerima::percakapan_id.eq(pid));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Serah terima tidak bisa dibaca"),
    };
    match q
        .order_by(SerahTerima::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let mut items = Vec::new();
            for s in &semua {
                let kontak = Percakapan::find(s.percakapan_id)
                    .await
                    .ok()
                    .flatten()
                    .map(|p| p.kontak)
                    .unwrap_or_default();
                items.push(json!({
                    "id": s.id, "percakapan_id": s.percakapan_id, "kontak": kontak,
                    "alasan": s.alasan, "kata_pemicu": s.kata_pemicu,
                    "waktu": s.waktu.as_second(),
                    "diberitahu_pada": s.diberitahu_pada.map(|t| t.as_second()),
                }));
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Serah terima tidak bisa dibaca"),
    }
}
