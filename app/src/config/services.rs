use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Ultiwa {
    #[env("ULTIWA_SUPERADMIN_EMAIL")]
    pub superadmin_email: Option<String>,
    #[env("KIRIM_API_URL", default = "https://api.kirim.ozolab.id/v1")]
    pub kirim_api_url: String,
    #[env("GATEWAY_URL", default = "http://127.0.0.1:13716")]
    pub gateway_url: String,
    #[env("GATEWAY_TOKEN")]
    pub gateway_token: Option<String>,
}
