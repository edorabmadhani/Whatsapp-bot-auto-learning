use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::config::services::Ultiwa;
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
            Aktor::OAuth { token, .. } => {
                crate::models::punya_cakupan(&token.cakupan, tingkat.cakupan_oauth())
            }
        }
    }

    fn pesan_tolak(&self, tingkat: Tingkat) -> String {
        match self {
            Aktor::Statis(_) => "Token ini hanya boleh membaca".to_owned(),
            Aktor::OAuth { .. } => format!(
                "Token OAuth tidak punya cakupan {}",
                tingkat.cakupan_oauth()
            ),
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

async fn otentikasi(mentah: &str) -> Option<Aktor> {
    if let Ok(Some(t)) = TokenMcp::first_where(TokenMcp::hash.eq(hash_token(mentah).as_str())).await {
        if t.dicabut_pada.is_none() {
            return Some(Aktor::Statis(t));
        }
        return None;
    }
    if let Ok(Some(t)) = OauthToken::dari_akses(mentah).await {
        if !t.berlaku() {
            return None;
        }
        if let Ok(Some(k)) = OauthKlien::find(t.klien_id).await {
            if k.dicabut_pada.is_none() {
                return Some(Aktor::OAuth { token: t, klien: k });
            }
        }
    }
    None
}

fn tak_sah(pesan: &str) -> Response {
    let dasar = laravel::config().section::<Ultiwa>().app_url.clone();
    let dasar = dasar.trim_end_matches('/');
    (
        StatusCode::UNAUTHORIZED,
        [(
            laravel::http::header::WWW_AUTHENTICATE,
            format!(
                "Bearer resource_metadata=\"{dasar}/.well-known/oauth-protected-resource\", scope=\"mcp:baca mcp:tulis mcp:hapus\""
            ),
        )],
        Json(json!({ "success": false, "data": null, "message": pesan })),
    )
        .into_response()
}

/// Ringkas argumen tool untuk jejak audit: nomor telepon disamarkan,
/// nilai rahasia (api_key/token/secret) disembunyikan, string panjang
/// dipotong, hasil dibatasi 300 karakter.
fn ringkas_argumen(arg: &Value) -> String {
    fn rahasia(kunci: &str) -> bool {
        let k = kunci.to_lowercase();
        k.contains("api_key")
            || k.contains("secret")
            || k.contains("password")
            || k.contains("sandi")
            || k == "token"
    }
    fn samarkan(v: &Value) -> Value {
        match v {
            Value::Object(peta) => Value::Object(
                peta.iter()
                    .map(|(k, x)| {
                        let nilai = if rahasia(k) && x.is_string() {
                            json!("****")
                        } else if matches!(k.as_str(), "kontak" | "nomor" | "tujuan" | "telepon")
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
    let teks = samarkan(arg).to_string();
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

pub async fn tangani(rpc: ValidRequest<PanggilanRpc>) -> Response {
    let request = rpc.request();
    let Some(token_mentah) = request.bearer_token().map(str::to_owned) else {
        return tak_sah("Token MCP tidak ada");
    };

    let Some(mut aktor) = otentikasi(&token_mentah).await else {
        return tak_sah("Token MCP tidak valid");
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
                "serverInfo": { "name": "ultiwa", "version": env!("CARGO_PKG_VERSION") },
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
            if alat.ubah()
                && arg
                    .get("alasan")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
            {
                catat_jejak(&aktor, nama, &arg, "gagal").await;
                return rpc_galat(&id, -32602, "Argumen alasan wajib diisi untuk tool ini");
            }
            match (alat.panggil)(arg.clone()).await {
                Ok(hasil) => {
                    catat_jejak(&aktor, nama, &arg, "ok").await;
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
