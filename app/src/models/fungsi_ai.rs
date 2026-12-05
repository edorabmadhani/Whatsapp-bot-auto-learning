use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "fungsi_ai")]
pub struct FungsiAi {
    pub id: u64,
    pub fungsi: String,
    pub provider_ai_id: Option<u64>,
    pub model: Option<String>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub const FUNGSI: [&str; 6] = ["balas", "siswa", "juri", "report", "sinonim", "ekstrak"];
