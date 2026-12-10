use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "notifikasi")]
pub struct Notifikasi {
    pub id: u64,
    pub user_id: Option<u64>,
    #[default]
    pub untuk_platform: bool,
    pub jenis: String,
    pub judul: String,
    pub isi: String,
    pub usaha_id: Option<u64>,
    pub kunci_unik: Option<String>,
    pub dibaca_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
