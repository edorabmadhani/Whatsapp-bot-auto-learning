use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::models::{ModeUsaha, Pengaturan, Usaha, User};

pub async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => Ok(user),
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

fn ringkasan(u: &Usaha) -> serde_json::Value {
    json!({ "id": u.id, "nama": u.nama, "slug": u.slug, "aktif": u.aktif })
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    // Mode satu: pastikan usaha Utama selalu ada.
    let _ = Usaha::utama().await;

    let mut q = Usaha::query();
    if param.termasuk_nonaktif != Some(true) {
        q = q.filter(Usaha::aktif.eq(true));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(Usaha::nama.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    match q
        .order_by(Usaha::id.asc())
        .limit(param.per_halaman())
        .offset(param.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &param).into_response()
        }
        Err(_) => balasan::galat(500, "Usaha tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanUsaha {
    #[validate(required)]
    pub nama: String,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanUsaha>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match Pengaturan::ambil().await {
        Ok(s) if s.mode_usaha == ModeUsaha::Satu => {
            return balasan::galat(422, "Mode satu usaha: hanya ada usaha Utama");
        }
        Ok(_) => {}
        Err(_) => return balasan::galat(500, "Pengaturan tidak bisa dibaca"),
    }
    let nama = input.nama.trim().to_owned();
    if nama.is_empty() {
        return balasan::galat(422, "nama wajib diisi");
    }
    let slug = match Usaha::slug_unik(&nama).await {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Usaha tidak bisa disimpan"),
    };
    match create!(Usaha {
        nama: nama.as_str(),
        slug: slug.as_str(),
        dibuat_pada: laravel::now()
    })
    .await
    {
        Ok(u) => (StatusCode::CREATED, balasan::ok(ringkasan(&u))).into_response(),
        Err(_) => balasan::galat(500, "Usaha tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahUsaha {
    pub nama: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahUsaha>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let ditemukan = Usaha::find(id).await;
    let mut u = match ditemukan {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    if let Some(nama) = input.nama.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let slug = match Usaha::slug_unik(nama).await {
            Ok(s) => s,
            Err(_) => return balasan::galat(500, "Usaha tidak bisa disimpan"),
        };
        // Slug hanya berubah bila nama berubah dari slug lama secara material;
        // slug_unik mengembalikan slug yang sama bila belum dipakai orang lain —
        // tapi usaha ini sendiri memakai slug lamanya, jadi pertahankan bila nama sama.
        let slug = if crate::models::usaha::buat_slug(nama) == u.slug {
            u.slug.clone()
        } else {
            slug
        };
        if update!(u {
            nama: nama,
            slug: slug.as_str()
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Usaha tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(u { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Usaha tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&u)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let ditemukan = Usaha::find(id).await;
    let u = match ditemukan {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    if u.slug == "utama" {
        if let Ok(s) = Pengaturan::ambil().await {
            if s.mode_usaha == ModeUsaha::Satu {
                return balasan::galat(422, "Usaha Utama tidak bisa dihapus pada mode satu usaha");
            }
        }
    }
    // HAPUS permanen (FK cascade: bank/sumber/template/latihan ikut
    // terhapus; nomor & percakapan usaha_id-nya null). Menonaktifkan
    // lewat PATCH { aktif: false }.
    match u.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Usaha tidak bisa dihapus"),
    }
}
