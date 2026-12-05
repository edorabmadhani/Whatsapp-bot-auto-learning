use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "jadwal_latihan")]
pub struct JadwalLatihan {
    pub id: u64,
    pub usaha_id: u64,
    #[default]
    pub mode: String,
    pub topik: Option<String>,
    #[default]
    pub jumlah_giliran: i64,
    #[default]
    pub jenis: String,
    pub interval_jam: Option<i64>,
    pub jam_harian: Option<String>,
    #[default]
    pub aktif: bool,
    pub terakhir_jalan_pada: Option<Timestamp>,
    pub berikutnya_jalan_pada: Option<Timestamp>,
    #[default]
    pub kegagalan_beruntun: i64,
    pub sesi_dievaluasi_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
