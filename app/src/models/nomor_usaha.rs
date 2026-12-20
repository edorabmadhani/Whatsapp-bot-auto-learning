use laravel::model::model;
use laravel::time::Timestamp;

/// Satu tempelan nomor ↔ usaha (multi-usaha, migrasi 0034). Pivot ini
/// sumber kebenaran HIMPUNAN usaha sebuah nomor; tepat satu baris per
/// nomor bertanda `utama` (usaha primary — cerminnya di `nomor.usaha_id`).
#[model(table = "nomor_usaha")]
pub struct NomorUsaha {
    pub id: u64,
    pub nomor_id: u64,
    pub usaha_id: u64,
    #[default]
    pub utama: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
