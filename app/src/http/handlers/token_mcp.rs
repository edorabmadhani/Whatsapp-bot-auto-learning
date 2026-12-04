use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::models::{TokenMcp, User, hash_token};

async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => Ok(user),
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct BuatToken {
    #[validate(required)]
    pub nama: String,
    #[validate(required)]
    pub cakupan: String,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<BuatToken>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    if input.cakupan != "baca" && input.cakupan != "baca+ubah" {
        return balasan::galat(422, "cakupan harus baca atau baca+ubah");
    }
    let token = format!("ultiwa_mcp_{}", laravel::str::random(40));
    let hasil = create!(TokenMcp {
        nama: input.nama.as_str(),
        hash: hash_token(&token).as_str(),
        cakupan: input.cakupan.as_str(),
    })
    .await;
    match hasil {
        Ok(t) => (
            StatusCode::CREATED,
            balasan::ok(json!({ "id": t.id, "token": token })),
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
                .map(|t| json!({
                    "id": t.id,
                    "nama": t.nama,
                    "cakupan": t.cakupan,
                    "terakhir_dipakai_pada": t.terakhir_dipakai_pada,
                    "dicabut_pada": t.dicabut_pada,
                }))
                .collect();
            balasan::ok(daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match TokenMcp::find(id).await {
        Ok(Some(mut t)) => match update!(t { dicabut_pada: laravel::now() }).await {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => balasan::galat(500, "Token MCP tidak bisa dicabut"),
        },
        Ok(None) => balasan::galat(404, "Token MCP tidak ditemukan"),
        Err(_) => balasan::galat(500, "Token MCP tidak bisa dibaca"),
    }
}
