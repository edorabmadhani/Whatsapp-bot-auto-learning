//! Pemanggil AI tunggal: `panggil(provider, model, sistem, user)`.
//! Dipakai auto-reply sekarang; latihan/juri/report memakai pintu yang sama.

use laravel::http::client;
use laravel::time::ToSpan;

use super::{GalatAi, oauth, preset};
use crate::models::ProviderAi;

/// Parse badan respons provider secara longgar. Sebagian router
/// (terbukti live 2026-12-05 pada 9router) menempelkan penutup SSE
/// `data: [DONE]` SETELAH badan JSON sehingga parse ketat gagal total
/// ("Balasan provider AI tidak memuat teks"); parser streaming berhenti
/// tepat di akhir nilai JSON pertama dan mengabaikan ekor itu.
fn parse_body(response: &client::Response) -> serde_json::Value {
    if let Ok(v) = response.json::<serde_json::Value>() {
        return v;
    }
    let teks = response.text();
    serde_json::Deserializer::from_str(&teks)
        .into_iter::<serde_json::Value>()
        .next()
        .and_then(Result::ok)
        .unwrap_or(serde_json::Value::Null)
}

async fn chat_completion(url: &str, token: &str, model: &str, sistem: &str, user: &str) -> Result<String, GalatAi> {
    let response = client::post(url)
        .token(token)
        .accept_json()
        .json(serde_json::json!({
            "model": model,
            // Batas keluaran eksplisit: beberapa provider/model memakai
            // bawaan sangat kecil (256 token di Workers AI) yang memotong
            // JSON terstruktur di tengah jalan (temuan audit ekstrak
            // 2026-12-05: finish_reason "length", 0 usulan lolos parse).
            // 1024 cukup untuk semua fungsi saat ini dan menjaga latensi.
            "max_tokens": 1024,
            "messages": [
                { "role": "system", "content": sistem },
                { "role": "user", "content": user },
            ],
        }))
        // 120 detik: model besar via router bisa lambat menghasilkan
        // keluaran panjang (ekstrak dokumen terbukti >30 dtk per batch,
        // 2026-12-05). Pemanggil sinkron di request HTTP tetap terpotong
        // batas middleware 30 dtk; batas longgar ini untuk job antrean.
        .timeout(120.seconds())
        .await
        .map_err(|_| GalatAi::baru("Provider AI tidak bisa dihubungi"))?;
    let status = response.status().as_u16();
    let body: serde_json::Value = parse_body(&response);
    if status == 401 || status == 403 {
        return Err(GalatAi::baru("Kredensial provider AI ditolak"));
    }
    if !(200..300).contains(&status) {
        return Err(GalatAi::baru(format!("Provider AI membalas status {status}")));
    }
    body["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| GalatAi::baru("Balasan provider AI tidak memuat teks"))
}

/// Catat kegagalan panggilan AI ke log error terpusat (sumber `ai`).
/// Pesan GalatAi adalah ringkasan aman — tidak pernah memuat kunci/token.
async fn catat_gagal_ai(provider: &ProviderAi, model: &str, aksi: &str, e: &GalatAi) {
    crate::log_error::catat(
        crate::log_error::ERROR,
        crate::log_error::AI,
        &format!("Panggilan AI gagal ({aksi}): {}", e.pesan),
        Some(serde_json::json!({
            "provider_id": provider.id,
            "provider": provider.nama,
            "model": model,
            "aksi": aksi,
        })),
        None,
        None,
    )
    .await;
}

/// Panggil model pada provider. Untuk oauth, token disegarkan dulu;
/// kegagalan refresh membatalkan panggilan (status provider ditandai).
pub async fn panggil(
    provider: &ProviderAi,
    model: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<String, GalatAi> {
    let hasil = panggil_inti(provider, model, pesan_sistem, pesan_user).await;
    if let Err(e) = &hasil {
        catat_gagal_ai(provider, model, "chat", e).await;
    }
    hasil
}

async fn panggil_inti(
    provider: &ProviderAi,
    model: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<String, GalatAi> {
    if !provider.aktif {
        return Err(GalatAi::baru("Provider AI tidak aktif"));
    }
    if provider.oauth() {
        let mut p = provider.clone();
        let token = oauth::access_token_segresh(&mut p).await?;
        let jenis = p.jenis_preset.clone().unwrap_or_default();
        let cfg = preset(&jenis);
        let Some(chat_url) = cfg.chat_url else {
            return Err(GalatAi::baru(
                "Preset OAuth ini tidak punya endpoint chat yang dikonfigurasi — menunggu pemilik",
            ));
        };
        return chat_completion(&chat_url, &token, model, pesan_sistem, pesan_user).await;
    }
    let base = provider
        .base_url
        .clone()
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| GalatAi::baru("Provider AI belum punya base_url"))?;
    let kunci: String = provider.api_key.as_deref().cloned().unwrap_or_default();
    if kunci.is_empty() {
        return Err(GalatAi::baru("Provider AI belum punya API key"));
    }
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    chat_completion(&url, &kunci, model, pesan_sistem, pesan_user).await
}

/// Deteksi model provider OAuth (F-OAUTH-1). Mengembalikan daftar model
/// + sumbernya: "live" bila endpoint model vendor menjawab (proxy CLI
/// Grok: `GET <dasar>/models` dengan token langganan), "kurasi" bila
/// memakai daftar bawaan per preset (backend Claude/ChatGPT/Antigravity
/// tidak menyediakan endpoint model untuk kredensial langganan).
/// Token disegarkan dulu; kegagalan refresh = galat (jujur, bukan daftar
/// kosong seperti perilaku lama).
pub async fn deteksi_model_oauth(provider: &mut ProviderAi) -> Result<(Vec<String>, &'static str), GalatAi> {
    let hasil = deteksi_model_oauth_inti(provider).await;
    if let Err(e) = &hasil {
        catat_gagal_ai(provider, "", "deteksi_model_oauth", e).await;
    }
    hasil
}

async fn deteksi_model_oauth_inti(provider: &mut ProviderAi) -> Result<(Vec<String>, &'static str), GalatAi> {
    let token = oauth::access_token_segresh(provider).await?;
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if let Some(chat_url) = cfg.chat_url.as_deref() {
        let dasar = chat_url.strip_suffix("/chat/completions").unwrap_or(chat_url);
        let url = format!("{}/models", dasar.trim_end_matches('/'));
        if let Ok(response) = client::get(url).token(&token).accept_json().timeout(20.seconds()).await {
            let status = response.status().as_u16();
            let body: serde_json::Value = parse_body(&response);
            if (200..300).contains(&status) {
                let model: Vec<String> = body["data"]
                    .as_array()
                    .map(|arr| arr.iter().filter_map(|m| m["id"].as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                if !model.is_empty() {
                    return Ok((model, "live"));
                }
            }
        }
    }
    Ok((super::model_kurasi(&jenis), "kurasi"))
}

/// Daftar model dari provider api_key (`GET <base>/models`).
pub async fn deteksi_model_api_key(provider: &ProviderAi) -> Result<Vec<String>, GalatAi> {
    let hasil = deteksi_model_api_key_inti(provider).await;
    if let Err(e) = &hasil {
        catat_gagal_ai(provider, "", "deteksi_model", e).await;
    }
    hasil
}

async fn deteksi_model_api_key_inti(provider: &ProviderAi) -> Result<Vec<String>, GalatAi> {
    let base = provider
        .base_url
        .clone()
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| GalatAi::baru("Provider AI belum punya base_url"))?;
    let kunci: String = provider.api_key.as_deref().cloned().unwrap_or_default();
    let response = client::get(format!("{}/models", base.trim_end_matches('/')))
        .token(&kunci)
        .accept_json()
        .timeout(20.seconds())
        .await
        .map_err(|_| GalatAi::baru("Provider AI tidak bisa dihubungi"))?;
    let status = response.status().as_u16();
    if status == 401 || status == 403 {
        return Err(GalatAi::baru("API key provider AI ditolak"));
    }
    if !(200..300).contains(&status) {
        return Err(GalatAi::baru(format!("Provider AI membalas status {status}")));
    }
    let body: serde_json::Value = parse_body(&response);
    let model = body["data"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|m| m["id"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    Ok(model)
}
