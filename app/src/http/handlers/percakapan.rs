use laravel::auth::Auth;
use laravel::prelude::*;
use serde_json::json;
use std::collections::HashMap;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::percakapan::epoch;
use crate::models::{Nomor, Percakapan, Pesan, TemplatePesan, User};
use crate::{akses_login, saring_tenant};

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
    let akses = akses_login!(auth);
    let daftar = ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(Percakapan::query(), Percakapan::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
            return r;
        }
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

async fn muat_detail(akses: &Akses, id: u64) -> Result<serde_json::Value, Response> {
    let p = match Percakapan::find(id).await {
        Ok(Some(p)) if akses.boleh_opt(p.usaha_id, PeranTenant::Staf) => p,
        Ok(_) => return Err(balasan::galat(404, "Percakapan tidak ditemukan")),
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
    let akses = akses_login!(auth);
    match muat_detail(&akses, id).await {
        Ok(d) => balasan::ok(d).into_response(),
        Err(r) => r,
    }
}

/// Muat percakapan + nomor untuk MENGIRIM: hak tenant, mode terbatas, dan
/// batas kecepatan per nomor (anti-ban) diperiksa di sini.
async fn muat_percakapan_dan_nomor(akses: &Akses, id: u64) -> Result<(Percakapan, Nomor), Response> {
    let p = match Percakapan::find(id).await {
        Ok(Some(p)) if akses.boleh_opt(p.usaha_id, PeranTenant::Staf) => p,
        Ok(_) => return Err(balasan::galat(404, "Percakapan tidak ditemukan")),
        Err(_) => return Err(balasan::galat(500, "Percakapan tidak bisa dibaca")),
    };
    if let Some(uid) = p.usaha_id {
        if let Err(d) = crate::kuota::pastikan_aktif(uid).await {
            return Err(balasan::galat(402, &d.0));
        }
    }
    if !crate::batas::izinkan(
        &format!("kirim:{}", p.nomor_id),
        crate::batas::bawaan::KIRIM_NOMOR.0,
        crate::batas::bawaan::KIRIM_NOMOR.1,
    ) {
        return Err(balasan::galat(429, "Terlalu banyak pesan dari nomor ini; tunggu sebentar"));
    }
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
    let akses = akses_login!(auth);
    if input.isi.trim().is_empty() {
        return balasan::galat(422, "isi wajib diisi");
    }
    let (p, n) = match muat_percakapan_dan_nomor(&akses, id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    // Tenant yang belum diverifikasi admin: ambang blast lebih ketat.
    let ambang_blast = match p.usaha_id {
        Some(uid) => match crate::models::Usaha::find(uid).await {
            Ok(Some(u)) if u.wa_terverifikasi_pada.is_none() => 3,
            _ => 8,
        },
        None => 8,
    };
    if crate::batas::pola_blast_maks(&format!("nomor:{}", n.id), &p.kontak, input.isi.trim(), ambang_blast) {
        crate::audit::catat(&akses, "kirim.blast_ditahan", p.usaha_id, Some(("nomor", n.id)), None).await;
        return balasan::galat(429, "Pesan identik ke terlalu banyak kontak ditahan (anti-spam)");
    }
    match crate::percakapan::balas_teks(&p, &n, input.isi.trim()).await {
        Ok(_) => match muat_detail(&akses, id).await {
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
    let akses = akses_login!(auth);
    let (p, n) = match muat_percakapan_dan_nomor(&akses, id).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    // Template wajib milik usaha yang sama dengan percakapan.
    let t = match TemplatePesan::find(input.template_id).await {
        Ok(Some(t)) if t.aktif && p.usaha_id.is_none_or(|u| u == t.usaha_id) => t,
        Ok(_) => return balasan::galat(404, "Template tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Template tidak bisa dibaca"),
    };
    let parameter = input.parameter.clone().unwrap_or_default();
    match crate::percakapan::balas_template(&p, &n, &t, &parameter).await {
        Ok(_) => match muat_detail(&akses, id).await {
            Ok(d) => balasan::ok(d).into_response(),
            Err(r) => r,
        },
        Err(e) => balasan::galat(e.status(), &e.pesan()),
    }
}
