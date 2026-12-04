use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "dokumen_pengetahuan")]
pub struct DokumenPengetahuan {
    pub id: u64,
    pub usaha_id: u64,
    pub nama: String,
    pub nama_file: String,
    pub tipe: String,
    #[default]
    pub ukuran: i64,
    pub hash_isi: String,
    #[default]
    pub status: String,
    pub alasan_gagal: Option<String>,
    #[default]
    pub jumlah_potongan: i64,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
