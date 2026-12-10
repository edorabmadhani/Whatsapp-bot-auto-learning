use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "pengingat")]
pub struct Pengingat {
    pub id: u64,
    pub usaha_id: Option<u64>,
    pub user_id: Option<u64>,
    pub jenis: String,
    pub kunci_unik: String,
    pub pesan: String,
    pub terkirim_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
