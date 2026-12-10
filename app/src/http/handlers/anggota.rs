//! Anggota tenant + undangan (Fase 1/3/4). Token undangan hanya
//! ditampilkan sekali; di database hanya hash-nya. Undangan hanya bisa
//! diterima oleh akun dengan email yang sama dan terverifikasi.

use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::akses_login;
use crate::http::balasan;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::percakapan::dari_epoch;
use crate::models::{AnggotaUsaha, Undangan, User, hash_token};

const MASA_UNDANGAN_DETIK: i64 = 7 * 86_400;

fn sekarang() -> i64 {
    laravel::now().timestamp().as_second()
}

fn email_wajar(email: &str) -> bool {
    let e = email.trim();
    e.len() <= 190
        && e.matches('@').count() == 1
        && !e.starts_with('@')
        && !e.ends_with('@')
        && e.split('@').nth(1).is_some_and(|d| d.contains('.') && !d.ends_with('.'))
        && !e.contains(char::is_whitespace)
}

async fn ringkas_anggota(a: &AnggotaUsaha) -> serde_json::Value {
    let u = User::find(a.user_id).await.ok().flatten();
    json!({
        "user_id": a.user_id,
        "nama": u.as_ref().map(|u| u.name.clone()),
        "email": u.as_ref().map(|u| u.email.clone()),
        "peran": a.peran,
        "status": a.status,
    })
}

pub async fn index(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Staf) {
        return r;
    }
    let semua = AnggotaUsaha::query()
        .filter(AnggotaUsaha::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    let mut items = Vec::new();
    for a in &semua {
        items.push(ringkas_anggota(a).await);
    }
    balasan::ok(json!({ "items": items })).into_response()
}

async fn jumlah_owner(usaha_id: u64) -> usize {
    AnggotaUsaha::query()
        .filter(AnggotaUsaha::usaha_id.eq(usaha_id) & AnggotaUsaha::status.eq("aktif"))
        .get()
        .await
        .unwrap_or_default()
        .iter()
        .filter(|a| a.peran == "owner")
        .count()
}

async fn muat_anggota(usaha_id: u64, user_id: u64) -> Result<AnggotaUsaha, Response> {
    match AnggotaUsaha::first_where(AnggotaUsaha::usaha_id.eq(usaha_id) & AnggotaUsaha::user_id.eq(user_id)).await {
        Ok(Some(a)) => Ok(a),
        Ok(None) => Err(balasan::galat(404, "Anggota tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Anggota tidak bisa dibaca")),
    }
}

