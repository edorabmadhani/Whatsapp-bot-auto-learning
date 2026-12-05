use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::handlers::usaha::wajib_login;
use crate::models::{ProviderAi, User, samarkan};

pub fn ringkasan(p: &ProviderAi) -> serde_json::Value {
    let preset = p.jenis_preset.as_deref().unwrap_or("");
    let cfg = if p.oauth() {
        Some(crate::ai::preset(preset))
    } else {
        None
    };
    json!({
        "id": p.id,
        "nama": p.nama,
        "metode_auth": p.metode_auth,
        "jenis_preset": p.jenis_preset,
        "preset_label": p.jenis_preset.as_deref().map(crate::ai::label_preset),
        "base_url": p.base_url,
        "api_key": p.api_key.as_deref().map(|k| samarkan(k)),
        "oauth_access": p.oauth_access.as_deref().map(|k| samarkan(k)),
        "oauth_refresh": p.oauth_refresh.as_deref().map(|k| samarkan(k)),
        "oauth_kedaluwarsa_pada": p.oauth_kedaluwarsa_pada.map(|t| t.as_second()),
        "akun_email": p.akun_email,
        "akun_nama": p.akun_nama,
        "terakhir_cek_pada": p.terakhir_cek_pada.map(|t| t.as_second()),
        "daftar_model": p.daftar_model_vec(),
        "sumber_model": p.sumber_model,
        "model_dideteksi_pada": p.model_dideteksi_pada.map(|t| t.as_second()),
        "status_koneksi": p.status_koneksi,
        "aktif": p.aktif,
        "transport_chat": crate::ai::transport_provider(p).nama(),
        "bisa_chat": crate::ai::bisa_chat_provider(p),
        "oauth_terkonfigurasi": cfg.as_ref().map(|c| c.terkonfigurasi()).unwrap_or(false),
        "oauth_varian": cfg.as_ref().map(|c| if c.varian_manual() { "manual" } else { "server" }),
        "oauth_alasan_belum": cfg.as_ref().and_then(|c| c.alasan_belum()),
    })
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let mut q = ProviderAi::query();
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(ProviderAi::nama.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Provider AI tidak bisa dibaca"),
    };
    match q
        .order_by(ProviderAi::id.asc())
        .limit(param.per_halaman())
        .offset(param.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let items: Vec<_> = semua.iter().map(ringkasan).collect();
            bungkus(items, total, &param).into_response()
        }
        Err(_) => balasan::galat(500, "Provider AI tidak bisa dibaca"),
    }
}

