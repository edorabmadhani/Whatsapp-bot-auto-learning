use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::PeranTenant;
use crate::models::{BankJawaban, Usaha, User};
use crate::{akses_login, saring_tenant};

fn ringkasan(b: &BankJawaban) -> serde_json::Value {
    json!({
        "id": b.id, "usaha_id": b.usaha_id, "pemicu": b.pemicu, "jawaban": b.jawaban,
        "kata_unit": b.kata_unit, "aktif": b.aktif,
    })
}

#[laravel::query]
pub struct ParamBank {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub usaha_id: Option<u64>,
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
    let mut q = saring_tenant!(BankJawaban::query(), BankJawaban::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
            return r;
        }
        q = q.filter(BankJawaban::usaha_id.eq(uid));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(BankJawaban::pemicu.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Bank jawaban tidak bisa dibaca"),
    };
    match q
        .order_by(BankJawaban::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Bank jawaban tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanBank {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub pemicu: String,
    #[validate(required)]
    pub jawaban: String,
    pub kata_unit: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanBank>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Staf) {
        return r;
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(404, "Tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Bank jawaban tidak bisa disimpan"),
    }
    match create!(BankJawaban {
        usaha_id: input.usaha_id,
        pemicu: input.pemicu.trim(),
        jawaban: input.jawaban.trim(),
        kata_unit: input.kata_unit.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        aktif: input.aktif.unwrap_or(true),
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(b) => (StatusCode::CREATED, balasan::ok(ringkasan(&b))).into_response(),
        Err(_) => balasan::galat(500, "Bank jawaban tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahBank {
    pub pemicu: Option<String>,
    pub jawaban: Option<String>,
    pub kata_unit: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahBank>) -> Response {
    let akses = akses_login!(auth);
    let mut b = match BankJawaban::find(id).await {
        Ok(Some(b)) => b,
        Ok(None) => return balasan::galat(404, "Bank jawaban tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Bank jawaban tidak bisa dibaca"),
    };
    if !akses.boleh(b.usaha_id, PeranTenant::Staf) {
        return balasan::galat(404, "Bank jawaban tidak ditemukan");
    }
    if let Some(v) = input.pemicu.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(b { pemicu: v }).await.is_err() {
            return balasan::galat(500, "Bank jawaban tidak bisa disimpan");
        }
    }
    if let Some(v) = input.jawaban.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(b { jawaban: v }).await.is_err() {
            return balasan::galat(500, "Bank jawaban tidak bisa disimpan");
        }
    }
    if let Some(v) = input.kata_unit.as_deref() {
        let nilai = v.trim();
        let nilai = if nilai.is_empty() { None } else { Some(nilai) };
        if update!(b { kata_unit: nilai }).await.is_err() {
            return balasan::galat(500, "Bank jawaban tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(b { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Bank jawaban tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&b)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let b = match BankJawaban::find(id).await {
        Ok(Some(b)) => b,
        Ok(None) => return balasan::galat(404, "Bank jawaban tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Bank jawaban tidak bisa dibaca"),
    };
    if !akses.boleh(b.usaha_id, PeranTenant::Staf) {
        return balasan::galat(404, "Bank jawaban tidak ditemukan");
    }
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match b.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Bank jawaban tidak bisa dihapus"),
    }
}
