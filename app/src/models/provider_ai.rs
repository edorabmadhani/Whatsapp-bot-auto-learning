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
    #[serde(skip)]
    pub oauth_id_token: Option<Encrypted<String>>,
    pub akun_email: Option<String>,
    pub akun_nama: Option<String>,
    pub terakhir_cek_pada: Option<Timestamp>,
    pub daftar_model: Option<String>,
    pub sumber_model: Option<String>,
    pub model_dideteksi_pada: Option<Timestamp>,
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

    /// Daftar model hasil deteksi terakhir yang tersimpan (JSON array).
    /// Kosong bila provider belum pernah dideteksi.
    pub fn daftar_model_vec(&self) -> Vec<String> {
        self.daftar_model
            .as_deref()
            .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
            .unwrap_or_default()
    }
}
