use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::config::services::Wabot;
use crate::mcp;
use crate::mcp::Tingkat;
use crate::mcp::alat::ringkasan::samarkan_nomor;
use crate::models::{JejakMcp, OauthKlien, OauthToken, TokenMcp, hash_token};

#[laravel::input]
#[validate(anyone)]
pub struct PanggilanRpc {
    pub id: Option<Value>,
    #[validate(required)]
    pub method: String,
    pub params: Option<Value>,
}

fn rpc_ok(id: &Value, result: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn rpc_galat(id: &Value, code: i64, pesan: &str) -> Response {
    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": pesan },
    }))
    .into_response()
}

/// Identitas pemanggil MCP: token statis lama ATAU token akses OAuth 2.1.
enum Aktor {
    Statis(TokenMcp),
    OAuth { token: OauthToken, klien: OauthKlien },
}

impl Aktor {
    fn nama(&self) -> String {
        match self {
            Aktor::Statis(t) => t.nama.clone(),
            Aktor::OAuth { klien, .. } => format!("OAuth: {}", klien.nama),
        }
    }

    fn boleh(&self, tingkat: Tingkat) -> bool {
        match self {
            // Token statis lama: "baca" hanya membaca; "baca+ubah" semua
            // tingkat (perilaku lama dipertahankan apa adanya).
            Aktor::Statis(t) => tingkat == Tingkat::Baca || t.cakupan == "baca+ubah",
            Aktor::OAuth { token, .. } => crate::models::punya_cakupan(&token.cakupan, tingkat.cakupan_oauth()),
        }
    }

    fn pesan_tolak(&self, tingkat: Tingkat) -> String {
        match self {
            Aktor::Statis(_) => "Token ini hanya boleh membaca".to_owned(),
            Aktor::OAuth { .. } => format!("Token OAuth tidak punya cakupan {}", tingkat.cakupan_oauth()),
        }
    }

    async fn sentuh(&mut self) {
        match self {
            Aktor::Statis(t) => {
                let _ = update!(t {
                    terakhir_dipakai_pada: laravel::now()
                })
                .await;
            }
            Aktor::OAuth { token, .. } => {
                let _ = update!(token {
                    terakhir_dipakai_pada: laravel::now()
                })
                .await;
            }
        }
    }
}

/// Otentikasi pemanggil; Err berisi pesan yang jelas untuk penolakan
/// (dibedakan: dicabut vs kedaluwarsa vs tidak dikenal).
async fn otentikasi(mentah: &str) -> Result<Aktor, &'static str> {
    if let Ok(Some(t)) = TokenMcp::first_where(TokenMcp::hash.eq(hash_token(mentah).as_str())).await {
        if t.dicabut_pada.is_some() {
            return Err("Token MCP sudah dicabut");
        }
        if t.kedaluwarsa() {
            return Err("Token MCP sudah kedaluwarsa — buat token baru di panel Kunci API");
        }
        // Tool MCP belum dipetakan per tenant: hanya token milik superadmin
        // platform (atau warisan tanpa pembuat) yang boleh dipakai, supaya
        // token tenant tidak pernah menjadi jalur baca lintas-tenant.
        if let Some(uid) = t.user_id {
            let platform = match crate::models::User::find(uid).await {
                Ok(Some(u)) => crate::http::tenant::adalah_superadmin_platform(&u),
                _ => false,
            };
            if !platform {
                return Err("Token MCP hanya untuk superadmin platform");
            }
        }
        return Ok(Aktor::Statis(t));
    }
    if let Ok(Some(t)) = OauthToken::dari_akses(mentah).await {
        if !t.berlaku() {
            return Err("Token OAuth sudah kedaluwarsa atau dicabut — hubungkan ulang");
        }
        if let Ok(Some(k)) = OauthKlien::find(t.klien_id).await {
            if k.dicabut_pada.is_none() {
                return Ok(Aktor::OAuth { token: t, klien: k });
            }
        }
        return Err("Klien OAuth sudah dicabut");
    }
    Err("Token MCP tidak valid")
}

