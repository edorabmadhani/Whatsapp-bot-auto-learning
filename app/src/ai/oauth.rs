//! Alur OAuth preset langganan: mulai (authorize URL + PKCE), callback
//! (tukar kode → token terenkripsi), dan refresh sebelum panggilan AI.

use laravel::http::client;
use laravel::model::update;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use super::{GalatAi, preset};
use crate::models::ProviderAi;
use crate::models::percakapan::dari_epoch;

fn base64url(data: &[u8]) -> String {
    // Tanpa dependensi base64: pakai hex untuk state; challenge PKCE butuh
    // base64url — implementasi ringkas di bawah.
    let tabel = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(tabel[(n >> 18) as usize & 63] as char);
        out.push(tabel[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(tabel[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(tabel[n as usize & 63] as char);
        }
    }
    out
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Bangun URL authorize untuk provider oauth. Galat jelas bila preset
/// belum dikonfigurasi (menunggu pemilik) — tidak ada redirect rusak.
pub async fn url_mulai(provider: &mut ProviderAi) -> Result<String, GalatAi> {
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if !cfg.terkonfigurasi() {
        return Err(GalatAi::baru(
            "Preset OAuth belum dikonfigurasi — menunggu pemilik mengisi kredensial client di server",
        ));
    }
    let state = laravel::str::random(32);
    let verifier = laravel::str::random(48);
    let redirect = format!("{}/auth/provider/{}/callback", super::app_url(), jenis);
    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&state={}",
        cfg.authorize_url.as_deref().unwrap_or_default(),
        url_encode(cfg.client_id.as_deref().unwrap_or_default()),
        url_encode(&redirect),
        url_encode(&state),
    );
    if let Some(scopes) = &cfg.scopes {
        url.push_str(&format!("&scope={}", url_encode(scopes)));
    }
    if cfg.pkce {
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        url.push_str(&format!(
            "&code_challenge={}&code_challenge_method=S256",
            url_encode(&challenge)
        ));
    }
    update!(provider {
        oauth_state: Some(state.as_str()),
        oauth_verifier: Some(verifier.as_str()),
    })
    .await
    .map_err(|_| GalatAi::baru("Status OAuth tidak bisa disimpan"))?;
    Ok(url)
}

struct BalasanToken {
    access: String,
    refresh: Option<String>,
    expires_in: Option<i64>,
}

async fn tukar_token(cfg: &super::PresetOAuth, form: serde_json::Value) -> Result<BalasanToken, GalatAi> {
    let token_url = cfg
        .token_url
        .clone()
        .ok_or_else(|| GalatAi::baru("Preset OAuth belum dikonfigurasi — menunggu pemilik"))?;
    let response = client::post(token_url)
        .form(form)
        .accept_json()
        .timeout(20.seconds())
        .await
        .map_err(|_| GalatAi::baru("Server OAuth preset tidak bisa dihubungi"))?;
    let status = response.status().as_u16();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if !(200..300).contains(&status) {
        return Err(GalatAi::baru(format!("Server OAuth preset membalas status {status}")));
    }
    let access = body["access_token"]
        .as_str()
        .ok_or_else(|| GalatAi::baru("Balasan token OAuth tidak memuat access_token"))?
        .to_owned();
    Ok(BalasanToken {
        access,
        refresh: body["refresh_token"].as_str().map(str::to_owned),
        expires_in: body["expires_in"].as_i64(),
    })
}

async fn simpan_token(provider: &mut ProviderAi, t: BalasanToken) -> Result<(), GalatAi> {
    let kedaluwarsa = t
        .expires_in
        .map(|d| dari_epoch(laravel::now().timestamp().as_second() + d));
    let refresh = t.refresh;
    let refresh_ref = refresh.as_deref();
    update!(provider {
        oauth_access: Some(t.access.as_str()),
        oauth_refresh: refresh_ref,
        oauth_kedaluwarsa_pada: kedaluwarsa,
        oauth_state: None::<String>,
        oauth_verifier: None::<&str>,
        status_koneksi: "terhubung",
    })
    .await
    .map_err(|_| GalatAi::baru("Token OAuth tidak bisa disimpan"))?;
    Ok(())
}

/// Selesaikan callback: verifikasi state lalu tukar kode.
pub async fn selesaikan_callback(
    provider: &mut ProviderAi,
    kode: &str,
    state: &str,
) -> Result<(), GalatAi> {
    if provider.oauth_state.as_deref() != Some(state) {
        return Err(GalatAi::baru("State OAuth tidak cocok"));
    }
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if !cfg.terkonfigurasi() {
        return Err(GalatAi::baru(
            "Preset OAuth belum dikonfigurasi — menunggu pemilik",
        ));
    }
    let verifier: String = provider.oauth_verifier.as_deref().cloned().unwrap_or_default();
    let redirect = format!("{}/auth/provider/{}/callback", super::app_url(), jenis);
    let mut form = serde_json::json!({
        "grant_type": "authorization_code",
        "code": kode,
        "redirect_uri": redirect,
        "client_id": cfg.client_id.clone().unwrap_or_default(),
    });
    if cfg.pkce && !verifier.is_empty() {
        form["code_verifier"] = serde_json::Value::String(verifier);
    }
    let token = tukar_token(&cfg, form).await?;
    simpan_token(provider, token).await
}

/// Segarkan access token bila kedaluwarsa / <60 detik lagi. Kegagalan
/// refresh menandai provider `gagal` dan membatalkan panggilan (tanpa
/// fallback diam-diam). Mengembalikan access token yang siap pakai.
pub async fn access_token_segresh(provider: &mut ProviderAi) -> Result<String, GalatAi> {
    let sekarang = laravel::now().timestamp().as_second();
    let kedaluwarsa = provider.oauth_kedaluwarsa_pada.map(|t| t.as_second());
    let perlu_refresh = kedaluwarsa.map(|k| k - sekarang < 60).unwrap_or(true);
    let access: String = provider.oauth_access.as_deref().cloned().unwrap_or_default();
    if !perlu_refresh && !access.is_empty() {
        return Ok(access);
    }
    let refresh: String = provider.oauth_refresh.as_deref().cloned().unwrap_or_default();
    if refresh.is_empty() {
        super::tandai_status(provider.id, "kedaluwarsa").await;
        return Err(GalatAi::baru(
            "Token OAuth kedaluwarsa dan tidak ada refresh token — hubungkan ulang provider",
        ));
    }
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    let form = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh,
        "client_id": cfg.client_id.clone().unwrap_or_default(),
    });
    match tukar_token(&cfg, form).await {
        Ok(token) => {
            let access_baru = token.access.clone();
            // Refresh token lama dipertahankan bila server tidak mengirim baru.
            let token = BalasanToken {
                refresh: token.refresh.or(Some(refresh)),
                ..token
            };
            simpan_token(provider, token).await?;
            Ok(access_baru)
        }
        Err(e) => {
            super::tandai_status(provider.id, "gagal").await;
            Err(GalatAi::baru(format!(
                "Refresh token OAuth gagal (status koneksi: gagal): {}",
                e.pesan
            )))
        }
    }
}
