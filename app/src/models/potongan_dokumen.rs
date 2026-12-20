use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "potongan_dokumen")]
pub struct PotonganDokumen {
    pub id: u64,
    pub dokumen_id: u64,
    pub usaha_id: u64,
    #[default]
    pub urutan: i64,
    pub judul_seksi: Option<String>,
    pub isi: String,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