pub async fn show(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match ProviderAi::find(id).await {
        Ok(Some(p)) => balasan::ok(ringkasan(&p)).into_response(),
        Ok(None) => balasan::galat(404, "Provider AI tidak ditemukan"),
        Err(_) => balasan::galat(500, "Provider AI tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanProvider {
    #[validate(required)]
    pub nama: String,
    pub metode_auth: Option<String>,
    pub jenis_preset: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub aktif: Option<bool>,
}

fn validasi(input: &SimpanProvider) -> Result<(String, Option<String>), Response> {
    let metode = input.metode_auth.clone().unwrap_or_else(|| "api_key".to_owned());
    if metode != "api_key" && metode != "oauth" {
        return Err(balasan::galat(422, "metode_auth harus api_key atau oauth"));
    }
    let preset = input.jenis_preset.clone().filter(|s| !s.trim().is_empty());
    if let Some(p) = &preset {
        let sah = ["claude", "codex", "antigravity", "grok", "custom"];
        if !sah.contains(&p.as_str()) {
            return Err(balasan::galat(422, "jenis_preset tidak dikenal"));
        }
    }
    if metode == "oauth" {
        let Some(p) = &preset else {
            return Err(balasan::galat(422, "Provider oauth wajib memilih jenis_preset"));
        };
        if !crate::ai::PRESET_OAUTH.contains(&p.as_str()) {
            return Err(balasan::galat(
                422,
                "jenis_preset oauth harus claude, codex, antigravity, atau grok",
            ));
        }
    }
    Ok((metode, preset))
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanProvider>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let (metode, preset) = match validasi(&input) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let api_key = input.api_key.as_deref().filter(|s| !s.is_empty());
    match create!(ProviderAi {
        nama: input.nama.trim(),
        metode_auth: metode.as_str(),
        jenis_preset: preset.as_deref(),
        base_url: input.base_url.as_deref().filter(|s| !s.is_empty()),
        api_key: api_key,
        status_koneksi: "belum",
        aktif: input.aktif.unwrap_or(true),
        dibuat_pada: laravel::now(),
    })
    .await
    {
        Ok(p) => (StatusCode::CREATED, balasan::ok(ringkasan(&p))).into_response(),
        Err(_) => balasan::galat(500, "Provider AI tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahProvider {
    pub nama: Option<String>,
    pub metode_auth: Option<String>,
    pub jenis_preset: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahProvider>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let mut p = match ProviderAi::find(id).await {
        Ok(Some(p)) => p,
        Ok(None) => return balasan::galat(404, "Provider AI tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Provider AI tidak bisa dibaca"),
    };
    if let Some(nama) = input.nama.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if update!(p { nama: nama }).await.is_err() {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    if let Some(metode) = input.metode_auth.as_deref() {
        if metode != "api_key" && metode != "oauth" {
            return balasan::galat(422, "metode_auth harus api_key atau oauth");
        }
        if update!(p { metode_auth: metode }).await.is_err() {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    if let Some(preset) = input.jenis_preset.as_deref().filter(|s| !s.is_empty()) {
        if update!(p {
            jenis_preset: Some(preset)
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    if let Some(base) = input.base_url.as_deref() {
        let nilai = if base.is_empty() { None } else { Some(base) };
        if update!(p { base_url: nilai }).await.is_err() {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    if let Some(kunci) = input.api_key.as_deref().filter(|s| !s.is_empty()) {
        if update!(p { api_key: Some(kunci) }).await.is_err() {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(p { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Provider AI tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&p)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    let p = match ProviderAi::find(id).await {
        Ok(Some(p)) => p,
        Ok(None) => return balasan::galat(404, "Provider AI tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Provider AI tidak bisa dibaca"),
    };
    // HAPUS permanen (baris + token OAuth hilang; fungsi_ai.provider_ai_id
    // null_on_delete, jejak_provider cascade). Menonaktifkan adalah aksi
    // terpisah lewat PATCH { aktif: false } — jangan dicampur (temuan
    // pemilik 2026-12-04: tombol "Nonaktifkan" ternyata memanggil DELETE).
    match p.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Provider AI tidak bisa dihapus"),
    }
}

async fn cari(auth: &Auth<User>, id: u64) -> Result<ProviderAi, Response> {
    wajib_login(auth).await?;
    match ProviderAi::find(id).await {
        Ok(Some(p)) => Ok(p),
        Ok(None) => Err(balasan::galat(404, "Provider AI tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Provider AI tidak bisa dibaca")),
    }
}

/// Simpan hasil deteksi model ke baris provider agar daftar model
/// tetap tersedia sesudah halaman dimuat ulang (bug pemilik 2026-12-05).
/// Best-effort: kegagalan simpan tidak menggagalkan respons deteksi.
async fn simpan_hasil_deteksi(p: &ProviderAi, model: &[String], sumber: &str) {
    let daftar = serde_json::to_string(model).unwrap_or_else(|_| "[]".to_owned());
    let mut salinan = p.clone();
    let _ = update!(salinan {
        daftar_model: Some(daftar.as_str()),
        sumber_model: Some(sumber),
        model_dideteksi_pada: Some(laravel::now()),
    })
    .await;
}

/// POST /api/provider-ai/{id}/deteksi-model
pub async fn deteksi_model(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if p.oauth() {
        // OAuth (F-OAUTH-1): model dari endpoint live vendor bila ada
        // (Grok), selain itu daftar kurasi per preset — bukan lagi
        // daftar kosong. Token tetap disegarkan dulu.
        return match crate::ai::pemanggil::deteksi_model_oauth(&mut p).await {
            Ok((model, sumber)) => {
                crate::ai::tandai_status(p.id, "terhubung").await;
                simpan_hasil_deteksi(&p, &model, sumber).await;
                balasan::ok(json!({
                    "terhubung": true, "model": model, "metode": "oauth", "sumber": sumber
                }))
                .into_response()
            }
            Err(e) => balasan::galat(422, &e.pesan),
        };
    }
    match crate::ai::pemanggil::deteksi_model_api_key(&p).await {
        Ok(model) => {
            crate::ai::tandai_status(p.id, "terhubung").await;
            simpan_hasil_deteksi(&p, &model, "live").await;
            balasan::ok(json!({ "terhubung": true, "model": model, "metode": "api_key", "sumber": "live" }))
                .into_response()
        }
        Err(e) => {
            crate::ai::tandai_status(p.id, "gagal").await;
            balasan::galat(422, &e.pesan)
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct TesProvider {
    #[validate(required)]
    pub model: String,
}

/// POST /api/provider-ai/{id}/tes {model}
pub async fn tes(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<TesProvider>) -> Response {
    let p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if p.oauth() && !crate::ai::bisa_chat_provider(&p) {
        // Transport chat preset belum terimplementasi (Codex/Antigravity,
        // Gelombang 2): tes TIDAK memanggil chat — hanya status koneksi.
        // Catatan dibuat eksplisit agar "terhubung" tidak dibaca sebagai
        // bukti provider bisa menjawab Fungsi AI.
        return balasan::ok(json!({
            "terhubung": p.status_koneksi == "terhubung",
            "status_koneksi": p.status_koneksi,
            "balasan": null,
            "catatan": "Preset oauth ini belum punya transport chat yang terimplementasi; tes hanya memeriksa status koneksi, BUKAN kemampuan chat",
        }))
        .into_response();
    }
    match crate::ai::pemanggil::panggil(
        &p,
        &input.model,
        "Kamu asisten yang ringkas.",
        "Balas dengan satu kata: siap",
    )
    .await
    {
        Ok(teks) => {
            crate::ai::tandai_status(p.id, "terhubung").await;
            balasan::ok(json!({ "terhubung": true, "status_koneksi": "terhubung", "balasan": teks })).into_response()
        }
        Err(e) => balasan::galat(422, &e.pesan),
    }
}

/// Catat aksi provider ke jejak audit (pola jejak_mcp).
async fn catat_jejak(p: &ProviderAi, aktor: &str, aksi: &str, hasil: &str, keterangan: Option<&str>) {
    use crate::models::JejakProvider;
    let _ = create!(JejakProvider {
        provider_ai_id: p.id,
        nama_provider: p.nama.as_str(),
        aktor: aktor,
        aksi: aksi,
        hasil: hasil,
        keterangan: keterangan,
        waktu: laravel::now(),
    })
    .await;
}

/// POST /api/provider-ai/{id}/cek-akun — F-OAUTH-2: validasi token
/// (refresh dulu bila perlu), ambil identitas akun dari vendor, simpan
/// email/nama + cap waktu cek. Gagal → status `gagal` + alasan di UI.
pub async fn cek_akun(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if !p.oauth() {
        return balasan::galat(422, "Cek akun hanya untuk provider oauth");
    }
    let aktor = wajib_login(&auth).await.map(|u| u.email).unwrap_or_default();
    match crate::ai::oauth::cek_akun(&mut p).await {
        Ok(info) => {
            let email = info.email.clone();
            let nama = info.nama.clone();
            let mut segar = p.clone();
            let _ = update!(segar {
                akun_email: email.as_deref(),
                akun_nama: nama.as_deref(),
                terakhir_cek_pada: Some(laravel::now()),
                status_koneksi: "terhubung",
            })
            .await;
            catat_jejak(&p, &aktor, "cek-akun", "ok", Some(&format!("sumber {}", info.sumber))).await;
            let segar = ProviderAi::find(p.id).await.ok().flatten().unwrap_or(p);
            let mut data = ringkasan(&segar);
            data["akun_sumber"] = json!(info.sumber);
            balasan::ok(data).into_response()
        }
        Err(e) => {
            crate::ai::tandai_status(p.id, "gagal").await;
            let mut segar = p.clone();
            let _ = update!(segar {
                terakhir_cek_pada: Some(laravel::now())
            })
            .await;
            catat_jejak(&p, &aktor, "cek-akun", "gagal", Some(&e.pesan)).await;
            balasan::galat(422, &e.pesan)
        }
    }
}

/// POST /api/provider-ai/{id}/refresh-akun — F-OAUTH-2: refresh token
/// paksa sekarang. Gagal → status `gagal` + alasan, tanpa sukses palsu.
pub async fn refresh_akun(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if !p.oauth() {
        return balasan::galat(422, "Refresh token hanya untuk provider oauth");
    }
    let aktor = wajib_login(&auth).await.map(|u| u.email).unwrap_or_default();
    match crate::ai::oauth::refresh_paksa(&mut p).await {
        Ok(()) => {
            let mut segar = p.clone();
            let _ = update!(segar {
                terakhir_cek_pada: Some(laravel::now())
            })
            .await;
            catat_jejak(&p, &aktor, "refresh-token", "ok", None).await;
            let segar = ProviderAi::find(p.id).await.ok().flatten().unwrap_or(p);
            balasan::ok(ringkasan(&segar)).into_response()
        }
        Err(e) => {
            catat_jejak(&p, &aktor, "refresh-token", "gagal", Some(&e.pesan)).await;
            balasan::galat(422, &e.pesan)
        }
    }
}

/// GET /api/provider-ai/{id}/oauth/mulai → redirect authorize URL.
pub async fn oauth_mulai(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if !p.oauth() {
        return balasan::galat(422, "Provider ini bukan metode oauth");
    }
    match crate::ai::oauth::url_mulai(&mut p).await {
        Ok(url) => laravel::http::Redirect::to(&url).into_response(),
        Err(e) => balasan::galat(422, &e.pesan),
    }
}

/// GET /auth/provider/{preset}/callback — tanpa sesi; state wajib cocok.
pub async fn oauth_callback(Params(preset): Params<String>, Query(param): Query<ParamCallback>) -> Response {
    let kode = param.code.clone().unwrap_or_default();
    let state = param.state.clone().unwrap_or_default();
    if kode.is_empty() || state.is_empty() {
        return balasan::galat(422, "Callback OAuth tidak lengkap");
    }
    let kandidat = ProviderAi::query()
        .filter(ProviderAi::jenis_preset.eq(preset.as_str()) & ProviderAi::oauth_state.eq(state.as_str()))
        .first()
        .await;
    let mut p = match kandidat {
        Ok(Some(p)) => p,
        _ => return balasan::galat(422, "State OAuth tidak cocok"),
    };
    match crate::ai::oauth::selesaikan_callback(&mut p, &kode, &state).await {
        Ok(()) => laravel::http::Redirect::to("/pengaturan-ai?oauth=terhubung").into_response(),
        Err(e) => {
            crate::ai::tandai_status(p.id, "gagal").await;
            balasan::galat(422, &e.pesan)
        }
    }
}

#[laravel::query]
pub struct ParamCallback {
    pub code: Option<String>,
    pub state: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct TukarKode {
    #[validate(required)]
    pub kode: String,
}

/// POST /api/provider-ai/{id}/oauth/kode — varian KODE MANUAL: pemilik
/// menempel kode otorisasi (BUKAN token) dari halaman vendor.
pub async fn oauth_kode(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<TukarKode>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if !p.oauth() {
        return balasan::galat(422, "Provider ini bukan metode oauth");
    }
    match crate::ai::oauth::selesaikan_kode_manual(&mut p, &input.kode).await {
        Ok(()) => {
            let segar = ProviderAi::find(p.id).await.ok().flatten().unwrap_or(p);
            balasan::ok(ringkasan(&segar)).into_response()
        }
        Err(e) => {
            crate::ai::tandai_status(p.id, "gagal").await;
            balasan::galat(422, &e.pesan)
        }
    }
}

/// POST /api/provider-ai/{id}/oauth/putuskan — hapus token tersimpan.
pub async fn oauth_putuskan(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let mut p = match cari(&auth, id).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    if !p.oauth() {
        return balasan::galat(422, "Provider ini bukan metode oauth");
    }
    match crate::ai::oauth::putuskan(&mut p).await {
        Ok(()) => {
            let segar = ProviderAi::find(p.id).await.ok().flatten().unwrap_or(p);
            balasan::ok(ringkasan(&segar)).into_response()
        }
        Err(e) => balasan::galat(422, &e.pesan),
    }
}
