use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "log_error")]
pub struct LogError {
    pub id: u64,
    pub dibuat_pada: Timestamp,
    /// error | peringatan | info
    pub level: String,
    /// api | worker | ai | mcp | gateway | pengetahuan | ekstrak | latihan | webhook | sistem
    pub sumber: String,
    pub pesan: String,
    /// JSON teks (rahasia sudah disamarkan sebelum disimpan).
    pub konteks: Option<String>,
    pub usaha_id: Option<u64>,
    pub nomor_id: Option<u64>,
    pub sudah_dibaca: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
