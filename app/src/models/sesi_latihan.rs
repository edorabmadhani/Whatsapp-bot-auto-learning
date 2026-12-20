use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "sesi_latihan")]
pub struct SesiLatihan {
    pub id: u64,
    pub usaha_id: u64,
    /// Jadwal pembuat sesi (Jadwal Latihan 24 Jam); NULL = manual/impor.
    pub jadwal_id: Option<u64>,
    /// ID di sistem sumber (impor MCP); NULL untuk sesi buatan WaBotLearning.
    pub id_sumber: Option<String>,
    pub mode: String,
    pub topik: Option<String>,
    #[default]
    pub status: String,
    pub skor: Option<f64>,
    pub lulus: Option<bool>,
    pub ringkasan_juri: Option<String>,
    #[default]
    pub jumlah_giliran: i64,
    pub dibuat_pada: Timestamp,
    pub selesai_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
