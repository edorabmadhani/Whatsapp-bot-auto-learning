//! Pemanggil AI tunggal: `panggil(provider, model, sistem, user)`.
//! Dipakai auto-reply sekarang; latihan/juri/report memakai pintu yang sama.

use laravel::http::client;
use laravel::model::update;
use laravel::time::ToSpan;

use super::{GalatAi, TransportChat, oauth, preset};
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
pub enum KelasGalat {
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
    /// Provider/preset tidak punya transport chat yang terimplementasi
    /// (Gelombang 0 audit Juri OAuth) → ganti model percuma; lompat
    /// LINTAS PROVIDER ke provider yang bisa chat.
    TransportTidakDidukung,
    /// Balasan transport valid tapi nol blok teks (mis. hanya thinking)
    /// → perlakukan seperti model mati: model/provider lain.
    BalasanKosong,
    /// Balasan terpotong di tengah (stop_reason max_tokens) → ulangi
    /// sekali, lalu serahkan ke fallback lintas provider.
    BalasanTerpotong,
    /// Lainnya (konfigurasi, dll) → jangan fallback.
    Lainnya,
}

#[derive(Debug)]
pub struct GalatKelas {
    pub pesan: String,
    pub kelas: KelasGalat,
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

/// Prefix identitas Claude Code — blok system PERTAMA yang wajib pada
/// jalur OAuth langganan Anthropic (immutable; sama persis dengan yang
/// dipakai Claude Code dan konektor A2A pemilik yang terbukti live).
pub const PREFIX_SISTEM_CLAUDE_CODE: &str = "You are Claude Code, Anthropic's official CLI for Claude.";

const VERSI_ANTHROPIC: &str = "2023-06-01";
const BETA_ANTHROPIC: &str = "oauth-2025-04-20,claude-code-20250219";

/// Bangun badan permintaan Messages API Anthropic: system = array blok
/// (blok pertama prefix identitas Claude Code, blok kedua prompt sistem
/// WaBotLearning); messages TIDAK memuat role system.
pub fn bangun_body_anthropic(model: &str, sistem: &str, user: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        // 4096: nilai yang terbukti di jalur A2A Claude Code. Verdict
        // juri (JSON panjang) + blok thinking terbukti menembus batas
        // 1024 di live (stop_reason max_tokens, sesi ujian 2026-12-05).
        "max_tokens": 4096,
        "system": [
            { "type": "text", "text": PREFIX_SISTEM_CLAUDE_CODE },
            { "type": "text", "text": sistem },
        ],
        "messages": [
            { "role": "user", "content": user },
        ],
    })
}

/// Urai balasan Messages API: `content` adalah array blok — gabungkan
/// HANYA blok `text` (thinking/redacted_thinking/tool_use/blok asing
/// dilewati; mengambil content[0].text mentah adalah jebakan yang
/// membuat skor juri kosong senyap). Nol blok teks = BalasanKosong
/// eksplisit; stop_reason max_tokens = BalasanTerpotong.
pub fn parse_balasan_anthropic(body: &serde_json::Value) -> Result<String, GalatKelas> {
    let mut teks = String::new();
    if let Some(blok) = body["content"].as_array() {
        for b in blok {
            if b["type"].as_str() == Some("text")
                && let Some(t) = b["text"].as_str()
            {
                teks.push_str(t);
            }
        }
    }
    if body["stop_reason"].as_str() == Some("max_tokens") {
        return Err(GalatKelas::baru(
            "Balasan Anthropic terpotong (stop_reason max_tokens)",
            KelasGalat::BalasanTerpotong,
        ));
    }
    if teks.trim().is_empty() {
        return Err(GalatKelas::baru(
            "Balasan Anthropic tidak memuat blok teks",
            KelasGalat::BalasanKosong,
        ));
    }
    Ok(teks)
}

