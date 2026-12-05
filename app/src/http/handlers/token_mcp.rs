use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::models::percakapan::dari_epoch;
use crate::models::{TokenMcp, User, hash_token};

async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => Ok(user),
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

/// Masa berlaku token statis baru: bawaan 90 hari, maksimum 90 hari
/// (audit A2A 2026-12-05: token statis abadi adalah risiko tertinggi).
pub const MASA_BERLAKU_BAWAAN_HARI: i64 = 90;
pub const MASA_BERLAKU_MAKS_HARI: i64 = 90;

#[laravel::input]
#[validate(anyone)]
pub struct BuatToken {
    #[validate(required)]
    pub nama: String,
    #[validate(required)]
    pub cakupan: String,
    /// Masa berlaku dalam hari (1–90). Kosong = 90 hari.
    pub masa_berlaku_hari: Option<i64>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<BuatToken>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    if input.cakupan != "baca" && input.cakupan != "baca+ubah" {
        return balasan::galat(422, "cakupan harus baca atau baca+ubah");
    }
    let hari = input.masa_berlaku_hari.unwrap_or(MASA_BERLAKU_BAWAAN_HARI);
    if hari < 1 || hari > MASA_BERLAKU_MAKS_HARI {
        return balasan::galat(422, &format!("masa_berlaku_hari harus 1–{MASA_BERLAKU_MAKS_HARI} hari"));
    }
    let kedaluwarsa = dari_epoch(laravel::now().timestamp().as_second() + hari * 86400);
    let token = format!("ultiwa_mcp_{}", laravel::str::random(40));
    let hasil = create!(TokenMcp {
        nama: input.nama.as_str(),
        hash: hash_token(&token).as_str(),
        cakupan: input.cakupan.as_str(),
        kedaluwarsa_pada: Some(kedaluwarsa),
        terlindungi: false,
    })
    .await;
    match hasil {
        Ok(t) => (
            StatusCode::CREATED,
            balasan::ok(json!({
                "id": t.id,
                "token": token,
                "kedaluwarsa_pada": t.kedaluwarsa_pada.as_ref().map(|x| x.as_second()),
            })),
        )
            .into_response(),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibuat"),
    }
}

pub async fn index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match TokenMcp::query().get().await {
        Ok(semua) => {
            let daftar: Vec<_> = semua
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id,
                        "nama": t.nama,
                        "cakupan": t.cakupan,
                        "kedaluwarsa_pada": t.kedaluwarsa_pada,
                        "terlindungi": t.terlindungi,
                        "terakhir_dipakai_pada": t.terakhir_dipakai_pada,
                        "dicabut_pada": t.dicabut_pada,
                    })
                })
                .collect();
            balasan::ok(daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahTerlindungi {
    #[validate(required)]
    pub terlindungi: bool,
}

/// Panel: nyala/matikan status terlindungi satu token statis. Token
/// terlindungi tidak bisa dicabut lewat MCP (hanya dari panel).
pub async fn terlindungi(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahTerlindungi>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match TokenMcp::find(id).await {
        Ok(Some(mut t)) => match update!(t {
            terlindungi: input.terlindungi
        })
        .await
        {
            Ok(_) => balasan::ok(json!({ "id": id, "terlindungi": input.terlindungi })).into_response(),
            Err(_) => balasan::galat(500, "Status terlindungi tidak bisa diubah"),
        },
        Ok(None) => balasan::galat(404, "Token MCP tidak ditemukan"),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match TokenMcp::find(id).await {
        Ok(Some(mut t)) => match update!(t {
            dicabut_pada: laravel::now()
        })
        .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => balasan::galat(500, "Token MCP tidak bisa dicabut"),
        },
        Ok(None) => balasan::galat(404, "Token MCP tidak ditemukan"),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}
