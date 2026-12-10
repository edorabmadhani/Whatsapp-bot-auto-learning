use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "batas_persisten")]
pub struct BatasPersisten {
    pub id: u64,
    pub kunci: String,
    pub jendela_mulai: i64,
    #[default]
    pub hitungan: i64,
    pub diperbarui_pada: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
