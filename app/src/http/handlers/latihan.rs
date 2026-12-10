use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::{Akses, PeranTenant};
use crate::latihan::JalankanLatihan;
use crate::models::{BankJawaban, PesanLatihan, SesiLatihan, Usaha, User, UsulanBank};
use crate::{akses_login, saring_tenant};

fn ringkasan_sesi(s: &SesiLatihan) -> serde_json::Value {
    json!({
        "id": s.id, "usaha_id": s.usaha_id, "jadwal_id": s.jadwal_id, "mode": s.mode, "topik": s.topik,
        "status": s.status, "skor": s.skor, "lulus": s.lulus,
        "ringkasan_juri": s.ringkasan_juri, "jumlah_giliran": s.jumlah_giliran,
        "dibuat_pada": s.dibuat_pada.as_second(),
        "selesai_pada": s.selesai_pada.as_ref().map(|t| t.as_second()),
    })
}

fn ringkasan_usulan(u: &UsulanBank) -> serde_json::Value {
    json!({
        "id": u.id, "sesi_id": u.sesi_id, "pemicu": u.pemicu, "jawaban": u.jawaban,
        "kata_unit": u.kata_unit, "status": u.status, "bank_jawaban_id": u.bank_jawaban_id,
    })
}

#[laravel::query]
pub struct ParamLatihan {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    pub usaha_id: Option<u64>,
    pub mode: Option<String>,
    pub status: Option<String>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamLatihan>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: param.cari.clone(),
        urut: param.urut.clone(),
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(SesiLatihan::query(), SesiLatihan::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(SesiLatihan::usaha_id.eq(uid));
    }
    if let Some(m) = param.mode.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(SesiLatihan::mode.eq(m.to_owned()));
    }
    if let Some(st) = param.status.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(SesiLatihan::status.eq(st.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Sesi latihan tidak bisa dibaca"),
    };
    match q
        .order_by(SesiLatihan::id.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan_sesi).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Sesi latihan tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct MulaiLatihan {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub mode: String,
    pub topik: Option<String>,
    pub jumlah_giliran: Option<i64>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<MulaiLatihan>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    if input.mode != "latihan" && input.mode != "ujian" {
        return balasan::galat(422, "mode harus latihan atau ujian");
    }
    if let Err(k) = crate::kuota::pastikan_aktif(input.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let (maks, jendela) = crate::batas::bawaan::AI;
    if !crate::batas::izinkan(&format!("ai_latihan:{}", input.usaha_id), maks, jendela) {
        return balasan::galat(429, "Terlalu banyak sesi latihan — coba lagi sebentar lagi");
    }
    let jumlah = input.jumlah_giliran.unwrap_or(5);
    if !(1..=10).contains(&jumlah) {
        return balasan::galat(422, "jumlah_giliran harus antara 1 dan 10");
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(422, "usaha_id tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Sesi latihan tidak bisa dibuat"),
    }
    let sesi = match create!(SesiLatihan {
        usaha_id: input.usaha_id,
        mode: input.mode.as_str(),
        topik: input.topik.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        status: "berjalan",
        jumlah_giliran: jumlah,
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Sesi latihan tidak bisa dibuat"),
    };
    // Job antrean menjalankan sesi; API membalas seketika dengan status berjalan.
    let _ = JalankanLatihan { sesi_id: sesi.id }.dispatch().await;
    (StatusCode::CREATED, balasan::ok(ringkasan_sesi(&sesi))).into_response()
}

pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let sesi = match SesiLatihan::find(id).await {
        Ok(Some(s)) if akses.boleh(s.usaha_id, PeranTenant::Staf) => s,
        Ok(_) => return balasan::galat(404, "Sesi latihan tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Sesi latihan tidak bisa dibaca"),
    };
    let pesan = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id))
        .order_by(PesanLatihan::id.asc())
        .get()
        .await
        .unwrap_or_default();
    let usulan = UsulanBank::query()
        .filter(UsulanBank::sesi_id.eq(id))
        .order_by(UsulanBank::id.asc())
        .get()
        .await
        .unwrap_or_default();
    let mut data = ringkasan_sesi(&sesi);
    data["pesan"] = json!(
        pesan
            .iter()
            .map(|p| json!({
                "id": p.id, "peran": p.peran, "isi": p.isi,
                "skor_giliran": p.skor_giliran, "waktu": p.waktu.as_second(),
            }))
            .collect::<Vec<_>>()
    );
    data["usulan"] = json!(usulan.iter().map(ringkasan_usulan).collect::<Vec<_>>());
    balasan::ok(data).into_response()
}

async fn ambil_usulan(akses: &Akses, sesi_id: u64, usulan_id: u64) -> Result<UsulanBank, Response> {
    match SesiLatihan::find(sesi_id).await {
        Ok(Some(s)) if akses.boleh(s.usaha_id, PeranTenant::Admin) => {}
        Ok(_) => return Err(balasan::galat(404, "Usulan tidak ditemukan")),
        Err(_) => return Err(balasan::galat(500, "Usulan tidak bisa dibaca")),
    }
    match UsulanBank::find(usulan_id).await {
        Ok(Some(u)) if u.sesi_id == sesi_id => Ok(u),
        Ok(_) => Err(balasan::galat(404, "Usulan tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Usulan tidak bisa dibaca")),
    }
}

pub async fn setujui(auth: Auth<User>, Params((sesi_id, usulan_id)): Params<(u64, u64)>) -> Response {
    let akses = akses_login!(auth);
    let mut usulan = match ambil_usulan(&akses, sesi_id, usulan_id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if usulan.status != "menunggu" {
        return balasan::galat(422, "Usulan sudah diputuskan");
    }
    let sesi = match SesiLatihan::find(sesi_id).await {
        Ok(Some(s)) => s,
        _ => return balasan::galat(404, "Sesi latihan tidak ditemukan"),
    };
    let bank = match create!(BankJawaban {
        usaha_id: sesi.usaha_id,
        pemicu: usulan.pemicu.as_str(),
        jawaban: usulan.jawaban.as_str(),
        kata_unit: usulan.kata_unit.as_deref(),
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(b) => b,
        Err(_) => return balasan::galat(500, "Usulan tidak bisa dimasukkan ke bank"),
    };
    let bank_id = bank.id;
    if update!(usulan {
        status: "disetujui",
        bank_jawaban_id: Some(bank_id)
    })
    .await
    .is_err()
    {
        return balasan::galat(500, "Usulan tidak bisa diperbarui");
    }
    balasan::ok(ringkasan_usulan(&usulan)).into_response()
}

pub async fn tolak(auth: Auth<User>, Params((sesi_id, usulan_id)): Params<(u64, u64)>) -> Response {
    let akses = akses_login!(auth);
    let mut usulan = match ambil_usulan(&akses, sesi_id, usulan_id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if usulan.status != "menunggu" {
        return balasan::galat(422, "Usulan sudah diputuskan");
    }
    if update!(usulan { status: "ditolak" }).await.is_err() {
        return balasan::galat(500, "Usulan tidak bisa diperbarui");
    }
    balasan::ok(ringkasan_usulan(&usulan)).into_response()
}
