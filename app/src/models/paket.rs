use laravel::model::model;
use laravel::time::Timestamp;

/// Paket langganan tenant SaaS. Limit ditegakkan pada Fase 3; Fase 1
/// baru menyediakan datanya (seed Starter/Growth/Pro di migrasi 0035).
#[model(table = "paket")]
pub struct Paket {
    pub id: u64,
    pub nama: String,
    #[default]
    pub limit_nomor: i64,
    #[default]
    pub limit_anggota: i64,
    #[default]
    pub limit_ai_per_bulan: i64,
    #[default]
    pub limit_dokumen: i64,
    #[default]
    pub limit_grup: i64,
    #[default]
    pub aktif: bool,
    pub harga_bulanan: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Paket {
    pub async fn berdasarkan_nama(nama: &str) -> laravel::Result<Option<Paket>> {
        Paket::first_where(Paket::nama.eq(nama)).await
    }
}
