use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "usulan_sumber_data")]
pub struct UsulanSumberData {
    pub id: u64,
    pub usaha_id: u64,
    pub dokumen_id: u64,
    pub potongan_id: Option<u64>,
    pub kunci: String,
    pub label: String,
    pub nilai: String,
    pub kutipan_sumber: String,
    #[default]
    pub kutipan_valid: bool,
    pub fokus: Option<String>,
    #[default]
    pub status: String,
    pub dibuat_pada: Timestamp,
    pub diputuskan_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
