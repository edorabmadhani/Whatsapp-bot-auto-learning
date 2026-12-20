//! OAuth 2.1 untuk server MCP (spesifikasi otorisasi MCP): discovery
//! RFC 9728 + RFC 8414, registrasi klien dinamis RFC 7591, authorization
//! code + PKCE S256, refresh token berotasi. WaBotLearning adalah authorization
//! server-nya sendiri; hanya superadmin (sesi Google panel) yang boleh
//! menyetujui koneksi, lewat halaman persetujuan di panel.

use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::config::services::Wabot;
use crate::http::balasan;
use crate::http::handlers::masuk::superadmin;
use crate::http::handlers::usaha::wajib_login;
use crate::models::percakapan::dari_epoch;
use crate::models::{OauthKlien, OauthKode, OauthToken, SEMUA_CAKUPAN, User, hash_token, saring_cakupan};

const KUNCI_SESI: &str = "oauth_persetujuan_mcp";
const TTL_KODE_DETIK: i64 = 600;
const TTL_AKSES_DETIK: i64 = 3600;
const TTL_REFRESH_DETIK: i64 = 30 * 86400;

fn dasar() -> String {
    laravel::config()
        .section::<Wabot>()
        .app_url
        .trim_end_matches('/')
        .to_owned()
}

/// MCP belum tenant-scoped: seluruh pengelolaan klien/token OAuth hanya
/// untuk superadmin platform (tenant tidak boleh melihat/mencabutnya).
async fn wajib_platform(auth: &Auth<User>) -> Result<(), Response> {
    let akses = crate::http::tenant::akses(auth).await?;
    akses.wajib_platform()
}

fn sekarang() -> i64 {
    laravel::now().timestamp().as_second()
}

// ---------- Util query & encoding (pola yang sama dengan handlers/masuk) ----------

fn ambil_query(uri: &str, kunci: &str) -> Option<String> {
    let query = uri.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == kunci
        {
            return Some(urldecode(v));
        }
    }
    None
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => out.push(b),
                    Err(_) => out.push(bytes[i]),
                }
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn lompat(uri: &str, params: &[(&str, &str)]) -> Redirect {
    Redirect::to(&lompat_url(uri, params))
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn halaman_galat(status: u16, judul: &str, pesan: &str) -> Response {
    let html = format!(
        "<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><title>{} — WaBotLearning</title></head>\
         <body style=\"font-family:system-ui,sans-serif;background:#0b0f14;color:#e6edf3;display:flex;min-height:100vh;align-items:center;justify-content:center;margin:0\">\
         <main style=\"max-width:32rem;padding:2rem;background:#11161d;border:1px solid #26303c;border-radius:12px\">\
         <h1 style=\"font-size:1.25rem;margin:0 0 .5rem\">{}</h1><p style=\"color:#9fb0c0;line-height:1.5\">{}</p>\
         <p><a href=\"/\" style=\"color:#58a6ff\">Kembali ke panel WaBotLearning</a></p></main></body></html>",
        escape_html(judul),
        escape_html(judul),
        escape_html(pesan),
    );
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
        [(laravel::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        html,
    )
        .into_response()
}

fn galat_oauth(error: &str, deskripsi: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "error_description": deskripsi })),
    )
        .into_response()
}

// ---------- Discovery ----------

pub async fn penemuan_sumber() -> Response {
    let d = dasar();
    Json(json!({
        "resource": format!("{d}/mcp"),
        "authorization_servers": [d],
        "scopes_supported": SEMUA_CAKUPAN,
        "bearer_methods_supported": ["header"],
        "resource_documentation": format!("{d}/persetujuan-mcp"),
    }))
    .into_response()
}

pub async fn penemuan_server() -> Response {
    let d = dasar();
    Json(json!({
        "issuer": d,
        "authorization_endpoint": format!("{d}/oauth/authorize"),
        "token_endpoint": format!("{d}/oauth/token"),
        "registration_endpoint": format!("{d}/oauth/register"),
        "scopes_supported": SEMUA_CAKUPAN,
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
    }))
    .into_response()
}

// ---------- Registrasi klien dinamis (RFC 7591) ----------

