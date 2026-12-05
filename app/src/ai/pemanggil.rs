//! Pemanggil AI tunggal: `panggil(provider, model, sistem, user)`.
//! Dipakai auto-reply sekarang; latihan/juri/report memakai pintu yang sama.

use laravel::http::client;
use laravel::model::update;
use laravel::time::ToSpan;

use super::{GalatAi, oauth, preset};
use crate::models::{FungsiAi, ProviderAi};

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

/// Klasifikasi galat panggilan chat — menentukan apakah fallback model
/// layak dicoba (permintaan pemilik 2026-12-05: "kalau model gagal, auto
/// cari model yang tersedia"). Hanya galat tingkat-MODEL yang boleh
/// memicu fallback; galat kredensial/jaringan adalah masalah provider
/// atau konfigurasi yang tidak akan sembuh dengan mengganti model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KelasGalat {
    /// Model mati/dipensiunkan/tidak dikenal di provider (410, 404, atau
    /// badan galat yang menandai model) → coba model berikutnya.
    ModelMati,
    /// 401/403 atau refresh OAuth gagal → jangan fallback.
    Kredensial,
    /// 429 → jangan fallback (jangan membakar model lain).
    BatasLaju,
    /// 5xx sisi provider → ulangi model yang sama satu kali, lalu gagal.
    Hulu,
    /// Provider tidak terjangkau sama sekali → jangan fallback.
    Jaringan,
    /// Lainnya (konfigurasi, balasan kosong, dll) → jangan fallback.
    Lainnya,
}

#[derive(Debug)]
struct GalatKelas {
    pesan: String,
    kelas: KelasGalat,
}

impl GalatKelas {
    fn baru(pesan: impl Into<String>, kelas: KelasGalat) -> Self {
        Self {
            pesan: pesan.into(),
            kelas,
        }
    }
}

/// Apakah badan galat provider menandai masalah MODEL (bukan masalah
/// lain)? Dicocokkan longgar dari teks JSON badan: penanda kuat
/// `model_not_found`, atau kata "model" bersama frasa tidak-ditemukan /
/// tidak-valid / dipensiunkan.
fn badan_menandai_model(body: &serde_json::Value) -> bool {
    let teks = body.to_string().to_lowercase();
    if teks.contains("model_not_found") {
        return true;
    }
    if !teks.contains("model") {
        return false;
    }
    [
        "not found",
        "not_found",
        "unknown",
        "invalid",
        "does not exist",
        "doesn't exist",
        "deprecated",
        "retired",
        "no longer",
        "tidak ditemukan",
        "tidak tersedia",
        "dipensiunkan",
    ]
    .iter()
    .any(|p| teks.contains(p))
}

fn klasifikasi_status(status: u16, body: &serde_json::Value) -> KelasGalat {
    match status {
        401 | 403 => KelasGalat::Kredensial,
        429 => KelasGalat::BatasLaju,
        410 | 404 => KelasGalat::ModelMati,
        400 => {
            if badan_menandai_model(body) {
                KelasGalat::ModelMati
            } else {
                KelasGalat::Lainnya
            }
        }
        500..=599 => {
            if badan_menandai_model(body) {
                KelasGalat::ModelMati
            } else {
                KelasGalat::Hulu
            }
        }
        _ => {
            if badan_menandai_model(body) {
                KelasGalat::ModelMati
            } else {
                KelasGalat::Lainnya
            }
        }
    }
}

