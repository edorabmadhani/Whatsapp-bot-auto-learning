use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;
use std::collections::HashMap;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::handlers::usaha::wajib_login;
use crate::models::percakapan::epoch;
use crate::models::{Nomor, Percakapan, Pesan, TemplatePesan, User};

#[laravel::query]
pub struct ParamPercakapan {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub usaha_id: Option<u64>,
    pub nomor_id: Option<u64>,
}

fn fmt_waktu(ts: &Option<laravel::time::Timestamp>) -> serde_json::Value {
    match ts {
        Some(t) => json!(epoch(t)),
        None => json!(null),
    }
}

async fn peta_nomor() -> HashMap<u64, Nomor> {
    Nomor::query()
        .get()
        .await
        .map(|semua| semua.into_iter().map(|n| (n.id, n)).collect())
        .unwrap_or_default()
}

async fn cuplikan(percakapan_id: u64) -> Option<String> {
    Pesan::query()
        .filter(Pesan::percakapan_id.eq(percakapan_id))
        .order_by(Pesan::id.desc())
        .first()
        .await
        .ok()
        .flatten()
        .and_then(|p| p.isi)
}

async fn ringkasan(p: &Percakapan, nomor: &HashMap<u64, Nomor>) -> serde_json::Value {
    let n = nomor.get(&p.nomor_id);
    json!({
        "id": p.id,
        "nomor_id": p.nomor_id,
        "nomor": n.map(|x| x.nomor.clone()),
        "jalur": n.map(|x| x.jalur.clone()),
        "usaha_id": p.usaha_id,
        "kontak": p.kontak,
        "nama_kontak": p.nama_kontak,
        "cuplikan": cuplikan(p.id).await,
        "terakhir_masuk_pada": fmt_waktu(&p.terakhir_masuk_pada),
        "terakhir_pesan_pada": fmt_waktu(&p.terakhir_pesan_pada),
        "jendela_terbuka": p.jendela_terbuka(),
        "jendela_kedaluwarsa_pada": fmt_waktu(&p.jendela_kedaluwarsa_pada),
        "status_bot": p.status_bot,
    })
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamPercakapan>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let daftar = ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = Percakapan::query();
    if let Some(uid) = param.usaha_id {
        q = q.filter(Percakapan::usaha_id.eq(uid));
    }
    if let Some(nid) = param.nomor_id {
        q = q.filter(Percakapan::nomor_id.eq(nid));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(Percakapan::kontak.contains(c.to_owned()) | Percakapan::nama_kontak.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Percakapan tidak bisa dibaca"),
    };
    let q = if param.urut.as_deref() == Some("kontak") {
        q.order_by(Percakapan::kontak.asc())
    } else {
        q.order_by(Percakapan::terakhir_pesan_pada.desc())
    };
    match q.limit(daftar.per_halaman()).offset(daftar.offset()).get().await {
        Ok(semua) => {
            let peta = peta_nomor().await;
            let mut items = Vec::new();
            for p in &semua {
                items.push(ringkasan(p, &peta).await);
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Percakapan tidak bisa dibaca"),
    }
}

async fn muat_detail(id: u64) -> Result<serde_json::Value, Response> {
    let p = match Percakapan::find(id).await {
        Ok(Some(p)) => p,
        Ok(None) => return Err(balasan::galat(404, "Percakapan tidak ditemukan")),
        Err(_) => return Err(balasan::galat(500, "Percakapan tidak bisa dibaca")),
    };
    let peta = peta_nomor().await;
    let mut data = ringkasan(&p, &peta).await;
    let pesan = Pesan::query()
        .filter(Pesan::percakapan_id.eq(p.id))
        .order_by(Pesan::waktu.asc())
        .order_by(Pesan::id.asc())
        .get()
        .await
        .map_err(|_| balasan::galat(500, "Pesan tidak bisa dibaca"))?;
    let daftar: Vec<_> = pesan
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "arah": m.arah,
                "isi": m.isi,
                "media": m.media_json(),
                "waktu": epoch(&m.waktu),
            })
        })
        .collect();
    data["pesan"] = json!(daftar);
    Ok(data)
}

pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match muat_detail(id).await {
        Ok(d) => balasan::ok(d).into_response(),
        Err(r) => r,
    }
}

async fn muat_percakapan_dan_nomor(id: u64) -> Result<(Percakapan, Nomor), Response> {
    let p = match Percakapan::find(id).await {
        Ok(Some(p)) => p,
        Ok(None) => return Err(balasan::galat(404, "Percakapan tidak ditemukan")),
        Err(_) => return Err(balasan::galat(500, "Percakapan tidak bisa dibaca")),
    };
    let n = match Nomor::find(p.nomor_id).await {
        Ok(Some(n)) => n,
        _ => return Err(balasan::galat(500, "Nomor percakapan tidak ditemukan")),
    };
    Ok((p, n))
}

#[laravel::input]
#[validate(anyone)]
pub struct BalasInput {
    #[validate(required)]
    pub isi: String,
}

pub async fn balas(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<BalasInput>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    if input.isi.trim().is_empty() {
        return balasan::galat(422, "isi wajib diisi");
    }
    let (p, n) = match muat_percakapan_dan_nomor(id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    match crate::percakapan::balas_teks(&p, &n, input.isi.trim()).await {
        Ok(_) => match muat_detail(id).await {
            Ok(d) => balasan::ok(d).into_response(),
            Err(r) => r,
        },
        Err(e) => balasan::galat(e.status(), &e.pesan()),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct BalasTemplateInput {
    #[validate(required)]
    pub template_id: u64,
    pub parameter: Option<Vec<String>>,
}

pub async fn balas_template(
    auth: Auth<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<BalasTemplateInput>,
) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let (p, n) = match muat_percakapan_dan_nomor(id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let t = match TemplatePesan::find(input.template_id).await {
        Ok(Some(t)) if t.aktif => t,
        Ok(_) => return balasan::galat(404, "Template tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Template tidak bisa dibaca"),
    };
    let parameter = input.parameter.clone().unwrap_or_default();
    match crate::percakapan::balas_template(&p, &n, &t, &parameter).await {
        Ok(_) => match muat_detail(id).await {
            Ok(d) => balasan::ok(d).into_response(),
            Err(r) => r,
        },
        Err(e) => balasan::galat(e.status(), &e.pesan()),
    }
}
