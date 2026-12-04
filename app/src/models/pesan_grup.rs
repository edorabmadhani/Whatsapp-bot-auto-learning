use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "pesan_grup")]
pub struct PesanGrup {
    pub id: u64,
    pub grup_id: u64,
    pub pengirim: String,
    pub nama_pengirim: Option<String>,
    pub isi: Option<String>,
    pub id_eksternal: Option<String>,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
