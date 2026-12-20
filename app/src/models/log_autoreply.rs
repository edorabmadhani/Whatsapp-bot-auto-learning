use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "log_autoreply")]
pub struct LogAutoreply {
    pub id: u64,
    pub percakapan_id: u64,
    pub usaha_id: Option<u64>,
    pub pesan_id: Option<u64>,
    pub keputusan: String,
    pub alasan: String,
    pub skor_bank: Option<f64>,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
