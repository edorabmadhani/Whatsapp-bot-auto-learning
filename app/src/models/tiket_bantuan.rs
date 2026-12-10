use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "tiket_bantuan")]
pub struct TiketBantuan {
    pub id: u64,
    pub user_id: Option<u64>,
    pub nama: String,
    pub email: String,
    pub subjek: String,
    pub pesan: String,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