async fn kirim_anthropic(
    url: &str,
    token: &str,
    model: &str,
    sistem: &str,
    user: &str,
) -> Result<(u16, serde_json::Value), GalatKelas> {
    let response = client::post(url)
        .token(token)
        .header("anthropic-version", VERSI_ANTHROPIC)
        .header("anthropic-beta", BETA_ANTHROPIC)
        .accept_json()
        .json(bangun_body_anthropic(model, sistem, user))
        .timeout(120.seconds())
        .await
        .map_err(|_| GalatKelas::baru("Provider AI tidak bisa dihubungi", KelasGalat::Jaringan))?;
    let status = response.status().as_u16();
    Ok((status, parse_body(&response)))
}

/// Transport native Claude (Gelombang 1): Messages API dengan token
/// langganan OAuth. Siklus token: pra-penerbangan refresh bila sisa
/// umur <120 detik (single-flight per akun di lapisan oauth); 401 →
/// satu retry setelah refresh paksa; invalid_grant → akun terdegradasi
/// (status ditandai lapisan oauth) dan galat kelas Kredensial agar
/// fallback lintas provider mengambil alih.
async fn chat_anthropic(
    provider: &mut ProviderAi,
    cfg: &super::PresetOAuth,
    model: &str,
    sistem: &str,
    user: &str,
) -> Result<String, GalatKelas> {
    let url = cfg.messages_url.clone().ok_or_else(|| {
        GalatKelas::baru(
            "Preset claude belum punya endpoint Messages",
            KelasGalat::TransportTidakDidukung,
        )
    })?;
    let mut token = oauth::access_token_segresh_ambang(provider, 120)
        .await
        .map_err(|e| GalatKelas::baru(e.pesan, KelasGalat::Kredensial))?;
    let mut sudah_refresh_paksa = false;
    loop {
        let (status, body) = kirim_anthropic(&url, &token, model, sistem, user).await?;
        if status == 401 && !sudah_refresh_paksa {
            sudah_refresh_paksa = true;
            token = oauth::refresh_paksa_token(provider)
                .await
                .map_err(|e| GalatKelas::baru(e.pesan, KelasGalat::Kredensial))?;
            continue;
        }
        if (200..300).contains(&status) {
            return parse_balasan_anthropic(&body);
        }
        if status == 401 || status == 403 {
            return Err(GalatKelas::baru(
                "Kredensial provider AI ditolak",
                KelasGalat::Kredensial,
            ));
        }
        let kelas = klasifikasi_status(status, &body);
        return Err(GalatKelas::baru(format!("Provider AI membalas status {status}"), kelas));
    }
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
        Err(g) => {
            // Gelombang 0(a): kegagalan tingkat-PROVIDER (tidak ada
            // transport, kredensial/akun mati, semua model mati, hulu
            // gagal total) tidak akan sembuh di provider ini — lompat
            // lintas provider ke pool yang bisa chat.
            if kelas_pemicu_lintas(g.kelas) {
                match panggil_lintas_provider(provider, pesan_sistem, pesan_user).await {
                    Ok((teks, pengganti, model_dipakai)) => {
                        sembuhkan_fungsi_lintas(fungsi, provider, &g.pesan, &pengganti, &model_dipakai).await;
                        return Ok(teks);
                    }
                    Err(e2) => {
                        let gabungan = GalatAi::baru(format!("{}; {}", g.pesan, e2.pesan));
                        catat_gagal_ai(provider, model, "chat", &gabungan).await;
                        return Err(gabungan);
                    }
                }
            }
            let e = GalatAi::baru(g.pesan);
            catat_gagal_ai(provider, model, "chat", &e).await;
            Err(e)
        }
    }
}

/// Kelas galat yang menandai provider asal tidak bisa melayani —
/// pemicu fallback LINTAS provider (bukan sekadar ganti model).
fn kelas_pemicu_lintas(kelas: KelasGalat) -> bool {
    matches!(
        kelas,
        KelasGalat::TransportTidakDidukung
            | KelasGalat::Kredensial
            | KelasGalat::ModelMati
            | KelasGalat::Hulu
            | KelasGalat::BalasanKosong
            | KelasGalat::BalasanTerpotong
    )
}

