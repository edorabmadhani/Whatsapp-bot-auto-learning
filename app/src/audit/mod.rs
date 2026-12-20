//! Audit log SaaS (Fase 4): aksi sensitif dicatat dengan metadata yang
//! sudah disamarkan (`samarkan_konteks`). Pencatatan tidak pernah
//! menggagalkan aksi utama.

use laravel::model::create;
use serde_json::Value;

use crate::http::tenant::Akses;
use crate::models::User;

/// Aksi oleh pengguna login pada konteks `Akses`.
pub async fn catat(
    akses: &Akses,
    aksi: &str,
    usaha_id: Option<u64>,
    objek: Option<(&str, u64)>,
    metadata: Option<Value>,
) {
    catat_user(&akses.user, aksi, usaha_id, objek, metadata).await;
}

pub async fn catat_user(
    user: &User,
    aksi: &str,
    usaha_id: Option<u64>,
    objek: Option<(&str, u64)>,
    metadata: Option<Value>,
) {
    simpan(Some(user.id), Some(user.email.as_str()), aksi, usaha_id, objek, metadata).await;
}

/// Aksi tanpa pengguna (worker, webhook, penegakan limit).
pub async fn catat_sistem(aksi: &str, usaha_id: Option<u64>, objek: Option<(&str, u64)>, metadata: Option<Value>) {
    simpan(None, None, aksi, usaha_id, objek, metadata).await;
}

async fn simpan(
    user_id: Option<u64>,
    email: Option<&str>,
    aksi: &str,
    usaha_id: Option<u64>,
    objek: Option<(&str, u64)>,
    metadata: Option<Value>,
) {
    let meta = metadata.map(|m| crate::log_error::samarkan_konteks(&m).to_string());
    let (jenis, objek_id) = match objek {
        Some((j, i)) => (Some(j), Some(i)),
        None => (None, None),
    };
    let _ = create!(crate::models::AuditLog {
        aktor_user_id: user_id,
        aktor_email: email,
        usaha_id: usaha_id,
        aksi: aksi,
        objek_jenis: jenis,
        objek_id: objek_id,
        metadata: meta.as_deref(),
        waktu: laravel::now(),
    })
    .await;
}
