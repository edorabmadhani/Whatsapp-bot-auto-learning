use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;
use std::collections::HashMap;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::handlers::usaha::wajib_login;
use crate::models::{KoneksiKirim, Nomor, Usaha, User};

async fn ringkasan(n: &Nomor, usaha_nama: &HashMap<u64, String>) -> serde_json::Value {
    json!({
        "id": n.id,
        "nomor": n.nomor,
        "jalur": n.jalur,
        "usaha_id": n.usaha_id,
        "usaha_nama": n.usaha_id.and_then(|id| usaha_nama.get(&id).cloned()),
        "koneksi_kirim_id": n.koneksi_kirim_id,
        "label": n.label,
        "dipakai_sistem_lama": n.dipakai_sistem_lama,
        "auto_reply": n.auto_reply,
        "status": n.status,
    })
}

pub async fn peta_usaha() -> HashMap<u64, String> {
    Usaha::query()
        .get()
        .await
        .map(|semua| semua.into_iter().map(|u| (u.id, u.nama)).collect())
        .unwrap_or_default()
}

/// Selaraskan nomor official dari semua koneksi Kirim (termasuk koneksi lama Rencana 1).
pub async fn selaraskan() {
    if let Ok(semua) = KoneksiKirim::query().get().await {
        for k in &semua {
            let _ = Nomor::dari_koneksi(k).await;
        }
    }
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    selaraskan().await;
    let mut q = Nomor::query();
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(Nomor::nomor.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Nomor tidak bisa dibaca"),
    };
    match q
        .order_by(Nomor::id.asc())
        .limit(param.per_halaman())
        .offset(param.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let peta = peta_usaha().await;
            let mut items = Vec::new();
            for n in &semua {
                items.push(ringkasan(n, &peta).await);
            }
            bungkus(items, total, &param).into_response()
        }
        Err(_) => balasan::galat(500, "Nomor tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahNomor {
    pub usaha_id: Option<u64>,
    pub label: Option<String>,
    pub dipakai_sistem_lama: Option<bool>,
    pub auto_reply: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahNomor>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let mut n = match Nomor::find(id).await {
        Ok(Some(n)) => n,
        Ok(None) => return balasan::galat(404, "Nomor tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Nomor tidak bisa dibaca"),
    };
    if let Some(usaha_id) = input.usaha_id {
        match Usaha::find(usaha_id).await {
            Ok(Some(_)) => {}
            Ok(None) => return balasan::galat(422, "Usaha tidak ditemukan"),
            Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
        }
        if update!(n { usaha_id: Some(usaha_id) }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(label) = &input.label {
        let nilai = if label.trim().is_empty() { None } else { Some(label.trim().to_owned()) };
        if update!(n { label: nilai }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(v) = input.dipakai_sistem_lama {
        if update!(n { dipakai_sistem_lama: v }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(v) = input.auto_reply {
        // Anti-goal PRD §6: nomor yang masih dipakai sistem lama tidak boleh auto-reply di ULTIWA.
        if v && n.dipakai_sistem_lama {
            return balasan::galat(422, "Nomor masih dipakai sistem lama — auto-reply tidak boleh dinyalakan");
        }
        if update!(n { auto_reply: v }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    let peta = peta_usaha().await;
    balasan::ok(ringkasan(&n, &peta).await).into_response()
}