/// Pool fallback lintas provider: semua provider AKTIF lain yang bisa
/// chat (transport terimplementasi), dicoba berurutan menurut id —
/// model awalnya model tersimpan pertamanya (atau kurasi pertama untuk
/// oauth), lalu daftar tersimpan penuh lewat mesin cadangan biasa.
/// Mengembalikan (teks, provider pemenang, model pemenang).
async fn panggil_lintas_provider(
    asal: &ProviderAi,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<(String, ProviderAi, String), GalatAi> {
    let semua = ProviderAi::query()
        .order_by(ProviderAi::id.asc())
        .get()
        .await
        .unwrap_or_default();
    let mut dicoba: Vec<String> = Vec::new();
    for cand in semua {
        // Isolasi tenant: cadangan hanya dari pemilik yang SAMA (provider
        // platform ↔ platform, BYOK tenant ↔ BYOK tenant itu) — prompt dan
        // kunci tenant lain tidak boleh tersentuh.
        if cand.id == asal.id || cand.usaha_id != asal.usaha_id || !cand.aktif || !super::bisa_chat_provider(&cand) {
            continue;
        }
        let Some(model_awal) = model_awal_provider(&cand) else {
            continue;
        };
        dicoba.push(cand.nama.clone());
        if let Ok((teks, model_dipakai)) = panggil_dengan_cadangan(&cand, &model_awal, pesan_sistem, pesan_user).await {
            return Ok((teks, cand, model_dipakai));
        }
    }
    Err(GalatAi::baru(format!(
        "fallback lintas provider gagal: {}",
        if dicoba.is_empty() {
            "tidak ada provider lain yang bisa chat".to_owned()
        } else {
            format!("provider dicoba: {}", dicoba.join(", "))
        }
    )))
}

/// Model awal untuk pool lintas provider: model tersimpan pertama;
/// untuk oauth tanpa deteksi tersimpan, model kurasi pertama preset.
fn model_awal_provider(p: &ProviderAi) -> Option<String> {
    if let Some(m) = p.daftar_model_vec().into_iter().next() {
        return Some(m);
    }
    if p.oauth() {
        let jenis = p.jenis_preset.as_deref().unwrap_or("");
        return super::model_kurasi(jenis).into_iter().next();
    }
    None
}

/// Pulihkan fungsi ke PROVIDER + model yang terbukti bekerja lewat
/// fallback lintas provider, dan catat sebagai peringatan sumber `ai`
/// (konteks lengkap: fungsi, provider gagal → pengganti, alasannya).
async fn sembuhkan_fungsi_lintas(
    fungsi: &str,
    asal: &ProviderAi,
    alasan: &str,
    pengganti: &ProviderAi,
    model_baru: &str,
) {
    // Hanya baris yang memakai provider asal (pemilik yang sama dengan
    // pengganti, lihat `panggil_lintas_provider`).
    let baris = FungsiAi::query()
        .filter(FungsiAi::fungsi.eq(fungsi) & FungsiAi::provider_ai_id.eq(asal.id))
        .get()
        .await
        .unwrap_or_default();
    for mut f in baris {
        let pid = pengganti.id;
        let baru = model_baru.to_owned();
        let _ = update!(f {
            provider_ai_id: Some(pid),
            model: Some(baru.as_str()),
        })
        .await;
    }
    crate::log_error::catat(
        crate::log_error::PERINGATAN,
        crate::log_error::AI,
        &format!(
            "Fungsi {fungsi} dipindah otomatis dari provider {} ke {} (model {}): {alasan}",
            asal.nama, pengganti.nama, model_baru
        ),
        Some(serde_json::json!({
            "fungsi": fungsi,
            "provider_gagal": asal.id,
            "provider_pengganti": pengganti.id,
            "model_pengganti": model_baru,
            "alasan": alasan,
        })),
        None,
        None,
    )
    .await;
}

/// Mesin fallback: kembalikan (teks, model yang berhasil). Galat non-
/// model (kredensial, batas laju, jaringan, konfigurasi) langsung
/// mengakhiri panggilan; galat 5xx/terpotong mengulangi model yang sama
/// satu kali; galat kosong diperlakukan seperti model mati.
async fn panggil_dengan_cadangan(
    provider: &ProviderAi,
    model_awal: &str,
    pesan_sistem: &str,
    pesan_user: &str,
) -> Result<(String, String), GalatKelas> {
    let mut kandidat: Vec<String> = vec![model_awal.to_owned()];
    for m in provider.daftar_model_vec() {
        if !kandidat.contains(&m) {
            kandidat.push(m);
        }
    }
    let mut dicoba: Vec<String> = Vec::new();
    let mut percobaan = 0usize;
    let mut galat_terakhir = String::new();
    let mut kelas_terakhir = KelasGalat::ModelMati;
    'kandidat: for model in &kandidat {
        let mut sudah_ulangi = false;
        loop {
            if percobaan >= MAKS_PERCOBAAN {
                break 'kandidat;
            }
            percobaan += 1;
            match panggil_inti(provider, model, pesan_sistem, pesan_user).await {
                Ok(teks) => return Ok((teks, model.clone())),
                Err(g) => {
                    galat_terakhir = g.pesan.clone();
                    kelas_terakhir = g.kelas;
                    match g.kelas {
                        KelasGalat::ModelMati | KelasGalat::BalasanKosong => {
                            dicoba.push(model.clone());
                            break;
                        }
                        KelasGalat::Hulu | KelasGalat::BalasanTerpotong
                            if !sudah_ulangi && percobaan < MAKS_PERCOBAAN =>
                        {
                            sudah_ulangi = true;
                        }
                        _ => return Err(g),
                    }
                }
            }
        }
    }
    Err(GalatKelas::baru(
        format!(
            "semua model pada provider {} gagal ({} model dicoba: {}); galat terakhir: {galat_terakhir}",
            provider.nama,
            dicoba.len(),
            dicoba.join(", "),
        ),
        kelas_terakhir,
    ))
}