/// Admin hanya boleh mengurus staf/admin; menyentuh owner atau menjadikan
/// seseorang owner khusus owner (atau platform).
fn boleh_atur(akses: &Akses, usaha_id: u64, peran_sasaran: PeranTenant) -> bool {
    match akses.peran_di(usaha_id) {
        Some(PeranTenant::Owner) => true,
        Some(PeranTenant::Admin) => peran_sasaran < PeranTenant::Owner,
        _ => false,
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahAnggota {
    #[validate(required)]
    pub peran: String,
}

pub async fn update(
    auth: Auth<User>,
    Params((usaha_id, user_id)): Params<(u64, u64)>,
    Valid(input): Valid<UbahAnggota>,
) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let Some(peran_baru) = PeranTenant::parse(&input.peran) else {
        return balasan::galat(422, "peran harus owner, admin, atau staf");
    };
    let mut a = match muat_anggota(usaha_id, user_id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let peran_lama = PeranTenant::parse(&a.peran).unwrap_or(PeranTenant::Staf);
    if !boleh_atur(&akses, usaha_id, peran_baru) || !boleh_atur(&akses, usaha_id, peran_lama) {
        return balasan::galat(403, "Hanya owner yang boleh mengubah peran owner");
    }
    if peran_lama == PeranTenant::Owner && peran_baru != PeranTenant::Owner && jumlah_owner(usaha_id).await <= 1 {
        return balasan::galat(422, "Usaha harus punya minimal satu owner");
    }
    if update!(a { peran: peran_baru.as_str() }).await.is_err() {
        return balasan::galat(500, "Peran tidak bisa disimpan");
    }
    crate::audit::catat(
        &akses,
        "anggota.ubah_peran",
        Some(usaha_id),
        Some(("user", user_id)),
        Some(json!({ "dari": peran_lama.as_str(), "ke": peran_baru.as_str() })),
    )
    .await;
    balasan::ok(ringkas_anggota(&a).await).into_response()
}

pub async fn destroy(auth: Auth<User>, Params((usaha_id, user_id)): Params<(u64, u64)>) -> Response {
    let akses = akses_login!(auth);
    // Keluar sendiri selalu boleh (selama bukan owner terakhir).
    let diri_sendiri = akses.user.id == user_id;
    if !diri_sendiri {
        if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
            return r;
        }
    } else if let Err(r) = akses.wajib(usaha_id, PeranTenant::Staf) {
        return r;
    }
    let a = match muat_anggota(usaha_id, user_id).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let peran = PeranTenant::parse(&a.peran).unwrap_or(PeranTenant::Staf);
    if !diri_sendiri && !boleh_atur(&akses, usaha_id, peran) {
        return balasan::galat(403, "Hanya owner yang boleh mengeluarkan owner");
    }
    if peran == PeranTenant::Owner && jumlah_owner(usaha_id).await <= 1 {
        return balasan::galat(422, "Owner terakhir tidak bisa dikeluarkan");
    }
    if a.delete().await.is_err() {
        return balasan::galat(500, "Anggota tidak bisa dikeluarkan");
    }
    crate::audit::catat(&akses, "anggota.keluarkan", Some(usaha_id), Some(("user", user_id)), None).await;
    StatusCode::NO_CONTENT.into_response()
}

// ---------- Undangan ----------

#[laravel::input]
#[validate(anyone)]
pub struct BuatUndangan {
    #[validate(required)]
    pub email: String,
    pub peran: Option<String>,
}

pub async fn undangan_store(
    auth: Auth<User>,
    Params(usaha_id): Params<u64>,
    Valid(input): Valid<BuatUndangan>,
) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let email = input.email.trim().to_lowercase();
    if !email_wajar(&email) {
        return balasan::galat(422, "Format email tidak valid");
    }
    let peran = input.peran.as_deref().unwrap_or("staf");
    let Some(peran_t) = PeranTenant::parse(peran) else {
        return balasan::galat(422, "peran harus owner, admin, atau staf");
    };
    if !boleh_atur(&akses, usaha_id, peran_t) {
        return balasan::galat(403, "Hanya owner yang boleh mengundang owner");
    }
    let (maks, jendela) = crate::batas::bawaan::UNDANGAN;
    if !crate::batas::izinkan(&format!("undangan:{usaha_id}:{}", akses.user.email), maks, jendela) {
        return balasan::galat(429, "Terlalu banyak undangan — coba lagi nanti");
    }
    if let Err(k) = crate::kuota::cek_anggota(usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    if let Ok(Some(u)) = User::first_where(User::email.eq(email.as_str())).await {
        let sudah = AnggotaUsaha::first_where(
            AnggotaUsaha::usaha_id.eq(usaha_id) & AnggotaUsaha::user_id.eq(u.id) & AnggotaUsaha::status.eq("aktif"),
        )
        .await
        .ok()
        .flatten();
        if sudah.is_some() {
            return balasan::galat(422, "Pengguna itu sudah menjadi anggota");
        }
    }
    let token = format!("ultiwa_und_{}", laravel::str::random(40));
    let kedaluwarsa = dari_epoch(sekarang() + MASA_UNDANGAN_DETIK);
    let dibuat = create!(Undangan {
        usaha_id: usaha_id,
        email: email.as_str(),
        peran: peran,
        token_hash: hash_token(&token).as_str(),
        kedaluwarsa_pada: kedaluwarsa,
        dibuat_oleh: Some(akses.user.id),
    })
    .await;
    match dibuat {
        Ok(u) => {
            crate::audit::catat(
                &akses,
                "undangan.buat",
                Some(usaha_id),
                Some(("undangan", u.id)),
                Some(json!({ "email": email, "peran": peran })),
            )
            .await;
            (
                StatusCode::CREATED,
                balasan::ok(json!({
                    "id": u.id,
                    "email": u.email,
                    "peran": u.peran,
                    "token": token,
                    "kedaluwarsa_pada": u.kedaluwarsa_pada.as_second(),
                })),
            )
                .into_response()
        }
        Err(_) => balasan::galat(500, "Undangan tidak bisa dibuat"),
    }
}

pub async fn undangan_index(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let sekarang = sekarang();
    let semua = Undangan::query()
        .filter(Undangan::usaha_id.eq(usaha_id) & Undangan::dipakai_pada.is_null())
        .get()
        .await
        .unwrap_or_default();
    let items: Vec<_> = semua
        .iter()
        .map(|u| {
            json!({
                "id": u.id, "email": u.email, "peran": u.peran,
                "kedaluwarsa_pada": u.kedaluwarsa_pada.as_second(),
                "jumlah_kirim": u.jumlah_kirim,
                "status": if u.kedaluwarsa_pada.as_second() > sekarang { "menunggu" } else { "kedaluwarsa" },
            })
        })
        .collect();
    balasan::ok(json!({ "items": items })).into_response()
}

pub async fn undangan_destroy(auth: Auth<User>, Params((usaha_id, id)): Params<(u64, u64)>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    match Undangan::find(id).await {
        Ok(Some(u)) if u.usaha_id == usaha_id => {
            if u.delete().await.is_err() {
                return balasan::galat(500, "Undangan tidak bisa dibatalkan");
            }
            crate::audit::catat(&akses, "undangan.batal", Some(usaha_id), Some(("undangan", id)), None).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(_) => balasan::galat(404, "Undangan tidak ditemukan"),
        Err(_) => balasan::galat(500, "Undangan tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct TerimaUndangan {
    #[validate(required)]
    pub token: String,
}

pub async fn terima(auth: Auth<User>, Valid(input): Valid<TerimaUndangan>) -> Response {
    let akses = akses_login!(auth);
    let user = &akses.user;
    if !crate::batas::izinkan(&format!("undangan_terima:{}", user.email), 10, std::time::Duration::from_secs(600)) {
        return balasan::galat(429, "Terlalu banyak percobaan — coba lagi nanti");
    }
    // Jawaban seragam supaya token valid/tidak/milik orang lain tak bisa dibedakan.
    let tidak_ada = || balasan::galat(404, "Undangan tidak ditemukan atau sudah tidak berlaku");
    let hash = hash_token(input.token.trim());
    let Ok(Some(mut und)) = Undangan::first_where(Undangan::token_hash.eq(hash.as_str())).await else {
        return tidak_ada();
    };
    if und.dipakai_pada.is_some() || und.kedaluwarsa_pada.as_second() <= sekarang() {
        return tidak_ada();
    }
    if !und.email.eq_ignore_ascii_case(user.email.trim()) || user.email_verified_at.is_none() {
        return tidak_ada();
    }
    let ada = AnggotaUsaha::first_where(AnggotaUsaha::usaha_id.eq(und.usaha_id) & AnggotaUsaha::user_id.eq(user.id))
        .await
        .ok()
        .flatten();
    if ada.as_ref().is_some_and(|a| a.status == "aktif") {
        return balasan::galat(422, "Anda sudah menjadi anggota usaha ini");
    }
    if let Err(k) = crate::kuota::cek_anggota(und.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let hasil = match ada {
        Some(mut a) => update!(a { peran: und.peran.as_str(), status: "aktif" }).await.map(|_| ()),
        None => create!(AnggotaUsaha {
            usaha_id: und.usaha_id,
            user_id: user.id,
            peran: und.peran.as_str(),
            status: "aktif",
        })
        .await
        .map(|_| ()),
    };
    if hasil.is_err() {
        return balasan::galat(500, "Undangan tidak bisa diterima");
    }
    let usaha_id = und.usaha_id;
    let peran = und.peran.clone();
    let _ = update!(und { dipakai_pada: laravel::now() }).await;
    crate::audit::catat(&akses, "undangan.terima", Some(usaha_id), Some(("user", user.id)), Some(json!({ "peran": peran }))).await;
    balasan::ok(json!({ "usaha_id": usaha_id, "peran": peran })).into_response()
}

/// `POST /api/usaha/{id}/undangan/{undangan_id}/kirim-ulang` — token baru,
/// masa berlaku diperpanjang, token lama tidak berlaku lagi.
pub async fn undangan_kirim_ulang(
    auth: Auth<User>,
    Params((usaha_id, id)): Params<(u64, u64)>,
) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    if !crate::batas::izinkan_persisten(
        &format!("undangan_ulang:{usaha_id}:{}", akses.user.email),
        20,
        std::time::Duration::from_secs(3600),
    )
    .await
    {
        return balasan::galat(429, "Terlalu banyak kirim ulang undangan — coba lagi nanti");
    }
    match Undangan::find(id).await {
        Ok(Some(mut u)) if u.usaha_id == usaha_id && u.dipakai_pada.is_none() => {
            let token = format!("ultiwa_und_{}", laravel::str::random(40));
            let kedaluwarsa = dari_epoch(sekarang() + MASA_UNDANGAN_DETIK);
            let jumlah = u.jumlah_kirim + 1;
            let hash = hash_token(&token);
            if update!(u {
                token_hash: hash.as_str(),
                kedaluwarsa_pada: kedaluwarsa,
                jumlah_kirim: jumlah,
                dikirim_ulang_pada: laravel::now(),
            })
            .await
            .is_err()
            {
                return balasan::galat(500, "Undangan tidak bisa dikirim ulang");
            }
            crate::audit::catat(&akses, "undangan.kirim_ulang", Some(usaha_id), Some(("undangan", id)), None).await;
            balasan::ok(json!({
                "id": u.id, "email": u.email, "peran": u.peran, "token": token,
                "kedaluwarsa_pada": u.kedaluwarsa_pada.as_second(),
                "jumlah_kirim": jumlah, "status": "menunggu",
            }))
            .into_response()
        }
        Ok(_) => balasan::galat(404, "Undangan tidak ditemukan"),
        Err(_) => balasan::galat(500, "Undangan tidak bisa dibaca"),
    }
}