/// Batas registrasi per IP: 10 percobaan per jam. Registrasi bersifat
/// terbuka (tanpa autentikasi) sesuai RFC 7591, jadi inilah remnya.
const BATAS_DAFTAR_PER_JAM: u32 = 10;

/// redirect_uri sah: https, atau http hanya untuk loopback (klien MCP
/// lokal seperti MCP Inspector memakai callback localhost).
fn redirect_sah(uri: &str) -> bool {
    if let Some(sisa) = uri.strip_prefix("https://") {
        return !sisa.is_empty() && !sisa.starts_with('/');
    }
    if let Some(sisa) = uri.strip_prefix("http://") {
        let host = sisa.split(['/', ':', '?', '#']).next().unwrap_or("");
        return matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1");
    }
    false
}

fn galat_daftar(error: &str, deskripsi: &str) -> Response {
    galat_oauth(error, deskripsi)
}

/// Registrasi TIDAK memakai Valid<> bawaan: kegagalan validasi framework
/// untuk rute web membalas redirect 302, yang mematahkan klien DCR
/// standar (temuan audit A2A 2026-12-05). Body JSON dibaca dan diperiksa
/// manual di sini agar semua kegagalan berbentuk JSON RFC 7591.
pub async fn daftar(request: Request) -> Response {
    // Rate limit per IP lebih dulu, sebelum pekerjaan apa pun.
    let kunci_batas = format!("oauth-register:{}", request.ip());
    match laravel::rate_limit::attempt(&kunci_batas, laravel::rate_limit::Limit::per_hour(BATAS_DAFTAR_PER_JAM)).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => {
            let tunggu = e.retry_after().as_secs().max(1);
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(laravel::http::header::RETRY_AFTER, tunggu.to_string())],
                Json(json!({
                    "error": "rate_limited",
                    "error_description": format!(
                        "Terlalu banyak percobaan registrasi dari alamat ini; coba lagi dalam {tunggu} detik"
                    ),
                })),
            )
                .into_response();
        }
        // Cache bermasalah: jangan patahkan registrasi yang sah.
        Err(_) => {}
    }

    let body: Value = match request.json::<Value>() {
        Ok(v) if v.is_object() => v,
        _ => {
            return galat_daftar(
                "invalid_client_metadata",
                "Body harus objek JSON metadata klien (RFC 7591)",
            );
        }
    };
    let redirect_uris: Vec<String> = match body.get("redirect_uris") {
        Some(Value::Array(items)) => {
            let mut uris = Vec::new();
            for item in items {
                match item.as_str() {
                    Some(s) if !s.is_empty() => uris.push(s.to_owned()),
                    _ => {
                        return galat_daftar(
                            "invalid_redirect_uri",
                            "redirect_uris harus array string yang tidak kosong",
                        );
                    }
                }
            }
            uris
        }
        _ => {
            return galat_daftar(
                "invalid_redirect_uri",
                "redirect_uris wajib ada dan berupa array string",
            );
        }
    };
    if redirect_uris.is_empty() {
        return galat_daftar("invalid_redirect_uri", "redirect_uris tidak boleh kosong");
    }
    if let Some(buruk) = redirect_uris.iter().find(|u| !redirect_sah(u)) {
        return galat_daftar(
            "invalid_redirect_uri",
            &format!("redirect_uri tidak sah (wajib https, atau http loopback): {buruk}"),
        );
    }
    if let Some(jenis) = body.get("grant_types") {
        let sah = jenis.as_array().is_some_and(|a| {
            a.iter()
                .all(|g| matches!(g.as_str(), Some("authorization_code" | "refresh_token")))
        });
        if !sah {
            return galat_daftar(
                "invalid_client_metadata",
                "grant_types hanya authorization_code dan refresh_token",
            );
        }
    }
    if let Some(jenis) = body.get("response_types") {
        let sah = jenis
            .as_array()
            .is_some_and(|a| a.iter().all(|g| g.as_str() == Some("code")));
        if !sah {
            return galat_daftar("invalid_client_metadata", "response_types hanya code");
        }
    }
    if let Some(n) = body.get("client_name") {
        if !n.is_string() {
            return galat_daftar("invalid_client_metadata", "client_name harus string");
        }
    }
    if let Some(s) = body.get("scope") {
        if !s.is_string() {
            return galat_daftar("invalid_client_metadata", "scope harus string");
        }
    }
    let nama = body
        .get("client_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Klien MCP")
        .to_owned();
    let cakupan = match body.get("scope").and_then(Value::as_str) {
        Some(s) => {
            let hasil = saring_cakupan(s);
            if hasil.is_empty() {
                return galat_daftar(
                    "invalid_scope",
                    "scope tidak dikenal; gunakan mcp:baca mcp:tulis mcp:hapus mcp:admin",
                );
            }
            hasil.join(" ")
        }
        None => SEMUA_CAKUPAN.join(" "),
    };
    let client_id = format!("wabotlearning_klien_{}", laravel::str::random(24));
    let uris = serde_json::to_string(&redirect_uris).unwrap_or_else(|_| "[]".to_owned());
    let dibuat = create!(OauthKlien {
        client_id: client_id.as_str(),
        nama: nama.as_str(),
        redirect_uris: uris.as_str(),
        cakupan: cakupan.as_str(),
        terlindungi: false,
        dibuat_pada: laravel::now(),
    })
    .await;
    match dibuat {
        Ok(k) => (
            StatusCode::CREATED,
            Json(json!({
                "client_id": k.client_id,
                "client_name": k.nama,
                "redirect_uris": k.daftar_redirect(),
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
                "scope": k.cakupan,
                "client_id_issued_at": sekarang(),
            })),
        )
            .into_response(),
        Err(_) => galat_oauth("server_error", "Klien tidak bisa didaftarkan"),
    }
}

