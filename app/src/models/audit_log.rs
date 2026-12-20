use laravel::model::model;
use laravel::time::Timestamp;

/// Jejak audit aksi sensitif. `metadata` sudah disamarkan oleh pemanggil
/// (lihat `crate::audit::catat`); tidak pernah berisi rahasia utuh.
#[model(table = "audit_log")]
pub struct AuditLog {
    pub id: u64,
    pub aktor_user_id: Option<u64>,
    pub aktor_email: Option<String>,
    pub usaha_id: Option<u64>,
    pub aksi: String,
    pub objek_jenis: Option<String>,
    pub objek_id: Option<u64>,
    pub metadata: Option<String>,
    pub ip: Option<String>,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
