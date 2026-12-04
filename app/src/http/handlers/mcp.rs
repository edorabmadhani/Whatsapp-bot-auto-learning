use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::mcp;
use crate::mcp::alat::ringkasan::samarkan_nomor;
use crate::models::{JejakMcp, TokenMcp, hash_token};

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


/// Ringkas argumen tool untuk jejak audit: nomor telepon disamarkan,
/// string panjang dipotong, hasil dibatasi 300 karakter.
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
                    json!(format!("{}...", &teks[..teks.char_indices().take_while(|(i, _)| *i < 120).last().map(|(i, _)| i).unwrap_or(0)]))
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

async fn catat_jejak(token: &TokenMcp, tool: &str, arg: &Value, hasil: &str) {
    let _ = create!(JejakMcp {
        token_mcp_id: token.id,
        nama_token: token.nama.as_str(),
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
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "success": false, "data": null, "message": "Token MCP tidak ada" })),
        )
            .into_response();
    };

    let token = match TokenMcp::first_where(TokenMcp::hash.eq(hash_token(&token_mentah).as_str())).await {
        Ok(Some(t)) if t.dicabut_pada.is_none() => t,
        _ => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "success": false, "data": null, "message": "Token MCP tidak valid" })),
            )
                .into_response()
        }
    };

    let mut token = token;
    let _ = update!(token { terakhir_dipakai_pada: laravel::now() }).await;

    let id = rpc.id.clone().unwrap_or(Value::Null);
    let params = rpc.params.clone().unwrap_or(json!({}));

    match rpc.method.as_str() {
        "initialize" => rpc_ok(&id, json!({
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "ultiwa", "version": env!("CARGO_PKG_VERSION") },
        })),
        "notifications/initialized" => StatusCode::ACCEPTED.into_response(),
        "ping" => rpc_ok(&id, json!({})),
        "tools/list" => rpc_ok(&id, json!({ "tools": mcp::alat_json() })),
        "tools/call" => {
            let nama = params["name"].as_str().unwrap_or("");
            let arg = params.get("arguments").cloned().unwrap_or(json!({}));
            let Some(alat) = mcp::daftar_alat().into_iter().find(|a| a.nama == nama) else {
                catat_jejak(&token, nama, &arg, "gagal").await;
                return rpc_galat(&id, -32602, "Tool tidak dikenal");
            };
            if alat.ubah && token.cakupan == "baca" {
                catat_jejak(&token, nama, &arg, "gagal").await;
                return rpc_galat(&id, -32001, "Token ini hanya boleh membaca");
            }
            // PRD §9.5: tool yang mengirim pesan / memposting ke grup wajib alasan.
            if matches!(nama, "kirim_balasan" | "setujui_report")
                && arg.get("alasan").and_then(Value::as_str).map(str::trim).unwrap_or("").is_empty()
            {
                catat_jejak(&token, nama, &arg, "gagal").await;
                return rpc_galat(&id, -32602, "Argumen alasan wajib diisi untuk tool ini");
            }
            match (alat.panggil)(arg.clone()).await {
                Ok(hasil) => {
                    catat_jejak(&token, nama, &arg, "ok").await;
                    rpc_ok(&id, json!({
                        "content": [{ "type": "text", "text": hasil.to_string() }],
                        "isError": false,
                    }))
                }
                Err(e) => {
                    catat_jejak(&token, nama, &arg, "gagal").await;
                    rpc_galat(&id, -32603, &format!("Tool gagal: {e}"))
                }
            }
        }
        _ => rpc_galat(&id, -32601, "Metode tidak dikenal"),
    }
}