fn tak_sah(pesan: &str) -> Response {
    let dasar = laravel::config().section::<Wabot>().app_url.clone();
    let dasar = dasar.trim_end_matches('/');
    (
        StatusCode::UNAUTHORIZED,
        [(
            laravel::http::header::WWW_AUTHENTICATE,
            format!(
                "Bearer resource_metadata=\"{dasar}/.well-known/oauth-protected-resource\", scope=\"mcp:baca mcp:tulis mcp:hapus mcp:admin\""
            ),
        )],
        Json(json!({ "success": false, "data": null, "message": pesan })),
    )
        .into_response()
}

/// MCP hanya menerima POST; metode lain (probing klien, health check
/// keliru) dijawab 405 dengan Allow: POST secara eksplisit.
pub async fn metode_salah() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(laravel::http::header::ALLOW, "POST")],
        Json(json!({
            "success": false,
            "data": null,
            "message": "Server MCP hanya menerima POST",
        })),
    )
        .into_response()
}

/// Ringkas argumen tool untuk jejak audit: nilai rahasia disamarkan
/// rekursif dengan helper yang sama seperti log_error
/// (`samarkan_konteks`: token/api_key/secret/authorization/dll →
/// `****` + 4 karakter terakhir, termasuk di objek/array bersarang),
/// nomor telepon disamarkan, string panjang dipotong, hasil dibatasi
/// 300 karakter.
fn ringkas_argumen(arg: &Value) -> String {
    fn samarkan(v: &Value) -> Value {
        match v {
            Value::Object(peta) => Value::Object(
                peta.iter()
                    .map(|(k, x)| {
                        let nilai = if matches!(k.as_str(), "kontak" | "nomor" | "tujuan" | "telepon")
                            && x.as_str().is_some()
                        {
                            json!(samarkan_nomor(x.as_str().unwrap()))
                        } else {
                            samarkan(x)
                        };
                        (k.clone(), nilai)
                    })
                    .collect(),
            ),
            Value::Array(a) => Value::Array(a.iter().map(samarkan).collect()),
            Value::String(teks) => {
                let hanya_digit: String = teks.chars().filter(|c| c.is_ascii_digit()).collect();
                if teks.len() >= 9 && hanya_digit.len() >= 9 && hanya_digit.len() * 2 >= teks.len() {
                    json!(samarkan_nomor(&hanya_digit))
                } else if teks.len() > 120 {
                    json!(format!(
                        "{}...",
                        &teks[..teks
                            .char_indices()
                            .take_while(|(i, _)| *i < 120)
                            .last()
                            .map(|(i, _)| i)
                            .unwrap_or(0)]
                    ))
                } else {
                    v_clone(teks)
                }
            }
            lain => lain.clone(),
        }
    }
    fn v_clone(s: &str) -> Value {
        json!(s)
    }
    let aman = crate::log_error::samarkan_konteks(arg);
    let teks = samarkan(&aman).to_string();
    if teks.len() > 300 {
        teks.chars().take(300).collect()
    } else {
        teks
    }
}

async fn catat_jejak(aktor: &Aktor, tool: &str, arg: &Value, hasil: &str) {
    let (token_mcp_id, oauth_token_id) = match aktor {
        Aktor::Statis(t) => (Some(t.id), None),
        Aktor::OAuth { token, .. } => (None, Some(token.id)),
    };
    let _ = create!(JejakMcp {
        token_mcp_id: token_mcp_id,
        oauth_token_id: oauth_token_id,
        nama_token: aktor.nama().as_str(),
        tool: tool,
        argumen: Some(ringkas_argumen(arg).as_str()),
        hasil: hasil,
        waktu: laravel::now(),
    })
    .await;
}

