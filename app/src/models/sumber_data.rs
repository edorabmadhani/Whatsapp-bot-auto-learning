use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "sumber_data")]
pub struct SumberData {
    pub id: u64,
    pub usaha_id: u64,
    pub nama: String,
    #[default]
    pub jenis: String,
    pub url: String,
    #[serde(skip)]
    pub token: Option<Encrypted<String>>,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
