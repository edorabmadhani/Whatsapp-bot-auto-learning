use laravel::model::model;
use laravel::time::Timestamp;

/// Membership pengguna pada satu tenant (`usaha`) SaaS.
/// `peran`: owner | admin | staf. `status`: aktif | ditangguhkan.
#[model(table = "anggota_usaha")]
pub struct AnggotaUsaha {
    pub id: u64,
    pub usaha_id: u64,
    pub user_id: u64,
    #[default]
    pub peran: String,
    #[default]
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
