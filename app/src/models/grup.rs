use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "grup")]
pub struct Grup {
    pub id: u64,
    pub nomor_id: u64,
    pub usaha_id: Option<u64>,
    pub jid: String,
    pub nama: String,
    #[default]
    pub direkam: bool,
    pub jam_terbit: Option<String>,
    pub template_report: Option<String>,
    pub gaya_bahasa: Option<String>,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
