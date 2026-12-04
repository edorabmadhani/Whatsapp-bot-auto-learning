use laravel::http::StatusCode;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::mcp;
use crate::models::{TokenMcp, hash_token};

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
            let Some(alat) = mcp::daftar_alat().into_iter().find(|a| a.nama == nama) else {
                return rpc_galat(&id, -32602, "Tool tidak dikenal");
            };
            if alat.ubah && token.cakupan == "baca" {
                return rpc_galat(&id, -32001, "Token ini hanya boleh membaca");
            }
            let arg = params.get("arguments").cloned().unwrap_or(json!({}));
            match (alat.panggil)(arg).await {
                Ok(hasil) => rpc_ok(&id, json!({
                    "content": [{ "type": "text", "text": hasil.to_string() }],
                    "isError": false,
                })),
                Err(e) => rpc_galat(&id, -32603, &format!("Tool gagal: {e}")),
            }
        }
        _ => rpc_galat(&id, -32601, "Metode tidak dikenal"),
    }
}