/// Validasi anti-placeholder untuk `alasan` (audit A2A 2026-12-05):
/// alasan wajib bermakna. Konservatif — hanya menolak yang jelas
/// placeholder: kurang dari 3 karakter, kata uji yang persis
/// ("test"/"coba"/"asdf"), atau satu karakter yang diulang
/// ("aaa", "---", "..."). Alasan pendek yang nyata (mis. "fix",
/// "uji") tetap lolos.
fn alasan_sah(mentah: &str) -> bool {
    let t = mentah.trim();
    if t.chars().count() < 3 {
        return false;
    }
    let kecil = t.to_lowercase();
    if matches!(kecil.as_str(), "test" | "coba" | "asdf") {
        return false;
    }
    let pertama = t.chars().next().unwrap();
    !t.chars().all(|c| c == pertama)
}

/// Tool control-plane pencabutan kredensial. Selain tingkat Hapus,
/// keduanya menuntut penjagaan ekstra (lihat `periksa_cabut`).
const TOOL_CABUT: [&str; 2] = ["cabut_token_mcp", "cabut_klien_oauth"];

/// Penjagaan tool pencabutan (audit A2A 2026-12-05, temuan risiko
/// tertinggi kedua):
/// 1. Wajib cakupan mcp:admin — token statis tidak pernah memilikinya,
///    jadi pencabutan lewat token statis selalu ditolak di sini.
/// 2. Kredensial `terlindungi` tidak bisa dicabut lewat MCP sama
///    sekali (panel saja).
/// 3. Non-eskalasi: tingkat hak data sasaran tidak boleh melebihi
///    tingkat hak data pemanggil (mcp:admin bukan hak data).
async fn periksa_cabut(aktor: &Aktor, nama: &str, arg: &Value) -> Result<(), String> {
    let (tingkat_aktor, admin) = match aktor {
        Aktor::OAuth { token, .. } => (
            crate::models::tingkat_cakupan(&token.cakupan),
            crate::models::punya_admin(&token.cakupan),
        ),
        Aktor::Statis(t) => (t.tingkat(), false),
    };
    if !admin {
        return Err(
            "Tool pencabutan kredensial butuh cakupan mcp:admin — cabut kredensial dari panel Kunci API".to_owned(),
        );
    }
    if nama == "cabut_token_mcp" {
        if let Some(id) = arg.get("token_id").and_then(Value::as_u64)
            && let Ok(Some(t)) = TokenMcp::find(id).await
        {
            if t.terlindungi {
                return Err("Token ini terlindungi — pencabutan hanya bisa dari panel Kunci API".to_owned());
            }
            if t.tingkat() > tingkat_aktor {
                return Err("Ditolak oleh aturan non-eskalasi: token sasaran lebih berhak dari pemanggil".to_owned());
            }
        }
    }
    if nama == "cabut_klien_oauth" {
        if let Some(id) = arg.get("klien_id").and_then(Value::as_u64)
            && let Ok(Some(k)) = OauthKlien::find(id).await
        {
            if k.terlindungi {
                return Err("Klien ini terlindungi — pencabutan hanya bisa dari panel Kunci API".to_owned());
            }
            if crate::models::tingkat_cakupan(&k.cakupan) > tingkat_aktor {
                return Err("Ditolak oleh aturan non-eskalasi: klien sasaran lebih berhak dari pemanggil".to_owned());
            }
        }
    }
    Ok(())
}

