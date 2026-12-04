use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "pesan_latihan")]
pub struct PesanLatihan {
    pub id: u64,
    pub sesi_id: u64,
    pub peran: String,
    pub isi: String,
    pub skor_giliran: Option<f64>,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
