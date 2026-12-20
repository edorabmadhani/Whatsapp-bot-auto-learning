use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "jejak_provider")]
pub struct JejakProvider {
    pub id: u64,
    pub provider_ai_id: u64,
    pub nama_provider: String,
    pub aktor: String,
    pub aksi: String,
    pub hasil: String,
    pub keterangan: Option<String>,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
