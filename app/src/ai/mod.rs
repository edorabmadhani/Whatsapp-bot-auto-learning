//! Provider AI: konfigurasi preset OAuth (seluruhnya dari env), pemanggil chat
//! completion, dan alur OAuth.

pub mod oauth;
pub mod pemanggil;

use laravel::model::update;

use crate::models::ProviderAi;

/// Preset OAuth yang dikenal WaBotLearning (sama dengan preset OSC pemilik).
pub const PRESET_OAUTH: [&str; 4] = ["claude", "codex", "antigravity", "grok"];

/// Label tampil per preset di panel.
pub fn label_preset(jenis: &str) -> &'static str {
    match jenis {
        "claude" => "Claude",
        "codex" => "ChatGPT",
        "grok" => "X (Grok)",
        "antigravity" => "Antigravity",
        _ => "Custom",
    }
}

/// Transport chat satu preset/provider — kapabilitas chat DIMODELKAN di
/// sini, bukan lagi disimpulkan dari ada/tidaknya `chat_url` (akar masalah
/// audit Juri OAuth 2026-12-05: tiga backend langganan non-OpenAI tidak
/// punya adapter dan kegagalannya senyap). `OpenAiCompat` memakai
/// `chat_url`; varian lain punya builder/parser sendiri di pemanggil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransportChat {
    OpenAiCompat,
    Anthropic,
    CodexResponses,
    GeminiInternal,
    #[default]
    Tidak,
}