// ---------- Authorization endpoint + persetujuan ----------

struct Permintaan {
    klien: OauthKlien,
    redirect_uri: String,
    cakupan: String,
    state: Option<String>,
    code_challenge: String,
}

async fn validasi_permintaan(request: &Request) -> Result<Permintaan, Response> {
    let uri = request.uri().to_string();
    let ambil = |k: &str| ambil_query(&uri, k);
    let Some(client_id) = ambil("client_id") else {
        return Err(halaman_galat(
            400,
            "Permintaan tidak lengkap",
            "Parameter client_id wajib ada.",
        ));
    };
    let klien = match OauthKlien::first_where(OauthKlien::client_id.eq(client_id.as_str())).await {
        Ok(Some(k)) if k.dicabut_pada.is_none() => k,
        _ => {
            return Err(halaman_galat(
                400,
                "Klien tidak dikenal",
                "client_id tidak terdaftar atau sudah dicabut. Daftarkan klien lewat /oauth/register.",
            ));
        }
    };
    let Some(redirect_uri) = ambil("redirect_uri") else {
        return Err(halaman_galat(
            400,
            "Permintaan tidak lengkap",
            "Parameter redirect_uri wajib ada.",
        ));
    };
    if !klien.redirect_sah(&redirect_uri) {
        return Err(halaman_galat(
            400,
            "redirect_uri tidak cocok",
            "redirect_uri harus sama persis dengan yang didaftarkan klien.",
        ));
    }
    let state = ambil("state");
    let mut dengan_state: Vec<(&str, &str)> = Vec::new();
    if let Some(s) = state.as_deref() {
        dengan_state.push(("state", s));
    }
    let gagal = |error: &str, deskripsi: &str| -> Response {
        let mut params = vec![("error", error), ("error_description", deskripsi)];
        params.extend(dengan_state.iter().copied());
        lompat(&redirect_uri, &params).into_response()
    };
    if ambil("response_type").as_deref() != Some("code") {
        return Err(gagal(
            "unsupported_response_type",
            "Hanya response_type=code yang didukung",
        ));
    }
    let Some(code_challenge) = ambil("code_challenge") else {
        return Err(gagal("invalid_request", "code_challenge (PKCE) wajib ada"));
    };
    if ambil("code_challenge_method").as_deref() != Some("S256") {
        return Err(gagal(
            "invalid_request",
            "code_challenge_method harus S256 — PKCE plain tidak diterima",
        ));
    }
    // Cakupan akhir = irisan permintaan dengan yang didaftarkan klien.
    let diminta = ambil("scope").unwrap_or_else(|| klien.cakupan.clone());
    let hasil_saring = saring_cakupan(&diminta);
    let terdaftar: Vec<String> = klien.cakupan.split_whitespace().map(str::to_owned).collect();
    let cakupan: Vec<String> = hasil_saring.into_iter().filter(|c| terdaftar.contains(c)).collect();
    if cakupan.is_empty() {
        return Err(gagal(
            "invalid_scope",
            "scope yang diminta tidak termasuk cakupan klien",
        ));
    }
    Ok(Permintaan {
        klien,
        redirect_uri,
        cakupan: cakupan.join(" "),
        state,
        code_challenge,
    })
}

