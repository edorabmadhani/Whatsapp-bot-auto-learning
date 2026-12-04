//! Provider AI: konfigurasi preset OAuth (slot env — TIDAK ada kredensial
//! karangan di kode), pemanggil chat completion, dan alur OAuth.

pub mod oauth;
pub mod pemanggil;

use laravel::model::update;

use crate::models::ProviderAi;

/// Preset OAuth yang dikenal ULTIWA (sama dengan preset OSC pemilik).
pub const PRESET_OAUTH: [&str; 4] = ["claude", "codex", "antigravity", "grok"];

#[derive(Debug, Clone, Default)]
pub struct PresetOAuth {
    pub client_id: Option<String>,
    pub authorize_url: Option<String>,
    pub token_url: Option<String>,
    pub chat_url: Option<String>,
    pub scopes: Option<String>,
    pub pkce: bool,
}

impl PresetOAuth {
    pub fn chat_url_is_set(&self) -> bool {
        self.chat_url.is_some()
    }

    pub fn terkonfigurasi(&self) -> bool {
        self.client_id.is_some() && self.authorize_url.is_some() && self.token_url.is_some()
    }
}

fn bersih(v: &Option<String>) -> Option<String> {
    v.clone().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// Slot konfigurasi preset dibaca dari section konfigurasi (env deploy:
/// ULTIWA_OAUTH_<PRESET>_CLIENT_ID / _AUTHORIZE_URL / _TOKEN_URL /
/// _CHAT_URL / _SCOPES / _PKCE). Kosong = belum dikonfigurasi.
pub fn preset(jenis: &str) -> PresetOAuth {
    let ikatan = laravel::config();
    let cfg = ikatan.section::<crate::config::services::OAuth>();
    let (cid, auth, token, chat, scopes, pkce) = match jenis {
        "claude" => (
            &cfg.claude_client_id, &cfg.claude_authorize_url, &cfg.claude_token_url,
            &cfg.claude_chat_url, &cfg.claude_scopes, &cfg.claude_pkce,
        ),
        "codex" => (
            &cfg.codex_client_id, &cfg.codex_authorize_url, &cfg.codex_token_url,
            &cfg.codex_chat_url, &cfg.codex_scopes, &cfg.codex_pkce,
        ),
        "antigravity" => (
            &cfg.antigravity_client_id, &cfg.antigravity_authorize_url, &cfg.antigravity_token_url,
            &cfg.antigravity_chat_url, &cfg.antigravity_scopes, &cfg.antigravity_pkce,
        ),
        "grok" => (
            &cfg.grok_client_id, &cfg.grok_authorize_url, &cfg.grok_token_url,
            &cfg.grok_chat_url, &cfg.grok_scopes, &cfg.grok_pkce,
        ),
        _ => return PresetOAuth::default(),
    };
    PresetOAuth {
        client_id: bersih(cid),
        authorize_url: bersih(auth),
        token_url: bersih(token),
        chat_url: bersih(chat),
        scopes: bersih(scopes),
        pkce: bersih(pkce).map(|v| v != "0").unwrap_or(true),
    }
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
        let _ = update!(p { status_koneksi: s.as_str() }).await;
    }
}
