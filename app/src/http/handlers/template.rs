use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{ModeUsaha, Pengaturan, TemplatePesan, Usaha, User};
use crate::{akses_login, saring_tenant};

fn ringkasan(t: &TemplatePesan) -> serde_json::Value {
    json!({
        "id": t.id, "usaha_id": t.usaha_id, "nama": t.nama, "bahasa": t.bahasa,
        "isi": t.isi, "aktif": t.aktif,
    })
}

#[laravel::query]
pub struct ParamTemplate {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub usaha_id: Option<u64>,
    pub termasuk_nonaktif: Option<bool>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamTemplate>) -> Response {
    let akses = akses_login!(auth);
    let daftar = ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(TemplatePesan::query(), TemplatePesan::usaha_id, &akses);
    if param.termasuk_nonaktif != Some(true) {
        q = q.filter(TemplatePesan::aktif.eq(true));
    }
    if let Some(uid) = param.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
            return r;
        }
        q = q.filter(TemplatePesan::usaha_id.eq(uid));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(TemplatePesan::nama.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Template tidak bisa dibaca"),
    };
    match q
        .order_by(TemplatePesan::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Template tidak bisa dibaca"),
    }
}

async fn usaha_tujuan(akses: &Akses, usaha_id: Option<u64>) -> Result<u64, Response> {
    if let Some(id) = usaha_id {
        akses.wajib(id, PeranTenant::Staf)?;
        return match Usaha::find(id).await {
            Ok(Some(_)) => Ok(id),
            Ok(None) => Err(balasan::galat(422, "Usaha tidak ditemukan")),
            Err(_) => Err(balasan::galat(500, "Usaha tidak bisa dibaca")),
        };
    }
    if !akses.platform {
        return match akses.ids(PeranTenant::Staf).as_deref() {
            Some([satu]) => Ok(*satu),
            _ => Err(balasan::galat(422, "usaha_id wajib diisi")),
        };
    }
    match Pengaturan::ambil().await {
        Ok(s) if s.mode_usaha == ModeUsaha::Satu => match Usaha::utama().await {
            Ok(u) => Ok(u.id),
            Err(_) => Err(balasan::galat(500, "Usaha Utama tidak bisa dibuat")),
        },
        Ok(_) => Err(balasan::galat(422, "usaha_id wajib diisi pada mode multi usaha")),
        Err(_) => Err(balasan::galat(500, "Pengaturan tidak bisa dibaca")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanTemplate {
    pub usaha_id: Option<u64>,
    #[validate(required)]
    pub nama: String,
    pub bahasa: Option<String>,
    #[validate(required)]
    pub isi: String,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanTemplate>) -> Response {
    let akses = akses_login!(auth);
    let usaha_id = match usaha_tujuan(&akses, input.usaha_id).await {
        Ok(id) => id,
        Err(r) => return r,
    };
    let bahasa = input
        .bahasa
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("id")
        .to_owned();
    let nama = input.nama.trim().to_owned();
    if nama.is_empty() || input.isi.trim().is_empty() {
        return balasan::galat(422, "nama dan isi wajib diisi");
    }
    // Hanya baris AKTIF yang dihitung: template yang sudah dinonaktifkan
    // (soft-delete) tidak boleh memblokir pemakaian ulang nama yang sama
    // (temuan Audit #3 F-TPL-1).
    let duplikat = TemplatePesan::query()
        .filter(
            TemplatePesan::usaha_id.eq(usaha_id)
                & TemplatePesan::nama.eq(nama.as_str())
                & TemplatePesan::bahasa.eq(bahasa.as_str())
                & TemplatePesan::aktif.eq(true),
        )
        .count()
        .await
        .unwrap_or(0);
    if duplikat > 0 {
        return balasan::galat(422, "Template dengan nama dan bahasa itu sudah ada di usaha ini");
    }
    match create!(TemplatePesan {
        usaha_id: usaha_id,
        nama: nama.as_str(),
        bahasa: bahasa.as_str(),
        isi: input.isi.as_str(),
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(t) => (StatusCode::CREATED, balasan::ok(ringkasan(&t))).into_response(),
        Err(_) => balasan::galat(500, "Template tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahTemplate {
    pub nama: Option<String>,
    pub bahasa: Option<String>,
    pub isi: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahTemplate>) -> Response {
    let akses = akses_login!(auth);
    let mut t = match TemplatePesan::find(id).await {
        Ok(Some(t)) => t,
        Ok(None) => return balasan::galat(404, "Template tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Template tidak bisa dibaca"),
    };
    if !akses.boleh(t.usaha_id, PeranTenant::Staf) {
        return balasan::galat(404, "Template tidak ditemukan");
    }
    if let Some(nama) = input.nama.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(t { nama: nama }).await.is_err() {
            return balasan::galat(500, "Template tidak bisa disimpan");
        }
    }
    if let Some(bahasa) = input.bahasa.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(t { bahasa: bahasa }).await.is_err() {
            return balasan::galat(500, "Template tidak bisa disimpan");
        }
    }
    if let Some(isi) = &input.isi {
        if update!(t { isi: isi.as_str() }).await.is_err() {
            return balasan::galat(500, "Template tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(t { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Template tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&t)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let t = match TemplatePesan::find(id).await {
        Ok(Some(t)) => t,
        Ok(None) => return balasan::galat(404, "Template tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Template tidak bisa dibaca"),
    };
    if !akses.boleh(t.usaha_id, PeranTenant::Staf) {
        return balasan::galat(404, "Template tidak ditemukan");
    }
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match t.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Template tidak bisa dihapus"),
    }
}
