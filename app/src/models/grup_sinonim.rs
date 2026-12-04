use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "grup_sinonim")]
pub struct GrupSinonim {
    pub id: u64,
    /// NULL = kamus dasar global (terkunci dari API).
    pub usaha_id: Option<u64>,
    pub label: String,
    /// JSON array string: kata/frasa setara.
    pub kata: String,
    /// JSON array string: varian salah ketik yang dicocokkan persis.
    pub varian_typo: Option<String>,
    #[default]
    pub sumber: String,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl GrupSinonim {
    pub fn daftar_kata(&self) -> Vec<String> {
        serde_json::from_str(&self.kata).unwrap_or_default()
    }

    pub fn daftar_varian(&self) -> Vec<String> {
        self.varian_typo
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default()
    }
}
