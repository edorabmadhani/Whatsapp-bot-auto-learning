use laravel::auth::Auth;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::gateway::KlienGateway;
use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::PeranTenant;
use crate::models::{Grup, Nomor, PesanGrup, Usaha, User};
use crate::{akses_login, saring_tenant};

async fn ringkasan(g: &Grup) -> serde_json::Value {
    let nomor = Nomor::find(g.nomor_id).await.ok().flatten();
    let usaha = match g.usaha_id {
        Some(uid) => Usaha::find(uid).await.ok().flatten(),
        None => None,
    };
    let jumlah_pesan = PesanGrup::query()
        .filter(PesanGrup::grup_id.eq(g.id))
        .count()
        .await
        .unwrap_or(0);
    json!({
        "id": g.id, "nomor_id": g.nomor_id,
        "nomor": nomor.as_ref().map(|n| n.nomor.clone()),
        "jalur": nomor.as_ref().map(|n| n.jalur.clone()),
        "usaha_id": g.usaha_id,
        "usaha_nama": usaha.as_ref().map(|u| u.nama.clone()),
        "jid": g.jid, "nama": g.nama, "direkam": g.direkam,
        "jam_terbit": g.jam_terbit, "template_report": g.template_report,
        "gaya_bahasa": g.gaya_bahasa, "aktif": g.aktif,
        "jumlah_pesan": jumlah_pesan,
    })
}

