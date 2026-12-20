use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::akses_login;
use crate::http::balasan;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::percakapan::dari_epoch;
use crate::models::{TokenMcp, User, hash_token};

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

/// Token MCP memberi akses ke seluruh data platform lewat tool MCP yang
/// belum dipetakan per tenant — pembuatannya hanya untuk superadmin
/// platform. Tenant lain mendapat 404 (fitur tidak tersedia untuknya).
pub async fn store(auth: Auth<User>, Valid(input): Valid<BuatToken>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib_platform() {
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
    let token = format!("wabotlearning_mcp_{}", laravel::str::random(40));
    let hasil = create!(TokenMcp {
        nama: input.nama.as_str(),
        user_id: Some(akses.user.id),
        hash: hash_token(&token).as_str(),
        cakupan: input.cakupan.as_str(),
        kedaluwarsa_pada: Some(kedaluwarsa),
        terlindungi: false,
    })
    .await;
    match hasil {
        Ok(t) => {
            crate::audit::catat(&akses, "token_mcp.buat", None, Some(("token_mcp", t.id)), None).await;
            (
                StatusCode::CREATED,
                balasan::ok(json!({
                    "id": t.id,
                    "token": token,
                    "kedaluwarsa_pada": t.kedaluwarsa_pada.as_ref().map(|x| x.as_second()),
                })),
            )
                .into_response()
        }
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibuat"),
    }
}

/// Token milik pemanggil: platform melihat semua; tenant hanya token
/// bertenant miliknya (Admin ke atas) atau yang ia buat sendiri.
fn terlihat(akses: &Akses, t: &TokenMcp) -> bool {
    if akses.platform {
        return true;
    }
    t.user_id == Some(akses.user.id) || t.usaha_id.is_some_and(|u| akses.boleh(u, PeranTenant::Admin))
}

pub async fn index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    match TokenMcp::query().get().await {
        Ok(semua) => {
            let daftar: Vec<_> = semua
                .iter()
                .filter(|t| terlihat(&akses, t))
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
    let akses = akses_login!(auth);
    match TokenMcp::find(id).await {
        Ok(Some(mut t)) if terlihat(&akses, &t) => match update!(t {
            terlindungi: input.terlindungi
        })
        .await
        {
            Ok(_) => balasan::ok(json!({ "id": id, "terlindungi": input.terlindungi })).into_response(),
            Err(_) => balasan::galat(500, "Status terlindungi tidak bisa diubah"),
        },
        Ok(_) => balasan::galat(404, "Token MCP tidak ditemukan"),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    match TokenMcp::find(id).await {
        Ok(Some(mut t)) if terlihat(&akses, &t) => match update!(t {
            dicabut_pada: laravel::now()
        })
        .await
        {
            Ok(_) => {
                crate::audit::catat(&akses, "token_mcp.cabut", t.usaha_id, Some(("token_mcp", id)), None).await;
                StatusCode::NO_CONTENT.into_response()
            }
            Err(_) => balasan::galat(500, "Token MCP tidak bisa dicabut"),
        },
        Ok(_) => balasan::galat(404, "Token MCP tidak ditemukan"),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}