impl TransportChat {
    /// Nama stabil untuk API/UI/log.
    pub fn nama(&self) -> &'static str {
        match self {
            TransportChat::OpenAiCompat => "openai_compat",
            TransportChat::Anthropic => "anthropic",
            TransportChat::CodexResponses => "codex_responses",
            TransportChat::GeminiInternal => "gemini_internal",
            TransportChat::Tidak => "tidak",
        }
    }

    /// Apakah transport ini SUDAH terimplementasi di pemanggil.
    /// Gelombang 1: OpenAiCompat + Anthropic. Codex/Antigravity
    /// (Gelombang 2) terdaftar di enum tapi belum terimplementasi —
    /// kapabilitas panel/fallback membaca fungsi ini, jadi preset itu
    /// jujur "belum bisa chat" sampai adapternya mendarat.
    pub fn terimplementasi(&self) -> bool {
        matches!(self, TransportChat::OpenAiCompat | TransportChat::Anthropic)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PresetOAuth {
    pub client_id: Option<String>,
    pub authorize_url: Option<String>,
    pub token_url: Option<String>,
    pub chat_url: Option<String>,
    /// Endpoint Messages API Anthropic (transport Anthropic preset claude).
    pub messages_url: Option<String>,
    pub scopes: Option<String>,
    pub pkce: bool,
    /// Redirect URI yang terdaftar untuk client publik vendor. Bila terisi,
    /// alurnya varian KODE MANUAL: vendor hanya menerima redirect ini
    /// (halaman tampil-kode Anthropic / localhost CLI), jadi pemilik
    /// menempel kode ke panel. Kosong = callback server WaBotLearning.
    pub redirect_uri: Option<String>,
    /// Secret client — HANYA dari env deploy, tidak pernah bawaan kode.
    pub client_secret: Option<String>,
    /// Vendor mewajibkan client_secret di token endpoint (Google).
    pub butuh_secret: bool,
    /// Endpoint identitas akun untuk "Cek akun" (F-OAUTH-2): profil /
    /// userinfo OIDC vendor. Kosong untuk codex — identitasnya dibaca dari
    /// klaim id_token balasan token (tidak ada userinfo yang cocok).
    pub profil_url: Option<String>,
    /// Token endpoint meminta body JSON, bukan form (Anthropic).
    pub token_json: bool,
    /// Parameter tambahan authorize URL (mis. code=true, access_type=offline).
    pub param_tambahan: Vec<(String, String)>,
}

impl PresetOAuth {
    pub fn chat_url_is_set(&self) -> bool {
        self.chat_url.is_some()
    }

    /// Transport chat preset ini menurut registry: identitas preset
    /// menentukan backend-nya (Claude = Messages API Anthropic, Codex =
    /// Responses API ChatGPT, Antigravity = v1internal Gemini); preset
    /// lain (grok/custom) memakai endpoint OpenAI-compatible bila
    /// `chat_url` terisi.
    pub fn transport_untuk(&self, jenis: &str) -> TransportChat {
        match jenis {
            "claude" => TransportChat::Anthropic,
            "codex" => TransportChat::CodexResponses,
            "antigravity" => TransportChat::GeminiInternal,
            _ if self.chat_url.is_some() => TransportChat::OpenAiCompat,
            _ => TransportChat::Tidak,
        }
    }

    pub fn varian_manual(&self) -> bool {
        self.redirect_uri.is_some()
    }

    pub fn terkonfigurasi(&self) -> bool {
        self.client_id.is_some()
            && self.authorize_url.is_some()
            && self.token_url.is_some()
            && (!self.butuh_secret || self.client_secret.is_some())
    }

    /// Alasan jujur bila preset belum bisa dipakai (untuk UI).
    pub fn alasan_belum(&self) -> Option<String> {
        if self.terkonfigurasi() {
            return None;
        }
        if self.client_id.is_some() && self.butuh_secret && self.client_secret.is_none() {
            return Some(
                "Menunggu kredensial client dari pemilik: client_secret preset ini belum diisi di server (env deploy)."
                    .to_owned(),
            );
        }
        Some("Preset OAuth belum dikonfigurasi — menunggu pemilik mengisi kredensial client di server".to_owned())
    }
}

fn bersih(v: &Option<String>) -> Option<String> {
    v.clone().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Tidak ada bawaan vendor di kode: semua parameter OAuth (client_id,
/// endpoint, scope, redirect) diisi pemilik instalasi lewat slot env
/// `WABOT_OAUTH_<PRESET>_*`, sesuai aplikasi OAuth yang memang ia daftarkan
/// sendiri pada penyedia AI. Tanpa env, preset dianggap belum dikonfigurasi.
fn bawaan(_jenis: &str) -> PresetOAuth {
    PresetOAuth {
        pkce: true,
        ..Default::default()
    }
}

/// Konfigurasi preset efektif: bawaan terverifikasi, ditimpa slot env
/// `WABOT_OAUTH_<PRESET>_*` bila pemilik mengisinya di `.env` deploy.
pub fn preset(jenis: &str) -> PresetOAuth {
    if !PRESET_OAUTH.contains(&jenis) {
        return PresetOAuth::default();
    }
    let ikatan = laravel::config();
    let cfg = ikatan.section::<crate::config::services::OAuth>();
    let (cid, auth, token, chat, scopes, pkce, secret, redirect, profil) = match jenis {
        "claude" => (
            &cfg.claude_client_id,
            &cfg.claude_authorize_url,
            &cfg.claude_token_url,
            &cfg.claude_chat_url,
            &cfg.claude_scopes,
            &cfg.claude_pkce,
            &cfg.claude_client_secret,
            &cfg.claude_redirect_uri,
            &cfg.claude_profil_url,
        ),
        "codex" => (
            &cfg.codex_client_id,
            &cfg.codex_authorize_url,
            &cfg.codex_token_url,
            &cfg.codex_chat_url,
            &cfg.codex_scopes,
            &cfg.codex_pkce,
            &cfg.codex_client_secret,
            &cfg.codex_redirect_uri,
            &cfg.codex_profil_url,
        ),
        "antigravity" => (
            &cfg.antigravity_client_id,
            &cfg.antigravity_authorize_url,
            &cfg.antigravity_token_url,
            &cfg.antigravity_chat_url,
            &cfg.antigravity_scopes,
            &cfg.antigravity_pkce,
            &cfg.antigravity_client_secret,
            &cfg.antigravity_redirect_uri,
            &cfg.antigravity_profil_url,
        ),
        _ => (
            &cfg.grok_client_id,
            &cfg.grok_authorize_url,
            &cfg.grok_token_url,
            &cfg.grok_chat_url,
            &cfg.grok_scopes,
            &cfg.grok_pkce,
            &cfg.grok_client_secret,
            &cfg.grok_redirect_uri,
            &cfg.grok_profil_url,
        ),
    };
    let mut p = bawaan(jenis);
    if jenis == "claude"
        && let Some(v) = bersih(&cfg.claude_messages_url)
    {
        p.messages_url = Some(v);
    }
    if let Some(v) = bersih(cid) {
        p.client_id = Some(v);
    }
    if let Some(v) = bersih(auth) {
        p.authorize_url = Some(v);
    }
    if let Some(v) = bersih(token) {
        p.token_url = Some(v);
    }
    if let Some(v) = bersih(chat) {
        p.chat_url = Some(v);
    }
    if let Some(v) = bersih(scopes) {
        p.scopes = Some(v);
    }
    if let Some(v) = bersih(pkce) {
        p.pkce = v != "0";
    }
    if let Some(v) = bersih(secret) {
        p.client_secret = Some(v);
    }
    if let Some(v) = bersih(redirect) {
        p.redirect_uri = Some(v);
    }
    if let Some(v) = bersih(profil) {
        p.profil_url = Some(v);
    }
    p
}

/// Daftar model KURASI per preset OAuth (F-OAUTH-1; diperluas
/// 2026-12-04 atas permintaan pemilik "harusnya ada banyak"). Backend
/// langganan Claude/ChatGPT/Antigravity tidak menyediakan `GET /models`
/// OpenAI-style, jadi Deteksi model mengembalikan daftar bawaan ini:
/// KATALOG PENUH yang saat ini dilayani menurut dokumentasi model
/// RESMI tiap vendor (ID persis dari tabel resmi; yang sudah retired
/// di platform vendor TIDAK dimasukkan). Daftar ini MENU, bukan
/// jaminan: model yang tidak tercakup tier langganan pemilik akan
/// gagal saat Tes/pemakaian dengan galat vendor apa adanya. Grok: proxy CLI xAI punya endpoint model live (dipakai
/// lebih dulu, daftar ini hanya cadangannya bila endpoint live gagal).
pub fn model_kurasi(jenis: &str) -> Vec<String> {
    let daftar: &[&str] = match jenis {
        // Anthropic — Models overview + Model deprecations (status
        // Active; Opus 4.5 Deprecated tapi masih dilayani s/d
        // 2027-01-22). Sonnet 4.5/Opus 4.1/Opus 4/Sonnet 4 dan semua
        // 3.x sudah Retired → tidak dimasukkan.
        "claude" => &[
            "claude-fable-5-2",
            "claude-mythos-5-2",
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-1",
            "claude-mythos-5-1",
            "claude-fable-5",
            "claude-mythos-5",
            "claude-opus-5",
            "claude-sonnet-5",
            "claude-opus-4-8",
            "claude-opus-4-7",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
            "claude-opus-4-5-20251101",
            "claude-opus-4-5",
            "claude-haiku-4-5",
            "claude-haiku-4-5-20251001",
        ],
        // OpenAI — halaman model resmi Codex (developers.openai.com/
        // codex/models): jajaran produksi saat ini.
        "codex" => &[
            "gpt-5.5",
            "gpt-5.5-pro",
            "gpt-5.4",
            "gpt-5.4-mini",
            "gpt-5.3-codex",
            "gpt-5.3-codex-spark",
        ],
        // Google Antigravity — antigravity.google/docs/models (tabel
        // "Supported models", identifier CLI/API resmi). Claude di
        // Antigravity tampil per level thinking (<level> =
        // low|medium|high|max). "Orchestrator" (gemini-pro-
        // orchestrator) sengaja tidak dimasukkan: itu mode
        // planner+executor, bukan model yang bisa dipanggil langsung.
        "antigravity" => &[
            "gemini-4-neon",
            "gemini-4-carbon",
            "gemini-4-hydrogen",
            "gemini-4-argon",
            "gemini-3.8-flash",
            "gemini-3.7-flash",
            "gemini-3.6-flash",
            "gemini-3.1-pro-preview",
            "claude-sonnet-5-5-low",
            "claude-sonnet-5-5-medium",
            "claude-sonnet-5-5-high",
            "claude-sonnet-5-5-max",
            "claude-opus-5-5-low",
            "claude-opus-5-5-medium",
            "claude-opus-5-5-high",
            "claude-opus-5-5-max",
        ],
        // xAI — docs.x.ai Models (cadangan bila endpoint live gagal).
        "grok" => &[
            "grok-4.7",
            "grok-4.6",
            "grok-4.5",
            "grok-4.3",
            "grok-4.20-0309-reasoning",
            "grok-4.20-0309-non-reasoning",
            "grok-4.20-multi-agent-0309",
            "grok-build-0.1",
        ],
        _ => &[],
    };
    daftar.iter().map(|s| s.to_string()).collect()
}

/// Transport chat efektif satu provider: api_key selalu
/// OpenAI-compatible; oauth mengikuti registry preset.
pub fn transport_provider(p: &ProviderAi) -> TransportChat {
    if !p.oauth() {
        return TransportChat::OpenAiCompat;
    }
    let jenis = p.jenis_preset.as_deref().unwrap_or("");
    preset(jenis).transport_untuk(jenis)
}

/// Apakah provider ini bisa melayani panggilan chat saat ini (transport
/// terimplementasi). Dasar validasi penugasan Fungsi AI + pool fallback
/// lintas provider di pemanggil.
pub fn bisa_chat_provider(p: &ProviderAi) -> bool {
    transport_provider(p).terimplementasi()
}

pub fn app_url() -> String {
    let ikatan = laravel::config();
    ikatan
        .section::<crate::config::services::OAuth>()
        .app_url
        .trim_end_matches('/')
        .to_owned()
}

#[derive(Debug)]
pub struct GalatAi {
    pub pesan: String,
}

impl GalatAi {
    pub fn baru(pesan: impl Into<String>) -> Self {
        Self { pesan: pesan.into() }
    }
}

/// Simpan status koneksi provider (kegagalan refresh/dll) tanpa melempar.
pub async fn tandai_status(provider_id: u64, status: &str) {
    if let Ok(Some(mut p)) = ProviderAi::find(provider_id).await {
        let s = status.to_owned();
        let _ = update!(p {
            status_koneksi: s.as_str()
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::bawaan;

    /// Tanpa env, tidak ada preset yang dianggap terkonfigurasi: kode tidak
    /// membawa kredensial atau endpoint vendor mana pun.
    #[test]
    fn bawaan_tanpa_kredensial_vendor() {
        for jenis in ["claude", "codex", "grok", "antigravity"] {
            let p = bawaan(jenis);
            assert!(p.client_id.is_none(), "{jenis}");
            assert!(p.authorize_url.is_none(), "{jenis}");
            assert!(!p.terkonfigurasi(), "{jenis}");
        }
    }
}
