use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "pertanyaan_tak_terjawab")]
pub struct PertanyaanTakTerjawab {
    pub id: u64,
    pub usaha_id: u64,
    pub teks: String,
    /// Kunci agregasi: teks ternormalisasi.
    pub kunci: String,
    #[default]
    pub sumber: String,
    #[default]
    pub jumlah_kejadian: i64,
    #[default]
    pub status: String,
    pub saran_typo: Option<String>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
