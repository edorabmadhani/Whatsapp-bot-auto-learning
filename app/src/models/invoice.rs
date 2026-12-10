use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "invoice")]
pub struct Invoice {
    pub id: u64,
    pub nomor: String,
    pub usaha_id: u64,
    pub paket_id: Option<u64>,
    pub periode_mulai: Timestamp,
    pub periode_selesai: Timestamp,
    pub jumlah: Option<i64>,
    #[default]
    pub status: String,
    pub dibayar_pada: Option<Timestamp>,
    pub catatan: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
