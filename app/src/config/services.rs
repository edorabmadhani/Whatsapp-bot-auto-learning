use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Ultiwa {
    /// Email administrator utama (penerima tautan darurat `masuk:tautan`).
    #[env("WABOT_ADMIN_EMAIL")]
    pub superadmin_email: Option<String>,
    /// Email administrator tambahan yang boleh masuk lewat Google, dipisah
    /// koma/titik koma/baris baru. Digabung dengan `WABOT_ADMIN_EMAIL`.
    #[env("WABOT_ADMIN_EMAILS")]
    pub superadmin_emails: Option<String>,
    /// Login Google opsional: tombol Google hanya tampil bila diisi.
    #[env("GOOGLE_CLIENT_ID")]
    pub google_client_id: Option<String>,
    /// URL publik aplikasi — issuer OAuth MCP + dasar URL discovery.
    #[env("APP_URL", default = "http://localhost:8000")]
    pub app_url: String,
    #[env("KIRIM_API_URL", default = "https://api.kirim.ozolab.id/v1")]
    pub kirim_api_url: String,
    #[env("GATEWAY_URL", default = "http://127.0.0.1:13716")]
    pub gateway_url: String,
    #[env("GATEWAY_TOKEN")]
    pub gateway_token: Option<String>,
    /// Proxy yang header `X-Forwarded-*`-nya dipercaya kernel (daftar IP/CIDR
    /// dipisah koma). Bawaan hanya loopback: binary selalu di belakang
    /// cloudflared/nginx lokal. Tanpa ini header forward dibuang kernel dan
    /// validasi URL bertanda tangan (pintu darurat `masuk:tautan`) merekonstruksi
    /// skema http dari request asal, bukan https dari APP_URL — tautan selalu 403.
    #[env("TRUSTED_PROXIES", default = "127.0.0.1,::1")]
    pub trusted_proxies: String,
}

/// Konfigurasi OAuth preset langganan. Nilai bawaan publik per vendor
/// (client_id/authorize/token/scopes/redirect) hidup di `ai::preset`
/// (lihat docs/OAUTH-PRESETS.md); slot env di sini adalah OVERRIDE.
/// `client_secret` TIDAK PERNAH punya bawaan di kode/repo — hanya dari
/// env deploy (dipakai Antigravity, yang token endpoint-nya mewajibkan
/// secret client desktop Google).
#[derive(Debug, Clone, Section)]
pub struct OAuth {
    #[env("ULTIWA_OAUTH_CLAUDE_CLIENT_ID")]
    pub claude_client_id: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_AUTHORIZE_URL")]
    pub claude_authorize_url: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_TOKEN_URL")]
    pub claude_token_url: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_CHAT_URL")]
    pub claude_chat_url: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_MESSAGES_URL")]
    pub claude_messages_url: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_SCOPES")]
    pub claude_scopes: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_PKCE")]
    pub claude_pkce: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_CLIENT_SECRET")]
    pub claude_client_secret: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_REDIRECT_URI")]
    pub claude_redirect_uri: Option<String>,
    #[env("ULTIWA_OAUTH_CLAUDE_PROFIL_URL")]
    pub claude_profil_url: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_CLIENT_ID")]
    pub codex_client_id: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_AUTHORIZE_URL")]
    pub codex_authorize_url: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_TOKEN_URL")]
    pub codex_token_url: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_CHAT_URL")]
    pub codex_chat_url: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_SCOPES")]
    pub codex_scopes: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_PKCE")]
    pub codex_pkce: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_CLIENT_SECRET")]
    pub codex_client_secret: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_REDIRECT_URI")]
    pub codex_redirect_uri: Option<String>,
    #[env("ULTIWA_OAUTH_CODEX_PROFIL_URL")]
    pub codex_profil_url: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_CLIENT_ID")]
    pub antigravity_client_id: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_AUTHORIZE_URL")]
    pub antigravity_authorize_url: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_TOKEN_URL")]
    pub antigravity_token_url: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_CHAT_URL")]
    pub antigravity_chat_url: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_SCOPES")]
    pub antigravity_scopes: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_PKCE")]
    pub antigravity_pkce: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_CLIENT_SECRET")]
    pub antigravity_client_secret: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_REDIRECT_URI")]
    pub antigravity_redirect_uri: Option<String>,
    #[env("ULTIWA_OAUTH_ANTIGRAVITY_PROFIL_URL")]
    pub antigravity_profil_url: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_CLIENT_ID")]
    pub grok_client_id: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_AUTHORIZE_URL")]
    pub grok_authorize_url: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_TOKEN_URL")]
    pub grok_token_url: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_CHAT_URL")]
    pub grok_chat_url: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_SCOPES")]
    pub grok_scopes: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_PKCE")]
    pub grok_pkce: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_CLIENT_SECRET")]
    pub grok_client_secret: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_REDIRECT_URI")]
    pub grok_redirect_uri: Option<String>,
    #[env("ULTIWA_OAUTH_GROK_PROFIL_URL")]
    pub grok_profil_url: Option<String>,
    #[env("APP_URL", default = "http://localhost:8000")]
    pub app_url: String,
}
