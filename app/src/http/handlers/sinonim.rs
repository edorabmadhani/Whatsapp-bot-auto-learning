use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::bungkus;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{BankJawaban, GrupSinonim, KataKamus, PertanyaanTakTerjawab, Usaha, User, UsulanSinonim};
use crate::{akses_login, saring_tenant};
use crate::pengetahuan::{self, sinonim as teks};

pub fn ringkasan_grup(g: &GrupSinonim) -> serde_json::Value {
    json!({
        "id": g.id, "usaha_id": g.usaha_id, "label": g.label,
        "kata": g.daftar_kata(), "varian_typo": g.daftar_varian(),
        "sumber": g.sumber, "aktif": g.aktif,
    })
}

fn ringkasan_usulan(u: &UsulanSinonim) -> serde_json::Value {
    json!({
        "id": u.id, "usaha_id": u.usaha_id, "label": u.label, "kata": u.daftar_kata(),
        "sumber": u.sumber, "status": u.status, "dibuat_pada": u.dibuat_pada.as_second(),
    })
}

fn bersihkan_kata(daftar: &[String]) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    for k in daftar {
        let k = k.trim().to_lowercase();
        if !k.is_empty() && !hasil.contains(&k) {
            hasil.push(k);
        }
    }
    hasil
}

fn kata_json(daftar: &[String]) -> String {
    serde_json::to_string(daftar).unwrap_or_else(|_| "[]".to_owned())
}

// ---------- Grup sinonim ----------