pub async fn tangani(rpc: ValidRequest<PanggilanRpc>) -> Response {
    let request = rpc.request();
    let Some(token_mentah) = request.bearer_token().map(str::to_owned) else {
        return tak_sah("Token MCP tidak ada");
    };

    let mut aktor = match otentikasi(&token_mentah).await {
        Ok(a) => a,
        Err(pesan) => return tak_sah(pesan),
    };
    aktor.sentuh().await;

    let id = rpc.id.clone().unwrap_or(Value::Null);
    let params = rpc.params.clone().unwrap_or(json!({}));

    match rpc.method.as_str() {
        "initialize" => rpc_ok(
            &id,
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "wabotlearning", "version": env!("CARGO_PKG_VERSION") },
            }),
        ),
        "notifications/initialized" => StatusCode::ACCEPTED.into_response(),
        "ping" => rpc_ok(&id, json!({})),
        "tools/list" => rpc_ok(&id, json!({ "tools": mcp::alat_json() })),
        "tools/call" => {
            let nama = params["name"].as_str().unwrap_or("");
            let arg = params.get("arguments").cloned().unwrap_or(json!({}));
            let Some(alat) = mcp::daftar_alat().into_iter().find(|a| a.nama == nama) else {
                catat_jejak(&aktor, nama, &arg, "gagal").await;
                return rpc_galat(&id, -32602, "Tool tidak dikenal");
            };
            // Tool pencabutan kredensial: penjagaan mcp:admin +
            // terlindungi + non-eskalasi diperiksa PALING AWAL (bahkan
            // sebelum tingkat), agar penolakannya spesifik.
            if TOOL_CABUT.contains(&nama) {
                if let Err(pesan) = periksa_cabut(&aktor, nama, &arg).await {
                    catat_jejak(&aktor, nama, &arg, "gagal").await;
                    crate::log_error::catat(
                        crate::log_error::PERINGATAN,
                        crate::log_error::MCP,
                        &format!("Pencabutan lewat MCP ditolak pada {nama}: {pesan}"),
                        Some(json!({ "tool": nama, "pemanggil": aktor.nama() })),
                        None,
                        None,
                    )
                    .await;
                    return rpc_galat(&id, -32001, &pesan);
                }
            }
            if !aktor.boleh(alat.tingkat) {
                catat_jejak(&aktor, nama, &arg, "gagal").await;
                crate::log_error::catat(
                    crate::log_error::PERINGATAN,
                    crate::log_error::MCP,
                    &format!("Tool {nama} ditolak: {}", aktor.pesan_tolak(alat.tingkat)),
                    Some(json!({ "tool": nama, "pemanggil": aktor.nama() })),
                    None,
                    None,
                )
                .await;
                return rpc_galat(&id, -32001, &aktor.pesan_tolak(alat.tingkat));
            }
            // Semua tool ubah/hapus wajib `alasan` — tercatat di jejak audit.
            if alat.ubah() {
                let alasan = arg.get("alasan").and_then(Value::as_str).unwrap_or("");
                if alasan.trim().is_empty() {
                    catat_jejak(&aktor, nama, &arg, "gagal").await;
                    return rpc_galat(&id, -32602, "Argumen alasan wajib diisi untuk tool ini");
                }
                if !alasan_sah(alasan) {
                    catat_jejak(&aktor, nama, &arg, "gagal").await;
                    return rpc_galat(
                        &id,
                        -32602,
                        "Argumen alasan tidak sah: tulis alasan yang jelas (bukan placeholder seperti \"test\" atau \"coba\")",
                    );
                }
            }
            match (alat.panggil)(arg.clone()).await {
                Ok(hasil) => {
                    catat_jejak(&aktor, nama, &arg, "ok").await;
                    // Pencabutan yang berhasil selalu terlihat pemilik:
                    // selain jejak, tulis peringatan di Log Error.
                    if TOOL_CABUT.contains(&nama) {
                        crate::log_error::catat(
                            crate::log_error::PERINGATAN,
                            crate::log_error::MCP,
                            &format!("Kredensial dicabut lewat MCP oleh {}", aktor.nama()),
                            Some(json!({ "tool": nama, "pemanggil": aktor.nama(), "argumen": arg })),
                            None,
                            None,
                        )
                        .await;
                    }
                    rpc_ok(
                        &id,
                        json!({
                            "content": [{ "type": "text", "text": hasil.to_string() }],
                            "isError": false,
                        }),
                    )
                }
                Err(e) => {
                    catat_jejak(&aktor, nama, &arg, "gagal").await;
                    crate::log_error::catat(
                        crate::log_error::ERROR,
                        crate::log_error::MCP,
                        &format!("Tool {nama} gagal: {e}"),
                        Some(json!({ "tool": nama, "pemanggil": aktor.nama() })),
                        None,
                        None,
                    )
                    .await;
                    rpc_galat(&id, -32603, &format!("Tool gagal: {e}"))
                }
            }
        }
        _ => rpc_galat(&id, -32601, "Metode tidak dikenal"),
    }
}
