use laravel::model::model;
use laravel::time::Timestamp;

/// Pemakaian satu tenant pada satu periode kalender `YYYY-MM`.
#[model(table = "pemakaian_bulanan")]
pub struct PemakaianBulanan {
    pub id: u64,
    pub usaha_id: u64,
    pub periode: String,
    #[default]
    pub pesan_masuk: i64,
    #[default]
    pub pesan_keluar: i64,
    #[default]
    pub panggilan_ai: i64,
    #[default]
    pub token_ai: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
