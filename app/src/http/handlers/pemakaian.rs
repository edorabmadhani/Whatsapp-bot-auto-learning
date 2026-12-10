//! Pemakaian paket, ekspor data tenant, dan jejak audit tenant (Fase 3/4).
//! Semuanya tetap berfungsi pada mode terbatas: data tidak pernah
//! ditahan dari pemiliknya.

use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::akses_login;
use crate::http::balasan;
use crate::http::tenant::PeranTenant;
use crate::models::{
    AnggotaUsaha, AuditLog, BankJawaban, DokumenPengetahuan, FaktaSumberData, GrupSinonim, Percakapan, Pesan,
    TemplatePesan, Usaha, User,
};

async fn muat_usaha(usaha_id: u64) -> Result<Usaha, Response> {
    match Usaha::find(usaha_id).await {
        Ok(Some(u)) => Ok(u),
        Ok(None) => Err(balasan::galat(404, "Tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Usaha tidak bisa dibaca")),
    }
}

/// `GET /api/usaha/{id}/pemakaian` — paket, limit, pemakaian bulan ini.
pub async fn show(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Staf) {
        return r;
    }
    match muat_usaha(usaha_id).await {
        Ok(u) => balasan::ok(crate::kuota::ringkasan(&u).await).into_response(),
        Err(r) => r,
    }
}

fn nilai<T: serde::Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or(Value::Null)
}

const MAKS_PERCAKAPAN_EKSPOR: u64 = 2000;
const MAKS_PESAN_PER_PERCAKAPAN: u64 = 1000;

/// `GET /api/usaha/{id}/ekspor` — salinan data bisnis milik tenant (JSON).
/// Tanpa rahasia: kunci API, token, kredensial WhatsApp tidak diekspor.
pub async fn ekspor(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let usaha = match muat_usaha(usaha_id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let (maks, jendela) = (3, std::time::Duration::from_secs(600));
    if !crate::batas::izinkan(&format!("ekspor:{usaha_id}:{}", akses.user.email), maks, jendela) {
        return balasan::galat(429, "Ekspor terlalu sering — coba lagi beberapa menit lagi");
    }

    let anggota = AnggotaUsaha::query()
        .filter(AnggotaUsaha::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    let mut anggota_json = Vec::new();
    for a in &anggota {
        let email = User::find(a.user_id).await.ok().flatten().map(|u| u.email);
        anggota_json.push(json!({ "email": email, "peran": a.peran, "status": a.status }));
    }
    let bank = BankJawaban::query().filter(BankJawaban::usaha_id.eq(usaha_id)).get().await.unwrap_or_default();
    let template = TemplatePesan::query().filter(TemplatePesan::usaha_id.eq(usaha_id)).get().await.unwrap_or_default();
    let sinonim = GrupSinonim::query().filter(GrupSinonim::usaha_id.eq(usaha_id)).get().await.unwrap_or_default();
    let fakta = FaktaSumberData::query()
        .filter(FaktaSumberData::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    let dokumen = DokumenPengetahuan::query()
        .filter(DokumenPengetahuan::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    let percakapan = Percakapan::query()
        .filter(Percakapan::usaha_id.eq(usaha_id))
        .order_by(Percakapan::id.desc())
        .limit(MAKS_PERCAKAPAN_EKSPOR)
        .get()
        .await
        .unwrap_or_default();
    let mut percakapan_json = Vec::new();
    for p in &percakapan {
        let pesan = Pesan::query()
            .filter(Pesan::percakapan_id.eq(p.id))
            .order_by(Pesan::id.asc())
            .limit(MAKS_PESAN_PER_PERCAKAPAN)
            .get()
            .await
            .unwrap_or_default();
        let mut p_json = nilai(p);
        p_json["pesan"] = json!(pesan.iter().map(nilai).collect::<Vec<_>>());
        percakapan_json.push(p_json);
    }
    crate::audit::catat(&akses, "usaha.ekspor", Some(usaha_id), None, None).await;
    balasan::ok(json!({
        "usaha": { "id": usaha.id, "nama": usaha.nama, "slug": usaha.slug, "status_tenant": usaha.status_tenant },
        "anggota": anggota_json,
        "bank_jawaban": bank.iter().map(nilai).collect::<Vec<_>>(),
        "template_pesan": template.iter().map(nilai).collect::<Vec<_>>(),
        "grup_sinonim": sinonim.iter().map(nilai).collect::<Vec<_>>(),
        "fakta_sumber_data": fakta.iter().map(nilai).collect::<Vec<_>>(),
        "dokumen": dokumen.iter().map(super::dokumen::ringkasan).collect::<Vec<_>>(),
        "percakapan": percakapan_json,
        "catatan": "Rahasia (kunci API, token, kredensial WhatsApp) sengaja tidak disertakan.",
    }))
    .into_response()
}

fn ringkas_audit(a: &AuditLog) -> Value {
    json!({
        "id": a.id, "waktu": a.waktu.as_second(), "aktor_email": a.aktor_email,
        "usaha_id": a.usaha_id, "aksi": a.aksi, "objek_jenis": a.objek_jenis,
        "objek_id": a.objek_id,
        "metadata": a.metadata.as_deref().and_then(|m| serde_json::from_str::<Value>(m).ok()),
    })
}

/// `GET /api/usaha/{id}/audit` — 200 aksi terakhir tenant (Admin ke atas).
pub async fn audit(auth: Auth<User>, Params(usaha_id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(usaha_id, PeranTenant::Admin) {
        return r;
    }
    let semua = AuditLog::query()
        .filter(AuditLog::usaha_id.eq(usaha_id))
        .order_by(AuditLog::id.desc())
        .limit(200)
        .get()
        .await
        .unwrap_or_default();
    balasan::ok(json!({ "items": semua.iter().map(ringkas_audit).collect::<Vec<_>>() })).into_response()
}

/// `GET /api/platform/audit` — seluruh platform (superadmin saja).
pub async fn audit_platform(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib_platform() {
        return r;
    }
    let semua = AuditLog::query()
        .order_by(AuditLog::id.desc())
        .limit(500)
        .get()
        .await
        .unwrap_or_default();
    balasan::ok(json!({ "items": semua.iter().map(ringkas_audit).collect::<Vec<_>>() })).into_response()
}
