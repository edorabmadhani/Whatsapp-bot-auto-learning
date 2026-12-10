use laravel::model::model;
use laravel::time::Timestamp;

/// Undangan anggota tenant. Token mentah hanya ditampilkan sekali saat
/// dibuat; di database hanya `token_hash`.
#[model(table = "undangan")]
pub struct Undangan {
    pub id: u64,
    pub usaha_id: u64,
    pub email: String,
    #[default]
    pub peran: String,
    pub token_hash: String,
    pub kedaluwarsa_pada: Timestamp,
    pub dipakai_pada: Option<Timestamp>,
    pub dibuat_oleh: Option<u64>,
    #[default]
    pub jumlah_kirim: i64,
    pub dikirim_ulang_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
