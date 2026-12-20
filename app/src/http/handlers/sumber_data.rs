use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::handlers::bank::ParamBank;
use crate::http::tenant::PeranTenant;
use crate::models::{SumberData, Usaha, User, samarkan};
use crate::{akses_login, saring_tenant};

fn ringkasan(s: &SumberData) -> serde_json::Value {
    json!({
        "id": s.id, "usaha_id": s.usaha_id, "nama": s.nama, "jenis": s.jenis, "url": s.url,
        "token": s.token.as_deref().map(|t| samarkan(t)),
        "aktif": s.aktif,
    })
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamBank>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(SumberData::query(), SumberData::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
            return r;
        }
        q = q.filter(SumberData::usaha_id.eq(uid));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(SumberData::nama.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Sumber data tidak bisa dibaca"),
    };
    match q
        .order_by(SumberData::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Sumber data tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanSumber {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub nama: String,
    pub jenis: Option<String>,
    #[validate(required)]
    pub url: String,
    pub token: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanSumber>) -> Response {
    let akses = akses_login!(auth);
    let jenis = input.jenis.clone().unwrap_or_else(|| "http".to_owned());
    if jenis != "mcp" && jenis != "http" {
        return balasan::galat(422, "jenis harus mcp atau http");
    }
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    if !akses.platform {
        if let Err(e) = crate::batas::url_publik(&input.url) {
            return balasan::galat(422, e);
        }
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(404, "Tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Sumber data tidak bisa disimpan"),
    }
    match create!(SumberData {
        usaha_id: input.usaha_id,
        nama: input.nama.trim(),
        jenis: jenis.as_str(),
        url: input.url.trim(),
        token: input.token.as_deref().filter(|s| !s.is_empty()),
        aktif: input.aktif.unwrap_or(true),
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(s) => (StatusCode::CREATED, balasan::ok(ringkasan(&s))).into_response(),
        Err(_) => balasan::galat(500, "Sumber data tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahSumber {
    pub nama: Option<String>,
    pub jenis: Option<String>,
    pub url: Option<String>,
    pub token: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahSumber>) -> Response {
    let akses = akses_login!(auth);
    let mut s = match SumberData::find(id).await {
        Ok(Some(s)) => s,
        Ok(None) => return balasan::galat(404, "Sumber data tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Sumber data tidak bisa dibaca"),
    };
    if !akses.boleh(s.usaha_id, PeranTenant::Admin) {
        return balasan::galat(404, "Sumber data tidak ditemukan");
    }
    if !akses.platform {
        if let Some(u) = input.url.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
            if let Err(e) = crate::batas::url_publik(u) {
                return balasan::galat(422, e);
            }
        }
    }
    if let Some(v) = input.nama.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        if update!(s { nama: v }).await.is_err() {
            return balasan::galat(500, "Sumber data tidak bisa disimpan");
        }
    }
    if let Some(v) = input.jenis.as_deref() {
        if v != "mcp" && v != "http" {
            return balasan::galat(422, "jenis harus mcp atau http");
        }
        if update!(s { jenis: v }).await.is_err() {
            return balasan::galat(500, "Sumber data tidak bisa disimpan");
        }
    }
    if let Some(v) = input.url.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        if update!(s { url: v }).await.is_err() {
            return balasan::galat(500, "Sumber data tidak bisa disimpan");
        }
    }
    if let Some(v) = input.token.as_deref().filter(|x| !x.is_empty()) {
        if update!(s { token: Some(v) }).await.is_err() {
            return balasan::galat(500, "Sumber data tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(s { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Sumber data tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&s)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let s = match SumberData::find(id).await {
        Ok(Some(s)) => s,
        Ok(None) => return balasan::galat(404, "Sumber data tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Sumber data tidak bisa dibaca"),
    };
    if !akses.boleh(s.usaha_id, PeranTenant::Admin) {
        return balasan::galat(404, "Sumber data tidak ditemukan");
    }
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match s.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Sumber data tidak bisa dihapus"),
    }
}