#[laravel::query]
pub struct ParamSinonim {
    pub usaha_id: Option<u64>,
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamSinonim>) -> Response {
    let akses = akses_login!(auth);
    if let Some(uid) = param.usaha_id {
        if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
            return r;
        }
    }
    pengetahuan::pastikan_kamus_dasar().await;
    let mut semua = GrupSinonim::query()
        .filter(GrupSinonim::usaha_id.is_null())
        .order_by(GrupSinonim::id.asc())
        .get()
        .await
        .unwrap_or_default();
    if let Some(uid) = param.usaha_id {
        let mut lokal = GrupSinonim::query()
            .filter(GrupSinonim::usaha_id.eq(uid))
            .order_by(GrupSinonim::id.asc())
            .get()
            .await
            .unwrap_or_default();
        semua.append(&mut lokal);
    }
    let items: Vec<_> = semua.iter().map(ringkasan_grup).collect();
    balasan::ok(json!({ "items": items })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanGrup {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub label: String,
    #[validate(required)]
    pub kata: Vec<String>,
    pub varian_typo: Option<Vec<String>>,
    pub sumber: Option<String>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanGrup>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    match Usaha::find(input.usaha_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return balasan::galat(422, "usaha_id tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Grup sinonim tidak bisa disimpan"),
    }
    if let Err(k) = crate::kuota::pastikan_aktif(input.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let kata = bersihkan_kata(&input.kata);
    if kata.len() < 2 {
        return balasan::galat(422, "Grup sinonim butuh minimal 2 kata/frasa setara");
    }
    let varian = bersihkan_kata(input.varian_typo.as_deref().unwrap_or(&[]));
    let sumber = match input.sumber.as_deref() {
        Some("tambang_chat") => "tambang_chat",
        _ => "manual",
    };
    let kata_s = kata_json(&kata);
    let varian_s = if varian.is_empty() {
        None
    } else {
        Some(kata_json(&varian))
    };
    let dibuat = create!(GrupSinonim {
        usaha_id: Some(input.usaha_id),
        label: input.label.trim(),
        kata: kata_s.as_str(),
        varian_typo: varian_s.as_deref(),
        sumber: sumber,
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await;
    match dibuat {
        Ok(g) => {
            let _ = pengetahuan::tambang::segarkan_status_grup(input.usaha_id).await;
            (StatusCode::CREATED, balasan::ok(ringkasan_grup(&g))).into_response()
        }
        Err(_) => balasan::galat(500, "Grup sinonim tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahGrup {
    pub label: Option<String>,
    pub kata: Option<Vec<String>>,
    pub varian_typo: Option<Vec<String>>,
    pub aktif: Option<bool>,
}

async fn ambil_grup_terkunci(akses: &Akses, id: u64) -> Result<GrupSinonim, Response> {
    match GrupSinonim::find(id).await {
        Ok(Some(g)) => match g.usaha_id {
            None => Err(balasan::galat(403, "Kamus dasar terkunci dan tidak bisa diubah")),
            Some(uid) if akses.boleh(uid, PeranTenant::Admin) => Ok(g),
            Some(_) => Err(balasan::galat(404, "Grup sinonim tidak ditemukan")),
        },
        Ok(None) => Err(balasan::galat(404, "Grup sinonim tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Grup sinonim tidak bisa dibaca")),
    }
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahGrup>) -> Response {
    let akses = akses_login!(auth);
    let mut g = match ambil_grup_terkunci(&akses, id).await {
        Ok(g) => g,
        Err(r) => return r,
    };
    let usaha_id = g.usaha_id.unwrap_or(0);
    if let Some(v) = input.label.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(g { label: v }).await.is_err() {
            return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
        }
    }
    if let Some(daftar) = &input.kata {
        let kata = bersihkan_kata(daftar);
        if kata.len() < 2 {
            return balasan::galat(422, "Grup sinonim butuh minimal 2 kata/frasa setara");
        }
        let kata_s = kata_json(&kata);
        if update!(g { kata: kata_s.as_str() }).await.is_err() {
            return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
        }
    }
    if let Some(daftar) = &input.varian_typo {
        let varian = bersihkan_kata(daftar);
        let nilai = if varian.is_empty() {
            None
        } else {
            Some(kata_json(&varian))
        };
        if update!(g {
            varian_typo: nilai.as_deref()
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(g { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
        }
    }
    let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
    balasan::ok(ringkasan_grup(&g)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let g = match ambil_grup_terkunci(&akses, id).await {
        Ok(g) => g,
        Err(r) => return r,
    };
    let usaha_id = g.usaha_id.unwrap_or(0);
    // HAPUS permanen. Menonaktifkan lewat PATCH { aktif: false }.
    match g.delete().await {
        Ok(_) => {
            let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Err(_) => balasan::galat(500, "Grup sinonim tidak bisa dihapus"),
    }
}

// ---------- Cari sinonim & varian typo ----------

#[laravel::input]
#[validate(anyone)]
pub struct CariSinonim {
    #[validate(required)]
    pub usaha_id: u64,
    #[validate(required)]
    pub kata: String,
    pub pakai_ai: Option<bool>,
}

pub async fn cari(auth: Auth<User>, Valid(input): Valid<CariSinonim>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Staf) {
        return r;
    }
    let mut kandidat = pengetahuan::kandidat_lokal(input.usaha_id, &input.kata).await;
    let mut catatan_ai: Option<String> = None;
    if input.pakai_ai.unwrap_or(false) {
        let (maks, jendela) = crate::batas::bawaan::AI;
        if !crate::batas::izinkan(&format!("ai_sinonim:{}", input.usaha_id), maks, jendela) {
            return balasan::galat(429, "Terlalu banyak permintaan AI — coba lagi sebentar lagi");
        }
        match pengetahuan::kandidat_ai(input.usaha_id, &input.kata).await {
            Ok(daftar) => {
                let frasa_kata = teks::frasa(&input.kata);
                for k in daftar {
                    if teks::frasa(&k) != frasa_kata
                        && !kandidat.iter().any(|c| teks::frasa(&c.kata) == teks::frasa(&k))
                    {
                        kandidat.push(pengetahuan::KandidatSinonim { kata: k, sumber: "ai" });
                    }
                }
            }
            Err(pesan) => catatan_ai = Some(pesan),
        }
    }
    let items: Vec<_> = kandidat
        .iter()
        .map(|k| json!({ "kata": k.kata, "sumber": k.sumber }))
        .collect();
    balasan::ok(json!({ "kandidat": items, "catatan_ai": catatan_ai })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct MintaVarian {
    #[validate(required)]
    pub kata: String,
}

pub async fn varian(auth: Auth<User>, Valid(input): Valid<MintaVarian>) -> Response {
    let _akses = akses_login!(auth);
    let daftar = teks::bangkit_varian_typo(input.kata.trim());
    balasan::ok(json!({ "varian": daftar })).into_response()
}

// ---------- Kosakata (kata_kamus) ----------

#[laravel::query]
pub struct ParamKata {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub usaha_id: Option<u64>,
    pub jenis: Option<String>,
}

pub async fn kata(auth: Auth<User>, Query(param): Query<ParamKata>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let Some(uid) = param.usaha_id else {
        return balasan::galat(422, "usaha_id wajib diisi");
    };
    if let Err(r) = akses.wajib(uid, PeranTenant::Staf) {
        return r;
    }
    let semua = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(uid))
        .limit(2000)
        .get()
        .await
        .unwrap_or_default();
    let mut semua = semua;
    match param.jenis.as_deref() {
        Some("biasa") => semua.sort_by(|a, b| {
            (b.frekuensi_dokumen + b.frekuensi_chat)
                .cmp(&(a.frekuensi_dokumen + a.frekuensi_chat))
                .then(a.kata.cmp(&b.kata))
        }),
        _ => semua.sort_by(|a, b| b.frekuensi_dokumen.cmp(&a.frekuensi_dokumen).then(a.kata.cmp(&b.kata))),
    }
    let total = semua.len() as u64;
    let items: Vec<_> = semua
        .iter()
        .skip(daftar.offset() as usize)
        .take(daftar.per_halaman() as usize)
        .map(|k| {
            json!({
                "kata": k.kata, "frekuensi_dokumen": k.frekuensi_dokumen,
                "frekuensi_chat": k.frekuensi_chat, "punya_grup": k.punya_grup,
            })
        })
        .collect();
    bungkus(items, total, &daftar).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct MintaTambang {
    #[validate(required)]
    pub usaha_id: u64,
}

pub async fn tambang(auth: Auth<User>, Valid(input): Valid<MintaTambang>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    match pengetahuan::tambang::tambang_kata(input.usaha_id).await {
        Ok(n) => balasan::ok(json!({ "kata": n })).into_response(),
        Err(_) => balasan::galat(500, "Kosakata tidak bisa ditambang"),
    }
}

// ---------- Sapu dokumen (usulan AI massal) ----------

pub async fn sapu(auth: Auth<User>, Valid(input): Valid<MintaTambang>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = akses.wajib(input.usaha_id, PeranTenant::Admin) {
        return r;
    }
    if let Err(k) = crate::kuota::pastikan_aktif(input.usaha_id).await {
        return balasan::galat(402, &k.0);
    }
    let (maks, jendela) = crate::batas::bawaan::AI;
    if !crate::batas::izinkan(&format!("ai_sapu:{}", input.usaha_id), maks, jendela) {
        return balasan::galat(429, "Terlalu banyak permintaan AI — coba lagi sebentar lagi");
    }
    match pengetahuan::usulan_ai_sapu(input.usaha_id).await {
        Ok(n) => balasan::ok(json!({ "dibuat": n })).into_response(),
        Err(pesan) => balasan::galat(422, &pesan),
    }
}

// ---------- Pertanyaan tak terjawab ----------

#[laravel::query]
pub struct ParamTakTerjawab {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub usaha_id: Option<u64>,
    pub status: Option<String>,
}

fn ringkasan_tanya(t: &PertanyaanTakTerjawab) -> serde_json::Value {
    json!({
        "id": t.id, "usaha_id": t.usaha_id, "teks": t.teks, "sumber": t.sumber,
        "jumlah_kejadian": t.jumlah_kejadian, "status": t.status,
        "saran_typo": t.saran_typo, "dibuat_pada": t.dibuat_pada.as_second(),
    })
}

pub async fn tak_terjawab(auth: Auth<User>, Query(param): Query<ParamTakTerjawab>) -> Response {
    let akses = akses_login!(auth);
    let daftar = crate::http::daftar::ParamDaftar {
        halaman: param.halaman,
        per_halaman: param.per_halaman,
        cari: None,
        urut: None,
        termasuk_nonaktif: None,
    };
    let mut q = saring_tenant!(PertanyaanTakTerjawab::query(), PertanyaanTakTerjawab::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(PertanyaanTakTerjawab::usaha_id.eq(uid));
    }
    if let Some(st) = param.status.as_deref().filter(|s| !s.is_empty()) {
        q = q.filter(PertanyaanTakTerjawab::status.eq(st.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Pertanyaan tidak bisa dibaca"),
    };
    match q
        .order_by(PertanyaanTakTerjawab::jumlah_kejadian.desc())
        .limit(daftar.per_halaman())
        .offset(daftar.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan_tanya).collect();
            bungkus(items, total, &daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Pertanyaan tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct AksiTakTerjawab {
    #[validate(required)]
    pub aksi: String,
    pub label: Option<String>,
    pub kata: Option<Vec<String>>,
    pub grup_id: Option<u64>,
    pub jawaban: Option<String>,
}

pub async fn aksi_tak_terjawab(
    auth: Auth<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<AksiTakTerjawab>,
) -> Response {
    let akses = akses_login!(auth);
    let mut t = match PertanyaanTakTerjawab::find(id).await {
        Ok(Some(t)) if akses.boleh(t.usaha_id, PeranTenant::Admin) => t,
        Ok(_) => return balasan::galat(404, "Pertanyaan tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Pertanyaan tidak bisa dibaca"),
    };
    let usaha_id = t.usaha_id;
    match input.aksi.as_str() {
        "abaikan" => {
            if update!(t { status: "diabaikan" }).await.is_err() {
                return balasan::galat(500, "Status tidak bisa disimpan");
            }
        }
        "grup_baru" => {
            let label = input
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&t.teks)
                .to_owned();
            let mut kata = bersihkan_kata(input.kata.as_deref().unwrap_or(&[]));
            if kata.len() < 2 {
                // Bawaan: kata kunci pertanyaan + saran typo (bila ada).
                kata = bersihkan_kata(&teks::token_teks(&t.teks));
                if let Some(saran) = t.saran_typo.as_deref() {
                    if let Some(benar) = saran.split('→').nth(1) {
                        let benar = benar.trim().to_owned();
                        if !kata.contains(&benar) {
                            kata.push(benar);
                        }
                    }
                }
            }
            if kata.len() < 2 {
                return balasan::galat(422, "Grup baru butuh minimal 2 kata — isi kata secara manual");
            }
            let dibuat = create!(GrupSinonim {
                usaha_id: Some(usaha_id),
                label: label.as_str(),
                kata: kata_json(&kata).as_str(),
                varian_typo: None,
                sumber: "tambang_chat",
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await;
            if dibuat.is_err() {
                return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
            }
            if update!(t {
                status: "sudah_dipetakan"
            })
            .await
            .is_err()
            {
                return balasan::galat(500, "Status tidak bisa disimpan");
            }
            let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
        }
        "petakan" => {
            let Some(grup_id) = input.grup_id else {
                return balasan::galat(422, "grup_id wajib untuk aksi petakan");
            };
            let mut g = match ambil_grup_terkunci(&akses, grup_id).await {
                Ok(g) => g,
                Err(r) => return r,
            };
            if g.usaha_id != Some(usaha_id) {
                return balasan::galat(422, "Grup tujuan bukan milik usaha pertanyaan ini");
            }
            let mut kata = g.daftar_kata();
            for k in bersihkan_kata(input.kata.as_deref().unwrap_or(&[])) {
                if !kata.contains(&k) {
                    kata.push(k);
                }
            }
            let kata_s = kata_json(&kata);
            if update!(g { kata: kata_s.as_str() }).await.is_err() {
                return balasan::galat(500, "Grup sinonim tidak bisa disimpan");
            }
            if update!(t {
                status: "sudah_dipetakan"
            })
            .await
            .is_err()
            {
                return balasan::galat(500, "Status tidak bisa disimpan");
            }
            let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
        }
        "bank" => {
            let Some(jawaban) = input.jawaban.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                return balasan::galat(422, "jawaban wajib untuk aksi bank");
            };
            let dibuat = create!(BankJawaban {
                usaha_id: usaha_id,
                pemicu: t.teks.as_str(),
                jawaban: jawaban,
                kata_unit: None::<&str>,
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await;
            if dibuat.is_err() {
                return balasan::galat(500, "Bank jawaban tidak bisa disimpan");
            }
            if update!(t {
                status: "sudah_dipetakan"
            })
            .await
            .is_err()
            {
                return balasan::galat(500, "Status tidak bisa disimpan");
            }
        }
        lain => return balasan::galat(422, &format!("aksi {lain} tidak dikenal")),
    }
    balasan::ok(ringkasan_tanya(&t)).into_response()
}

// ---------- Usulan sinonim (antrean persetujuan) ----------

#[laravel::query]
pub struct ParamUsulan {
    pub usaha_id: Option<u64>,
    pub status: Option<String>,
}

pub async fn usulan(auth: Auth<User>, Query(param): Query<ParamUsulan>) -> Response {
    let akses = akses_login!(auth);
    let mut q = saring_tenant!(UsulanSinonim::query(), UsulanSinonim::usaha_id, &akses);
    if let Some(uid) = param.usaha_id {
        q = q.filter(UsulanSinonim::usaha_id.eq(uid));
    }
    let status = param.status.as_deref().filter(|s| !s.is_empty()).unwrap_or("menunggu");
    q = q.filter(UsulanSinonim::status.eq(status.to_owned()));
    match q.order_by(UsulanSinonim::id.desc()).limit(100).get().await {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan_usulan).collect();
            balasan::ok(json!({ "items": items })).into_response()
        }
        Err(_) => balasan::galat(500, "Usulan sinonim tidak bisa dibaca"),
    }
}

async fn ambil_usulan(akses: &Akses, id: u64) -> Result<UsulanSinonim, Response> {
    match UsulanSinonim::find(id).await {
        Ok(Some(u)) if !akses.boleh(u.usaha_id, PeranTenant::Admin) => {
            Err(balasan::galat(404, "Usulan tidak ditemukan"))
        }
        Ok(Some(u)) if u.status == "menunggu" => Ok(u),
        Ok(Some(_)) => Err(balasan::galat(422, "Usulan sudah diputuskan")),
        Ok(None) => Err(balasan::galat(404, "Usulan tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Usulan tidak bisa dibaca")),
    }
}

pub async fn setujui_usulan(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let mut u = match ambil_usulan(&akses, id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let dibuat = create!(GrupSinonim {
        usaha_id: Some(u.usaha_id),
        label: u.label.as_str(),
        kata: u.kata.as_str(),
        varian_typo: None,
        sumber: "usulan_ai",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await;
    match dibuat {
        Ok(g) => {
            let _ = update!(u { status: "disetujui" }).await;
            let _ = pengetahuan::tambang::segarkan_status_grup(u.usaha_id).await;
            (StatusCode::CREATED, balasan::ok(ringkasan_grup(&g))).into_response()
        }
        Err(_) => balasan::galat(500, "Grup sinonim tidak bisa disimpan"),
    }
}

pub async fn tolak_usulan(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let mut u = match ambil_usulan(&akses, id).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match update!(u { status: "ditolak" }).await {
        Ok(_) => balasan::ok(ringkasan_usulan(&u)).into_response(),
        Err(_) => balasan::galat(500, "Status tidak bisa disimpan"),
    }
}