pub async fn otorisasi(auth: Auth<User>, session: Session, request: Request) -> Response {
    let permintaan = match validasi_permintaan(&request).await {
        Ok(p) => p,
        Err(r) => return r,
    };
    let user = match auth.user().await {
        Ok(Some(u)) => u,
        _ => {
            // Belum masuk: mulai login Google panel, kembali ke URL ini.
            let asal = request.uri().to_string();
            return Redirect::to(&format!("/api/auth/google?redirect={}", urlencode(&asal))).into_response();
        }
    };
    if !superadmin(&user.email) && !crate::http::tenant::adalah_superadmin_platform(&user) {
        return halaman_galat(
            403,
            "Bukan superadmin",
            "Hanya superadmin WaBotLearning yang boleh menyetujui koneksi MCP.",
        );
    }
    let pending = json!({
        "klien_id": permintaan.klien.id,
        "client_id": permintaan.klien.client_id,
        "nama_klien": permintaan.klien.nama,
        "redirect_uri": permintaan.redirect_uri,
        "cakupan": permintaan.cakupan,
        "state": permintaan.state,
        "code_challenge": permintaan.code_challenge,
        "user_id": user.id,
    });
    session.put(KUNCI_SESI, pending.to_string());
    Redirect::to("/persetujuan-mcp").into_response()
}