#[laravel::query]
pub struct ParamGrup {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub nomor_id: Option<u64>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamGrup>) -> Response {
    let akses = akses_login!(auth);
    let daftar = ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(Grup::query(), Grup::usaha_id, &akses);
    if let Some(nid) = param.nomor_id {
        q = q.filter(Grup::nomor_id.eq(nid));
    }
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(Grup::nama.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Grup tidak bisa dibaca"),
    };
    match q
        .order_by(Grup::id.asc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let mut items = Vec::new();
            for g in &semua {
                items.push(ringkasan(g).await);
            }
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Grup tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SinkronGrup {
    #[validate(required)]
    pub nomor_id: u64,
}

/// POST /api/grup/sinkron — minta daftar grup ke gateway untuk satu nomor
/// unofficial, lalu upsert. Upsert TIDAK menimpa pengaturan pemilik
/// (direkam/jam_terbit/template/gaya/usaha): hanya nama yang disegarkan.
pub async fn sinkron(auth: Auth<User>, Valid(input): Valid<SinkronGrup>) -> Response {
    let akses = akses_login!(auth);
    let nomor = match Nomor::find(input.nomor_id).await {
        Ok(Some(n)) if akses.boleh_opt(n.usaha_id, PeranTenant::Admin) => n,
        Ok(_) => return balasan::galat(404, "Nomor tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Grup tidak bisa disinkronkan"),
    };
    if nomor.official() {
        return balasan::galat(422, "Grup hanya ada di jalur unofficial");
    }
    let daftar = match KlienGateway::baru().daftar_grup(&nomor.nomor).await {
        Ok(d) => d,
        Err(e) => {
            let pesan = match e {
                crate::gateway::GalatGateway::TakTerjangkau => "Gateway tidak bisa dihubungi",
                crate::gateway::GalatGateway::Ditolak(_) => "Nomor tidak terhubung ke gateway",
                crate::gateway::GalatGateway::Lain(_) => "Gateway gagal memberi daftar grup",
            };
            return balasan::galat(502, pesan);
        }
    };
    let mut jumlah = 0usize;
    for g in &daftar {
        let nama = g
            .nama
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| g.jid.clone());
        let ada = Grup::query()
            .filter(Grup::nomor_id.eq(nomor.id) & Grup::jid.eq(g.jid.clone()))
            .first()
            .await;
        match ada {
            Ok(Some(mut lama)) => {
                if lama.nama != nama {
                    let _ = update!(lama { nama: nama.as_str() }).await;
                }
            }
            Ok(None) => {
                if let Some(uid) = nomor.usaha_id {
                    if let Err(d) = crate::kuota::cek_grup(uid).await {
                        return balasan::galat(402, &d.0);
                    }
                }
                if create!(Grup {
                    nomor_id: nomor.id,
                    usaha_id: nomor.usaha_id,
                    jid: g.jid.as_str(),
                    nama: nama.as_str(),
                    dibuat_pada: laravel::now(),
                })
                .await
                .is_err()
                {
                    return balasan::galat(500, "Grup tidak bisa disimpan");
                }
            }
            Err(_) => return balasan::galat(500, "Grup tidak bisa dibaca"),
        }
        jumlah += 1;
    }
    balasan::ok(json!({ "disinkronkan": jumlah })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahGrup {
    pub usaha_id: Option<u64>,
    pub lepas_usaha: Option<bool>,
    pub direkam: Option<bool>,
    pub jam_terbit: Option<String>,
    pub template_report: Option<String>,
    pub gaya_bahasa: Option<String>,
    pub aktif: Option<bool>,
}

fn jam_valid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b[..2].iter().all(|c| c.is_ascii_digit())
        && b[3..].iter().all(|c| c.is_ascii_digit())
        && s[..2].parse::<u32>().map(|j| j < 24).unwrap_or(false)
        && s[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false)
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahGrup>) -> Response {
    let akses = akses_login!(auth);
    let mut g = match Grup::find(id).await {
        Ok(Some(g)) if akses.boleh_opt(g.usaha_id, PeranTenant::Admin) => g,
        Ok(_) => return balasan::galat(404, "Grup tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Grup tidak bisa dibaca"),
    };
    if let Some(lepas) = input.lepas_usaha {
        if lepas && !akses.platform {
            return balasan::galat(422, "Grup tidak bisa dilepas dari usaha");
        }
        if lepas && update!(g { usaha_id: None::<u64> }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(uid) = input.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Admin) {
            return r;
        }
        match Usaha::find(uid).await {
            Ok(Some(_)) => {}
            Ok(None) => return balasan::galat(404, "Tidak ditemukan"),
            Err(_) => return balasan::galat(500, "Grup tidak bisa disimpan"),
        }
        if update!(g { usaha_id: Some(uid) }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(direkam) = input.direkam {
        if update!(g { direkam: direkam }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(jam) = input.jam_terbit.as_deref() {
        let jam = jam.trim();
        if jam.is_empty() {
            if update!(g {
                jam_terbit: None::<String>
            })
            .await
            .is_err()
            {
                return balasan::galat(500, "Grup tidak bisa disimpan");
            }
        } else if !jam_valid(jam) {
            return balasan::galat(422, "jam_terbit harus format HH:MM");
        } else if update!(g { jam_terbit: Some(jam) }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(t) = input.template_report.as_deref() {
        let nilai = if t.trim().is_empty() { None } else { Some(t) };
        if update!(g { template_report: nilai }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(gaya) = input.gaya_bahasa.as_deref() {
        let nilai = if gaya.trim().is_empty() { None } else { Some(gaya) };
        if update!(g { gaya_bahasa: nilai }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(g { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Grup tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&g).await).into_response()
}

pub async fn pesan(auth: Auth<User>, Params(id): Params<u64>, Query(param): Query<ParamDaftar>) -> Response {
    let akses = akses_login!(auth);
    match Grup::find(id).await {
        Ok(Some(g)) if akses.boleh_opt(g.usaha_id, PeranTenant::Staf) => {}
        Ok(_) => return balasan::galat(404, "Grup tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Grup tidak bisa dibaca"),
    }
    let mut q = PesanGrup::query().filter(PesanGrup::grup_id.eq(id));
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Pesan grup tidak bisa dibaca"),
    };
    q = q.order_by(PesanGrup::id.desc());
    match q.limit(param.per_halaman()).offset(param.offset()).get().await {
        Ok(semua) => {
            let items: Vec<_> = semua
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id, "grup_id": p.grup_id, "pengirim": p.pengirim,
                        "nama_pengirim": p.nama_pengirim, "isi": p.isi,
                        "waktu": p.waktu.as_second(),
                    })
                })
                .collect();
            bungkus(items, total, &param).into_response()
        }
        Err(_) => balasan::galat(500, "Pesan grup tidak bisa dibaca"),
    }
}
