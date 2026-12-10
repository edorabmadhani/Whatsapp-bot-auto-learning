use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::akses_login;
use crate::http::tenant::PeranTenant;
use crate::models::{Persona, Usaha, User};

/// Persona CS satu usaha (maksimal satu per usaha). Persona mengatur
/// suara bot fungsi `balas` — dan otomatis CS latihan, karena keduanya
/// berbagi inti penjawab. Tanpa baris persona, usaha itu memakai
/// prompt bawaan.

fn ringkasan(p: &Persona) -> serde_json::Value {
    json!({
        "id": p.id, "usaha_id": p.usaha_id, "nama": p.nama,
        "karakter": p.karakter, "gaya_bahasa": p.gaya_bahasa,
        "instruksi_wajib": p.instruksi_wajib, "larangan": p.larangan,
    })
}

async fn wajib_usaha(id: u64) -> Result<Usaha, Response> {
    match Usaha::find(id).await {
        Ok(Some(u)) => Ok(u),
        Ok(None) => Err(balasan::galat(404, "Usaha tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Usaha tidak bisa dibaca")),
    }
}

pub async fn show(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Staf) {
        return r;
    }
    if let Err(r) = wajib_usaha(usaha_id).await {
        return r;
    }
    match Persona::untuk_usaha(usaha_id).await {
        Ok(p) => balasan::ok(json!({ "persona": p.as_ref().map(ringkasan) })).into_response(),
        Err(_) => balasan::galat(500, "Persona tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanPersona {
    pub nama: Option<String>,
    pub karakter: Option<String>,
    pub gaya_bahasa: Option<String>,
    pub instruksi_wajib: Option<String>,
    pub larangan: Option<String>,
}

fn bersih(mentah: Option<&str>) -> Option<String> {
    mentah.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Simpan persona usaha (buat baru atau timpa yang ada — satu per usaha).
pub async fn update(auth: Auth<User>, Params(usaha_id): Params<u64>, Valid(input): Valid<SimpanPersona>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    if let Err(r) = wajib_usaha(usaha_id).await {
        return r;
    }
    let Some(nama) = bersih(input.nama.as_deref()) else {
        return balasan::galat(422, "Nama bot persona wajib diisi");
    };
    let karakter = bersih(input.karakter.as_deref()).unwrap_or_default();
    let gaya = bersih(input.gaya_bahasa.as_deref()).unwrap_or_default();
    let wajib = bersih(input.instruksi_wajib.as_deref());
    let larangan = bersih(input.larangan.as_deref());

    let ada = match Persona::untuk_usaha(usaha_id).await {
        Ok(p) => p,
        Err(_) => return balasan::galat(500, "Persona tidak bisa dibaca"),
    };
    match ada {
        Some(mut p) => {
            let hasil = update!(p {
                nama: nama.as_str(),
                karakter: karakter.as_str(),
                gaya_bahasa: gaya.as_str(),
                instruksi_wajib: wajib.as_deref(),
                larangan: larangan.as_deref()
            })
            .await;
            match hasil {
                Ok(_) => balasan::ok(ringkasan(&p)).into_response(),
                Err(_) => balasan::galat(500, "Persona tidak bisa disimpan"),
            }
        }
        None => match create!(Persona {
            usaha_id: usaha_id,
            nama: nama.as_str(),
            karakter: karakter.as_str(),
            gaya_bahasa: gaya.as_str(),
            instruksi_wajib: wajib,
            larangan: larangan
        })
        .await
        {
            Ok(p) => (StatusCode::CREATED, balasan::ok(ringkasan(&p))).into_response(),
            Err(_) => balasan::galat(500, "Persona tidak bisa disimpan"),
        },
    }
}

/// Hapus persona usaha — DELETE permanen; CS usaha itu kembali ke
/// prompt bawaan. (Tidak ada konsep nonaktif untuk persona.)
pub async fn destroy(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let p = match Persona::untuk_usaha(usaha_id).await {
        Ok(Some(p)) => p,
        Ok(None) => return balasan::galat(404, "Persona tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Persona tidak bisa dibaca"),
    };
    match p.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Persona tidak bisa dihapus"),
    }
}
