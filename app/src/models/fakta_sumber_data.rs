use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "fakta_sumber_data")]
pub struct FaktaSumberData {
    pub id: u64,
    pub usaha_id: u64,
    pub sumber_data_id: u64,
    pub kunci: String,
    pub label: String,
    pub nilai: String,
    pub dokumen_id: Option<u64>,
    pub potongan_id: Option<u64>,
    pub kutipan_sumber: Option<String>,
    #[default]
    pub perlu_ditinjau: bool,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
