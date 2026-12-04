use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "report_grup")]
pub struct ReportGrup {
    pub id: u64,
    pub grup_id: u64,
    pub periode_mulai: Timestamp,
    pub periode_selesai: Timestamp,
    pub isi: String,
    #[default]
    pub status: String,
    pub dibuat_pada: Timestamp,
    pub disetujui_pada: Option<Timestamp>,
    pub dikirim_pada: Option<Timestamp>,
    pub galat: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
