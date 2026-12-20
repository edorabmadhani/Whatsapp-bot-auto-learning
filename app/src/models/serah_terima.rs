use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "serah_terima")]
pub struct SerahTerima {
    pub id: u64,
    pub percakapan_id: u64,
    pub usaha_id: Option<u64>,
    pub alasan: String,
    pub kata_pemicu: Option<String>,
    pub waktu: Timestamp,
    pub diberitahu_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
