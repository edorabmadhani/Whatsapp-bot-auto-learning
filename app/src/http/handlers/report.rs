use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::handlers::usaha::wajib_login;
use crate::models::{Grup, Nomor, ReportGrup, User};

async fn ringkasan(r: &ReportGrup) -> serde_json::Value {
    let grup = Grup::find(r.grup_id).await.ok().flatten();
    let nomor = match grup.as_ref() {
        Some(g) => Nomor::find(g.nomor_id).await.ok().flatten(),
        None => None,
    };
    json!({
        "id": r.id, "grup_id": r.grup_id,
        "grup_nama": grup.as_ref().map(|g| g.nama.clone()),
        "grup_jid": grup.as_ref().map(|g| g.jid.clone()),
        "nomor": nomor.as_ref().map(|n| n.nomor.clone()),
        "periode_mulai": r.periode_mulai.as_second(),
        "periode_selesai": r.periode_selesai.as_second(),
        "isi": r.isi, "status": r.status,
        "dibuat_pada": r.dibuat_pada.as_second(),
        "disetujui_pada": r.disetujui_pada.as_ref().map(|t| t.as_second()),
        "dikirim_pada": r.dikirim_pada.as_ref().map(|t| t.as_second()),
        "galat": r.galat,
    })
}

#[laravel::query]
pub struct ParamReport {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub status: Option<String>,
    pub grup_id: Option<u64>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamReport>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = ReportGrup::query();
    if let Some(st) = param.status.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(ReportGrup::status.eq(st.to_owned()));
    }
    if let Some(gid) = param.grup_id {
        q = q.filter(ReportGrup::grup_id.eq(gid));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Report tidak bisa dibaca"),
    };
    match q
        .order_by(ReportGrup::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let mut items = Vec::new();
            for r in &semua {
                items.push(ringkasan(r).await);
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Report tidak bisa dibaca"),
    }
}

pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match ReportGrup::find(id).await {
        Ok(Some(r)) => balasan::ok(ringkasan(&r).await).into_response(),
        Ok(None) => balasan::galat(404, "Report tidak ditemukan"),
        Err(_) => balasan::galat(500, "Report tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct BuatReport {
    #[validate(required)]
    pub grup_id: u64,
}

/// Buat report sekarang untuk satu grup — tetap DRAF-first: report berhenti
/// di status menunggu, draf terkirim ke WA pemilik, TIDAK terposting.
pub async fn buat(auth: Auth<User>, Valid(input): Valid<BuatReport>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match crate::report::buat(input.grup_id).await {
        Ok(r) => (StatusCode::CREATED, balasan::ok(ringkasan(&r).await)).into_response(),
        Err(e) if e.contains("tidak ditemukan") => balasan::galat(404, &e),
        Err(e) => balasan::galat(500, &e),
    }
}

/// GERBANG PERSETUJUAN (anti-goal PRD §6): handler panel ini dan tool MCP
/// `setujui_report` sama-sama lewat `report::setujui_report` ->
/// `report::kirim_ke_grup`. Tidak ada jalur posting lain.
pub async fn setujui(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match crate::report::setujui_report(id).await {
        Ok(report) => balasan::ok(ringkasan(&report).await).into_response(),
        Err(e) if e.contains("tidak ditemukan") => balasan::galat(404, &e),
        Err(e) if e.contains("tidak dalam status") => balasan::galat(422, &e),
        Err(e) => balasan::galat(500, &e),
    }
}

/// Tolak report: terminal, tidak pernah dikirim ke grup.
pub async fn tolak(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match crate::report::tolak_report(id).await {
        Ok(report) => balasan::ok(ringkasan(&report).await).into_response(),
        Err(e) if e.contains("tidak ditemukan") => balasan::galat(404, &e),
        Err(e) if e.contains("sudah diputuskan") => balasan::galat(422, &e),
        Err(e) => balasan::galat(500, &e),
    }
}

pub async fn buat_ulang(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match crate::report::buat_ulang(id).await {
        Ok(r) => balasan::ok(ringkasan(&r).await).into_response(),
        Err(e) if e.contains("tidak ditemukan") => balasan::galat(404, &e),
        Err(e) if e.contains("sudah diputuskan") => balasan::galat(422, &e),
        Err(e) => balasan::galat(500, &e),
    }
}
