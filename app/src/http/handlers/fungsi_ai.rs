use laravel::auth::Auth;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::handlers::usaha::wajib_login;
use crate::models::{FUNGSI, FungsiAi, ProviderAi, User};

pub async fn index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let semua = FungsiAi::query().get().await.unwrap_or_default();
    let items: Vec<_> = FUNGSI
        .iter()
        .map(|f| {
            let baris = semua.iter().find(|b| &b.fungsi == f);
            json!({
                "fungsi": f,
                "provider_ai_id": baris.and_then(|b| b.provider_ai_id),
                "model": baris.and_then(|b| b.model.clone()),
            })
        })
        .collect();
    balasan::ok(json!({ "items": items })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanFungsi {
    #[validate(required)]
    pub fungsi: String,
    pub provider_ai_id: Option<u64>,
    pub model: Option<String>,
}

pub async fn update(auth: Auth<User>, Valid(input): Valid<SimpanFungsi>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    if !FUNGSI.contains(&input.fungsi.as_str()) {
        return balasan::galat(
            422,
            "fungsi harus salah satu dari: balas, siswa, juri, report, sinonim, ekstrak",
        );
    }
    if let Some(pid) = input.provider_ai_id {
        match ProviderAi::find(pid).await {
            Ok(Some(_)) => {}
            Ok(None) => return balasan::galat(422, "provider_ai_id tidak ditemukan"),
            Err(_) => return balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
        }
    }
    let ada = FungsiAi::first_where(FungsiAi::fungsi.eq(input.fungsi.as_str())).await;
    let hasil = match ada {
        Ok(Some(mut b)) => {
            update!(b {
                provider_ai_id: input.provider_ai_id,
                model: input.model.as_deref().filter(|s| !s.is_empty()),
            })
            .await
        }
        Ok(None) => create!(FungsiAi {
            fungsi: input.fungsi.as_str(),
            provider_ai_id: input.provider_ai_id,
            model: input.model.as_deref().filter(|s| !s.is_empty()),
            dibuat_pada: laravel::now(),
        })
        .await
        .map(|_| ()),
        Err(_) => return balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
    };
    match hasil {
        Ok(()) => index(auth).await,
        Err(_) => balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
    }
}