fn ambil_pending(session: &Session) -> Option<Value> {
    session
        .get::<String>(KUNCI_SESI)
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub async fn permintaan(auth: Auth<User>, session: Session) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !superadmin(&user.email) && !crate::http::tenant::adalah_superadmin_platform(&user) {
        return balasan::galat(403, "Hanya superadmin yang boleh menyetujui koneksi MCP");
    }
    match ambil_pending(&session) {
        Some(p) => balasan::ok(json!({
            "client_id": p["client_id"],
            "nama_klien": p["nama_klien"],
            "redirect_uri": p["redirect_uri"],
            "cakupan": p["cakupan"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>(),
        }))
        .into_response(),
        None => balasan::galat(404, "Tidak ada permintaan persetujuan yang menunggu"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct Keputusan {
    #[validate(required)]
    pub setuju: bool,
}

pub async fn keputusan(auth: Auth<User>, session: Session, Valid(input): Valid<Keputusan>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !superadmin(&user.email) && !crate::http::tenant::adalah_superadmin_platform(&user) {
        return balasan::galat(403, "Hanya superadmin yang boleh menyetujui koneksi MCP");
    }
    let Some(p) = ambil_pending(&session) else {
        return balasan::galat(404, "Tidak ada permintaan persetujuan yang menunggu");
    };
    session.forget(KUNCI_SESI);
    let redirect_uri = p["redirect_uri"].as_str().unwrap_or("").to_owned();
    let state = p["state"].as_str().map(str::to_owned);
    if !input.setuju {
        let mut params: Vec<(&str, &str)> = vec![("error", "access_denied")];
        if let Some(s) = state.as_deref() {
            params.push(("state", s));
        }
        return balasan::ok(json!({ "redirect": lompat_url(&redirect_uri, &params) })).into_response();
    }
    let kode = laravel::str::random(48);
    let dibuat = create!(OauthKode {
        kode_hash: hash_token(&kode).as_str(),
        klien_id: p["klien_id"].as_u64().unwrap_or(0),
        user_id: user.id,
        redirect_uri: redirect_uri.as_str(),
        cakupan: p["cakupan"].as_str().unwrap_or(""),
        code_challenge: p["code_challenge"].as_str().unwrap_or(""),
        kedaluwarsa_pada: dari_epoch(sekarang() + TTL_KODE_DETIK),
    })
    .await;
    match dibuat {
        Ok(_) => {
            let mut params: Vec<(&str, &str)> = vec![("code", kode.as_str())];
            if let Some(s) = state.as_deref() {
                params.push(("state", s));
            }
            balasan::ok(json!({ "redirect": lompat_url(&redirect_uri, &params) })).into_response()
        }
        Err(_) => balasan::galat(500, "Kode otorisasi tidak bisa dibuat"),
    }
}

fn lompat_url(uri: &str, params: &[(&str, &str)]) -> String {
    let gabung = params
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join("&");
    let pemisah = if uri.contains('?') { '&' } else { '?' };
    format!("{uri}{pemisah}{gabung}")
}

// ---------- Token endpoint ----------

#[laravel::input]
#[validate(anyone)]
pub struct MintaToken {
    #[validate(required)]
    pub grant_type: String,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    pub code_verifier: Option<String>,
    pub refresh_token: Option<String>,
}

/// base64url tanpa padding (pola yang sama dengan ai::oauth).
fn base64url(data: &[u8]) -> String {
    let tabel = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(tabel[(n >> 18) as usize & 63] as char);
        out.push(tabel[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(tabel[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(tabel[n as usize & 63] as char);
        }
    }
    out
}

fn tantangan_s256(verifier: &str) -> String {
    base64url(&Sha256::digest(verifier.as_bytes()))
}

async fn terbitkan(klien_id: u64, user_id: u64, cakupan: &str, keluarga: &str) -> Result<Value, Response> {
    let akses = format!("wabotlearning_oat_{}", laravel::str::random(48));
    let refresh = format!("wabotlearning_ort_{}", laravel::str::random(48));
    let dibuat = create!(OauthToken {
        klien_id: klien_id,
        user_id: user_id,
        akses_hash: hash_token(&akses).as_str(),
        refresh_hash: Some(hash_token(&refresh).as_str()),
        cakupan: cakupan,
        keluarga: Some(keluarga),
        kedaluwarsa_pada: dari_epoch(sekarang() + TTL_AKSES_DETIK),
        dibuat_pada: laravel::now(),
    })
    .await;
    match dibuat {
        Ok(_) => Ok(json!({
            "access_token": akses,
            "token_type": "Bearer",
            "expires_in": TTL_AKSES_DETIK,
            "refresh_token": refresh,
            "scope": cakupan,
        })),
        Err(_) => Err(galat_oauth("server_error", "Token tidak bisa diterbitkan")),
    }
}

pub async fn token(Valid(input): Valid<MintaToken>) -> Response {
    match input.grant_type.as_str() {
        "authorization_code" => {
            let Some(kode_mentah) = input.code.as_deref().filter(|s| !s.is_empty()) else {
                return galat_oauth("invalid_request", "code wajib ada");
            };
            let baris = match OauthKode::first_where(OauthKode::kode_hash.eq(hash_token(kode_mentah).as_str())).await {
                Ok(Some(k)) => k,
                _ => return galat_oauth("invalid_grant", "Kode otorisasi tidak dikenal"),
            };
            if baris.dipakai_pada.is_some() {
                return galat_oauth("invalid_grant", "Kode otorisasi sudah dipakai");
            }
            if laravel::now().timestamp() > baris.kedaluwarsa_pada {
                return galat_oauth("invalid_grant", "Kode otorisasi sudah kedaluwarsa");
            }
            let klien = match OauthKlien::find(baris.klien_id).await {
                Ok(Some(k)) if k.dicabut_pada.is_none() => k,
                _ => return galat_oauth("invalid_grant", "Klien sudah dicabut"),
            };
            if input.client_id.as_deref() != Some(klien.client_id.as_str()) {
                return galat_oauth("invalid_grant", "client_id tidak cocok dengan kode");
            }
            if input.redirect_uri.as_deref() != Some(baris.redirect_uri.as_str()) {
                return galat_oauth("invalid_grant", "redirect_uri tidak cocok dengan permintaan otorisasi");
            }
            let Some(verifier) = input.code_verifier.as_deref().filter(|s| !s.is_empty()) else {
                return galat_oauth("invalid_request", "code_verifier (PKCE) wajib ada");
            };
            if tantangan_s256(verifier) != baris.code_challenge {
                return galat_oauth("invalid_grant", "code_verifier tidak cocok dengan code_challenge");
            }
            // Sekali pakai: tandai dipakai sebelum menerbitkan token.
            // Pasangan token pertama memulai rumpun (keluarga) baru.
            let mut baris = baris;
            let _ = update!(baris {
                dipakai_pada: Some(laravel::now())
            })
            .await;
            let keluarga = format!("klg_{}", laravel::str::random(24));
            match terbitkan(baris.klien_id, baris.user_id, &baris.cakupan, &keluarga).await {
                Ok(v) => Json(v).into_response(),
                Err(r) => r,
            }
        }
        "refresh_token" => {
            let Some(mentah) = input.refresh_token.as_deref().filter(|s| !s.is_empty()) else {
                return galat_oauth("invalid_request", "refresh_token wajib ada");
            };
            let baris = match OauthToken::dari_refresh(mentah).await {
                Ok(Some(t)) => t,
                _ => return galat_oauth("invalid_grant", "Refresh token tidak dikenal"),
            };
            if baris.dicabut_pada.is_some() {
                // Deteksi pemakaian ulang: baris ini sudah dicabut TAPI
                // ada penerusnya (pernah dirotasi) — refresh lama yang
                // muncul lagi berarti bocor/disalahgunakan. Cabut
                // seluruh rumpun token klien ini (RFC 6819 §5.2.2.3).
                let rumpun = OauthToken::query()
                    .filter(OauthToken::klien_id.eq(baris.klien_id))
                    .get()
                    .await
                    .unwrap_or_default();
                let keluarga = baris.keluarga.clone();
                // Baris warisan tanpa keluarga: rumpun = semua token
                // klien ini. Baris berkeluarga: hanya keluarga yang sama.
                let sekeluarga: Vec<&OauthToken> = rumpun
                    .iter()
                    .filter(|t| match &keluarga {
                        Some(k) => t.keluarga.as_ref() == Some(k),
                        None => true,
                    })
                    .collect();
                let ada_penerus = sekeluarga.iter().any(|t| t.id > baris.id);
                if ada_penerus {
                    let id_aktif: Vec<u64> = sekeluarga
                        .iter()
                        .filter(|t| t.dicabut_pada.is_none())
                        .map(|t| t.id)
                        .collect();
                    for id in id_aktif {
                        if let Ok(Some(mut t)) = OauthToken::find(id).await {
                            let _ = update!(t {
                                dicabut_pada: laravel::now()
                            })
                            .await;
                        }
                    }
                    crate::log_error::catat(
                        crate::log_error::PERINGATAN,
                        crate::log_error::MCP,
                        "Pemakaian ulang refresh token OAuth terdeteksi — seluruh rumpun token klien dicabut",
                        Some(json!({ "klien_id": baris.klien_id, "token_id": baris.id })),
                        None,
                        None,
                    )
                    .await;
                    return galat_oauth(
                        "invalid_grant",
                        "Refresh token sudah pernah dirotasi dan dipakai ulang — seluruh sesi klien dicabut, hubungkan ulang",
                    );
                }
                return galat_oauth("invalid_grant", "Refresh token sudah dicabut");
            }
            if baris.dibuat_pada.as_second() + TTL_REFRESH_DETIK <= sekarang() {
                return galat_oauth("invalid_grant", "Refresh token sudah kedaluwarsa — hubungkan ulang");
            }
            let klien = match OauthKlien::find(baris.klien_id).await {
                Ok(Some(k)) if k.dicabut_pada.is_none() => k,
                _ => return galat_oauth("invalid_grant", "Klien sudah dicabut"),
            };
            if let Some(cid) = input.client_id.as_deref() {
                if cid != klien.client_id {
                    return galat_oauth("invalid_grant", "client_id tidak cocok dengan refresh token");
                }
            }
            // Rotasi: baris lama dicabut, pasangan token baru diterbitkan
            // dalam rumpun (keluarga) yang sama.
            let keluarga = baris
                .keluarga
                .clone()
                .unwrap_or_else(|| format!("klg_{}", laravel::str::random(24)));
            let mut baris = baris;
            let _ = update!(baris {
                dicabut_pada: Some(laravel::now())
            })
            .await;
            match terbitkan(baris.klien_id, baris.user_id, &baris.cakupan, &keluarga).await {
                Ok(v) => Json(v).into_response(),
                Err(r) => r,
            }
        }
        _ => galat_oauth(
            "unsupported_grant_type",
            "grant_type harus authorization_code atau refresh_token",
        ),
    }
}

// ---------- Panel: kelola klien & token OAuth ----------

pub async fn klien_index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_platform(&auth).await {
        return r;
    }
    let semua = match OauthKlien::query().order_by(OauthKlien::id.asc()).get().await {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Klien OAuth tidak bisa dibaca"),
    };
    let mut daftar = Vec::new();
    for k in &semua {
        let token = OauthToken::query()
            .filter(OauthToken::klien_id.eq(k.id))
            .get()
            .await
            .unwrap_or_default();
        let token_json: Vec<Value> = token
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "cakupan": t.cakupan,
                    "dibuat_pada": t.dibuat_pada.as_second(),
                    "kedaluwarsa_pada": t.kedaluwarsa_pada.as_second(),
                    "terakhir_dipakai_pada": t.terakhir_dipakai_pada.as_ref().map(|x| x.as_second()),
                    "dicabut_pada": t.dicabut_pada.as_ref().map(|x| x.as_second()),
                    "berlaku": t.berlaku(),
                })
            })
            .collect();
        daftar.push(json!({
            "id": k.id,
            "client_id": k.client_id,
            "nama": k.nama,
            "redirect_uris": k.daftar_redirect(),
            "cakupan": k.cakupan,
            "terlindungi": k.terlindungi,
            "dibuat_pada": k.dibuat_pada.as_second(),
            "dicabut_pada": k.dicabut_pada.as_ref().map(|x| x.as_second()),
            "token": token_json,
        }));
    }
    balasan::ok(daftar).into_response()
}

pub async fn klien_cabut(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_platform(&auth).await {
        return r;
    }
    let mut k = match OauthKlien::find(id).await {
        Ok(Some(k)) => k,
        Ok(None) => return balasan::galat(404, "Klien OAuth tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Klien OAuth tidak bisa dibaca"),
    };
    if k.dicabut_pada.is_none() {
        if update!(k {
            dicabut_pada: laravel::now()
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Klien OAuth tidak bisa dicabut");
        }
    }
    let token = OauthToken::query()
        .filter(OauthToken::klien_id.eq(id))
        .get()
        .await
        .unwrap_or_default();
    for mut t in token {
        if t.dicabut_pada.is_none() {
            let _ = update!(t {
                dicabut_pada: laravel::now()
            })
            .await;
        }
    }
    StatusCode::NO_CONTENT.into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahTerlindungi {
    #[validate(required)]
    pub terlindungi: bool,
}

/// Panel: nyala/matikan status terlindungi satu klien OAuth. Klien
/// terlindungi tidak bisa dicabut lewat MCP (hanya dari panel).
pub async fn klien_terlindungi(
    auth: Auth<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<UbahTerlindungi>,
) -> Response {
    if let Err(r) = wajib_platform(&auth).await {
        return r;
    }
    let mut k = match OauthKlien::find(id).await {
        Ok(Some(k)) => k,
        Ok(None) => return balasan::galat(404, "Klien OAuth tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Klien OAuth tidak bisa dibaca"),
    };
    match update!(k {
        terlindungi: input.terlindungi
    })
    .await
    {
        Ok(_) => balasan::ok(json!({ "id": id, "terlindungi": input.terlindungi })).into_response(),
        Err(_) => balasan::galat(500, "Status terlindungi tidak bisa diubah"),
    }
}

pub async fn token_cabut(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_platform(&auth).await {
        return r;
    }
    let mut t = match OauthToken::find(id).await {
        Ok(Some(t)) => t,
        Ok(None) => return balasan::galat(404, "Token OAuth tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Token OAuth tidak bisa dibaca"),
    };
    if t.dicabut_pada.is_none() {
        if update!(t {
            dicabut_pada: laravel::now()
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Token OAuth tidak bisa dicabut");
        }
    }
    StatusCode::NO_CONTENT.into_response()
}
