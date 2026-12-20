use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{self, PeranTenant};
use crate::models::{ModeUsaha, Pengaturan, Usaha, User};

pub async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => {
            if tenant::akun_ditangguhkan(&user) {
                Err(balasan::galat(403, "Akun ditangguhkan"))
            } else {
                Ok(user)
            }
        }
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

fn ringkasan(u: &Usaha) -> serde_json::Value {
    json!({
        "id": u.id,
        "nama": u.nama,
        "slug": u.slug,
        "aktif": u.aktif,
    })
}

async fn buat_usaha(nama: &str) -> Result<Usaha, Response> {
    let nama = nama.trim();
    if nama.is_empty() {
        return Err(balasan::galat(422, "nama wajib diisi"));
    }
    let slug = Usaha::slug_unik(nama)
        .await
        .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))?;
    create!(Usaha {
        nama: nama,
        slug: slug.as_str(),
        dibuat_pada: laravel::now()
    })
    .await
    .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    // Usaha Utama selalu ada.
    let _ = Usaha::utama().await;
    let semua = match Usaha::query().order_by(Usaha::id.asc()).get().await {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    let cari = param
        .cari
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let tersaring: Vec<&Usaha> = semua
        .iter()
        .filter(|u| param.termasuk_nonaktif == Some(true) || u.aktif)
        .filter(|u| {
            cari.as_deref()
                .map(|c| u.nama.to_lowercase().contains(c))
                .unwrap_or(true)
        })
        .collect();
    let total = tersaring.len() as u64;
    let items: Vec<_> = tersaring
        .into_iter()
        .skip(param.offset() as usize)
        .take(param.per_halaman() as usize)
        .map(ringkasan)
        .collect();
    bungkus(items, total, &param).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanUsaha {
    #[validate(required)]
    pub nama: String,
}

/// Onboarding: buat usaha pertama bila belum ada usaha selain Utama.
pub async fn onboarding(auth: Auth<User>, Valid(input): Valid<SimpanUsaha>) -> Response {
    store(auth, Valid(input)).await
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanUsaha>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match Pengaturan::ambil().await {
        Ok(s) if s.mode_usaha == ModeUsaha::Satu => {
            return balasan::galat(422, "Mode satu usaha: hanya ada usaha Utama");
        }
        Ok(_) => {}
        Err(_) => return balasan::galat(500, "Pengaturan tidak bisa dibaca"),
    }
    match buat_usaha(&input.nama).await {
        Ok(u) => {
            crate::audit::catat_user(&user, "usaha.buat", Some(u.id), Some(("usaha", u.id)), None).await;
            (StatusCode::CREATED, balasan::ok(ringkasan(&u))).into_response()
        }
        Err(r) => r,
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahUsaha {
    pub nama: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahUsaha>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if let Err(r) = tenant::wajib_tenant(&user, id, PeranTenant::Admin).await {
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
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    // Menghapus usaha = keputusan owner (admin tidak cukup).
    if let Err(r) = tenant::wajib_tenant(&user, id, PeranTenant::Owner).await {
        return r;
    }
    let ditemukan = Usaha::find(id).await;
    let u = match ditemukan {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    crate::audit::catat_user(&user, "usaha.hapus", Some(id), Some(("usaha", id)), None).await;
    if u.slug == "utama" {
        if let Ok(s) = Pengaturan::ambil().await {
            if s.mode_usaha == ModeUsaha::Satu {
                return balasan::galat(422, "Usaha Utama tidak bisa dihapus pada mode satu usaha");
            }
        }
    }
    match u.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Usaha tidak bisa dihapus"),
    }
}