async fn chat_completion(url: &str, token: &str, model: &str, sistem: &str, user: &str) -> Result<String, GalatKelas> {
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
        .map_err(|_| GalatKelas::baru("Provider AI tidak bisa dihubungi", KelasGalat::Jaringan))?;
    let status = response.status().as_u16();
    let body: serde_json::Value = parse_body(&response);
    if status == 401 || status == 403 {
        return Err(GalatKelas::baru(
            "Kredensial provider AI ditolak",
            KelasGalat::Kredensial,
        ));
    }
    if !(200..300).contains(&status) {
        let kelas = klasifikasi_status(status, &body);
        return Err(GalatKelas::baru(format!("Provider AI membalas status {status}"), kelas));
    }
    body["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| GalatKelas::baru("Balasan provider AI tidak memuat teks", KelasGalat::Lainnya))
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

/// Panggil model pada provider, SATU percobaan pada model yang diminta
/// persis (dipakai tombol Tes provider — menguji model tertentu harus
/// jujur, tidak boleh diam-diam diganti). Untuk oauth, token disegarkan
/// dulu; kegagalan refresh membatalkan panggilan (status provider
/// ditandai).
pub async fn panggil(
    provider: &ProviderAi,
    model: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<String, GalatAi> {
    match panggil_inti(provider, model, pesan_sistem, pesan_user).await {
        Ok(teks) => Ok(teks),
        Err(g) => {
            let e = GalatAi::baru(g.pesan);
            catat_gagal_ai(provider, model, "chat", &e).await;
            Err(e)
        }
    }
}

/// Batas total percobaan HTTP untuk satu panggilan ber-fallback
/// (model awal + kandidat dari daftar tersimpan provider).
const MAKS_PERCOBAAN: usize = 5;

/// Panggil model untuk satu FUNGSI AI dengan fallback model otomatis:
/// bila model yang diatur gagal di tingkat model (mati/dipensiunkan/
/// tidak dikenal), model berikutnya dari daftar model tersimpan
/// provider dicoba berurutan (maks [`MAKS_PERCOBAAN`] percobaan).
/// Model yang berhasil MEMULIHKAN fungsi: baris `fungsi_ai` diperbarui
/// ke model itu dan pergantiannya dicatat di log error (peringatan),
/// jadi panggilan berikutnya langsung memakai model yang bekerja.
pub async fn panggil_fungsi(
    fungsi: &str,
    provider: &ProviderAi,
    model: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<String, GalatAi> {
    match panggil_dengan_cadangan(provider, model, pesan_sistem, pesan_user).await {
        Ok((teks, model_dipakai)) => {
            if model_dipakai != model {
                sembuhkan_fungsi(fungsi, provider, model, &model_dipakai).await;
            }
            Ok(teks)
        }
        Err(e) => {
            catat_gagal_ai(provider, model, "chat", &e).await;
            Err(e)
        }
    }
}

/// Mesin fallback: kembalikan (teks, model yang berhasil). Galat non-
/// model (kredensial, batas laju, jaringan, konfigurasi) langsung
/// mengakhiri panggilan; galat 5xx mengulangi model yang sama satu kali.
async fn panggil_dengan_cadangan(
    provider: &ProviderAi,
    model_awal: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<(String, String), GalatAi> {
    let mut kandidat: Vec<String> = vec![model_awal.to_owned()];
    for m in provider.daftar_model_vec() {
        if !kandidat.contains(&m) {
            kandidat.push(m);
        }
    }
    let mut dicoba: Vec<String> = Vec::new();
    let mut percobaan = 0usize;
    let mut galat_terakhir = String::new();
    'kandidat: for model in &kandidat {
        let mut sudah_ulangi_hulu = false;
        loop {
            if percobaan >= MAKS_PERCOBAAN {
                break 'kandidat;
            }
            percobaan += 1;
            match panggil_inti(provider, model, pesan_sistem, pesan_user).await {
                Ok(teks) => return Ok((teks, model.clone())),
                Err(g) => {
                    galat_terakhir = g.pesan.clone();
                    match g.kelas {
                        KelasGalat::ModelMati => {
                            dicoba.push(model.clone());
                            break;
                        }
                        KelasGalat::Hulu if !sudah_ulangi_hulu && percobaan < MAKS_PERCOBAAN => {
                            sudah_ulangi_hulu = true;
                        }
                        _ => return Err(GalatAi::baru(g.pesan)),
                    }
                }
            }
        }
    }
    Err(GalatAi::baru(format!(
        "semua model pada provider {} gagal ({} model dicoba: {}); galat terakhir: {galat_terakhir}",
        provider.nama,
        dicoba.len(),
        dicoba.join(", "),
    )))
}

/// Pulihkan fungsi ke model yang terbukti bekerja + catat pergantiannya
/// ke log error (peringatan, sumber `ai`) agar pemilik bisa menelusuri
/// kenapa model fungsi berubah sendiri.
async fn sembuhkan_fungsi(fungsi: &str, provider: &ProviderAi, model_gagal: &str, model_baru: &str) {
    if let Ok(Some(mut f)) = FungsiAi::first_where(FungsiAi::fungsi.eq(fungsi)).await {
        if f.provider_ai_id == Some(provider.id) && f.model.as_deref() != Some(model_baru) {
            let baru = model_baru.to_owned();
            let _ = update!(f {
                model: Some(baru.as_str())
            })
            .await;
        }
    }
    crate::log_error::catat(
        crate::log_error::PERINGATAN,
        crate::log_error::AI,
        &format!(
            "Model fungsi {fungsi} diganti otomatis: {model_gagal} → {model_baru} (model lama gagal di provider {})",
            provider.nama
        ),
        Some(serde_json::json!({
            "fungsi": fungsi,
            "provider_id": provider.id,
            "model_gagal": model_gagal,
            "model_pengganti": model_baru,
        })),
        None,
        None,
    )
    .await;
}

async fn panggil_inti(
    provider: &ProviderAi,
    model: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<String, GalatKelas> {
    if !provider.aktif {
        return Err(GalatKelas::baru("Provider AI tidak aktif", KelasGalat::Lainnya));
    }
    if provider.oauth() {
        let mut p = provider.clone();
        let token = oauth::access_token_segresh(&mut p)
            .await
            .map_err(|e| GalatKelas::baru(e.pesan, KelasGalat::Kredensial))?;
        let jenis = p.jenis_preset.clone().unwrap_or_default();
        let cfg = preset(&jenis);
        let Some(chat_url) = cfg.chat_url else {
            return Err(GalatKelas::baru(
                "Preset OAuth ini tidak punya endpoint chat yang dikonfigurasi — menunggu pemilik",
                KelasGalat::Lainnya,
            ));
        };
        return chat_completion(&chat_url, &token, model, pesan_sistem, pesan_user).await;
    }
    let base = provider
        .base_url
        .clone()
        .filter(|b| !b.trim().is_empty())
        .ok_or_else(|| GalatKelas::baru("Provider AI belum punya base_url", KelasGalat::Lainnya))?;
    let kunci: String = provider.api_key.as_deref().cloned().unwrap_or_default();
    if kunci.is_empty() {
        return Err(GalatKelas::baru("Provider AI belum punya API key", KelasGalat::Lainnya));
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