/// Pulihkan fungsi ke model yang terbukti bekerja + catat pergantiannya
/// ke log error (peringatan, sumber `ai`) agar pemilik bisa menelusuri
/// kenapa model fungsi berubah sendiri.
async fn sembuhkan_fungsi(fungsi: &str, provider: &ProviderAi, model_gagal: &str, model_baru: &str) {
    let baris = FungsiAi::query()
        .filter(FungsiAi::fungsi.eq(fungsi) & FungsiAi::provider_ai_id.eq(provider.id))
        .get()
        .await
        .unwrap_or_default();
    for mut f in baris {
        if f.model.as_deref() != Some(model_baru) {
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
        let jenis = p.jenis_preset.clone().unwrap_or_default();
        let cfg = preset(&jenis);
        return match cfg.transport_untuk(&jenis) {
            TransportChat::Anthropic => chat_anthropic(&mut p, &cfg, model, pesan_sistem, pesan_user).await,
            TransportChat::OpenAiCompat => {
                let token = oauth::access_token_segresh(&mut p)
                    .await
                    .map_err(|e| GalatKelas::baru(e.pesan, KelasGalat::Kredensial))?;
                let Some(chat_url) = cfg.chat_url else {
                    return Err(GalatKelas::baru(
                        "Preset OAuth ini tidak punya endpoint chat yang dikonfigurasi — menunggu pemilik",
                        KelasGalat::TransportTidakDidukung,
                    ));
                };
                chat_completion(&chat_url, &token, model, pesan_sistem, pesan_user).await
            }
            transport => Err(GalatKelas::baru(
                format!(
                    "Preset OAuth {jenis} belum punya transport chat yang terimplementasi (transport {}) — menunggu pemilik",
                    transport.nama()
                ),
                KelasGalat::TransportTidakDidukung,
            )),
        };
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
