use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "kata_kamus")]
pub struct KataKamus {
    pub id: u64,
    pub usaha_id: u64,
    pub kata: String,
    #[default]
    pub frekuensi_dokumen: i64,
    #[default]
    pub frekuensi_chat: i64,
    #[default]
    pub punya_grup: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
