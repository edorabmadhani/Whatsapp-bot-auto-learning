use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "usulan_sinonim")]
pub struct UsulanSinonim {
    pub id: u64,
    pub usaha_id: u64,
    pub label: String,
    /// JSON array string: kata/frasa yang diusulkan setara.
    pub kata: String,
    #[default]
    pub sumber: String,
    pub sesi_id: Option<u64>,
    #[default]
    pub status: String,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl UsulanSinonim {
    pub fn daftar_kata(&self) -> Vec<String> {
        serde_json::from_str(&self.kata).unwrap_or_default()
    }
}
