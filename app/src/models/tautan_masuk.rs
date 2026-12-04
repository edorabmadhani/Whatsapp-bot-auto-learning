use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "tautan_masuk")]
pub struct TautanMasuk {
    pub id: u64,
    pub nonce: String,
    pub dipakai_pada: Option<Timestamp>,
    pub kedaluwarsa_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
