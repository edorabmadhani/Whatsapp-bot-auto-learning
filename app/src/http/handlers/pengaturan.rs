use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::models::{ModeJalur, ModeUsaha, Pengaturan, User, nomor_valid};

async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => Ok(user),
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

pub async fn index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match Pengaturan::ambil().await {
        Ok(s) => balasan::ok(json!({
            "mode_jalur": s.mode_jalur,
            "mode_usaha": s.mode_usaha,
            "nomor_pemilik": s.nomor_pemilik,
            "autoreply_kata_handoff": crate::autoreply::kata_handoff().await,
            "autoreply_jeda_detik": crate::autoreply::jeda_detik().await,
        }))
        .into_response(),
        Err(_) => balasan::galat(500, "Pengaturan tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahPengaturan {
    pub mode_jalur: Option<String>,
    pub mode_usaha: Option<String>,
    pub nomor_pemilik: Option<String>,
    pub autoreply_kata_handoff: Option<Vec<String>>,
    pub autoreply_jeda_detik: Option<i64>,
}

pub async fn update(auth: Auth<User>, Valid(input): Valid<UbahPengaturan>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }

    if let Some(v) = &input.mode_jalur {
        let Some(mode) = ModeJalur::parse(v) else {
            return balasan::galat(422, "mode_jalur harus salah satu dari: cloud, baileys, campuran");
        };
        if Pengaturan::simpan("mode_jalur", mode.as_str()).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }
    if let Some(v) = &input.mode_usaha {
        let Some(mode) = ModeUsaha::parse(v) else {
            return balasan::galat(422, "mode_usaha harus salah satu dari: satu, multi");
        };
        if Pengaturan::simpan("mode_usaha", mode.as_str()).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }
    if let Some(v) = &input.nomor_pemilik {
        if v.is_empty() {
            let _ = Pengaturan::hapus("nomor_pemilik").await;
        } else if !nomor_valid(v) {
            return balasan::galat(422, "nomor_pemilik harus berformat 62 diikuti 8-13 digit");
        } else if Pengaturan::simpan("nomor_pemilik", v).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }

    if let Some(kata) = &input.autoreply_kata_handoff {
        let bersih: Vec<String> = kata.iter().map(|k| k.trim().to_lowercase()).filter(|k| !k.is_empty()).collect();
        let nilai = serde_json::to_string(&bersih).unwrap_or_else(|_| "[]".to_owned());
        if Pengaturan::simpan("autoreply.kata_handoff", &nilai).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }
    if let Some(jeda) = input.autoreply_jeda_detik {
        if jeda < 0 {
            return balasan::galat(422, "autoreply_jeda_detik tidak boleh negatif");
        }
        if Pengaturan::simpan("autoreply.jeda_detik", &jeda.to_string()).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }

    index(auth).await
}

