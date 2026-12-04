use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "provider_ai")]
pub struct ProviderAi {
    pub id: u64,
    pub nama: String,
    #[default]
    pub metode_auth: String,
    pub jenis_preset: Option<String>,
    pub base_url: Option<String>,
    #[serde(skip)]
    pub api_key: Option<Encrypted<String>>,
    #[serde(skip)]
    pub oauth_access: Option<Encrypted<String>>,
    #[serde(skip)]
    pub oauth_refresh: Option<Encrypted<String>>,
    #[serde(skip)]
    pub oauth_verifier: Option<Encrypted<String>>,
    pub oauth_state: Option<String>,
    pub oauth_kedaluwarsa_pada: Option<Timestamp>,
    #[default]
    pub status_koneksi: String,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl ProviderAi {
    pub fn oauth(&self) -> bool {
        self.metode_auth == "oauth"
    }
}
