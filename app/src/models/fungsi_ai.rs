use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "fungsi_ai")]
pub struct FungsiAi {
    pub id: u64,
    pub fungsi: String,
    /// Tenant pemilik pemetaan; NULL = bawaan platform.
    pub usaha_id: Option<u64>,
    pub provider_ai_id: Option<u64>,
    pub model: Option<String>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl FungsiAi {
    /// Pemetaan fungsi untuk satu tenant: baris milik tenant itu, jatuh ke
    /// bawaan platform (usaha_id NULL). Tanpa usaha hanya bawaan platform.
    pub async fn untuk(fungsi: &str, usaha_id: Option<u64>) -> laravel::Result<Option<FungsiAi>> {
        if let Some(uid) = usaha_id {
            if let Some(f) =
                FungsiAi::first_where(FungsiAi::fungsi.eq(fungsi) & FungsiAi::usaha_id.eq(uid)).await?
            {
                return Ok(Some(f));
            }
        }
        FungsiAi::first_where(FungsiAi::fungsi.eq(fungsi) & FungsiAi::usaha_id.is_null()).await
    }
}

pub const FUNGSI: [&str; 6] = ["balas", "siswa", "juri", "report", "sinonim", "ekstrak"];
