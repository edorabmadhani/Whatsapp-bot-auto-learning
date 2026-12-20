use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "usulan_bank")]
pub struct UsulanBank {
    pub id: u64,
    pub sesi_id: u64,
    /// ID di sistem sumber (impor MCP); NULL untuk usulan buatan WaBotLearning.
    pub id_sumber: Option<String>,
    pub pemicu: String,
    pub jawaban: String,
    pub kata_unit: Option<String>,
    #[default]
    pub status: String,
    pub bank_jawaban_id: Option<u64>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
