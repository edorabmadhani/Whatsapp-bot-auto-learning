//! Tool MCP baca log error terpusat: `log_error_daftar` +
//! `log_error_ambil` (cakupan mcp:baca). Jejak panggilan dicatat
//! handler MCP seperti tool lain.

use serde_json::{Value, json};

use crate::models::LogError;

fn galat(pesan: &str) -> laravel::Error {
    laravel::Error::msg(pesan.to_owned())
}

fn arg_str<'a>(arg: &'a Value, kunci: &str) -> Option<&'a str> {
    arg.get(kunci)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn ringkas(l: &LogError) -> Value {
    json!({
        "id": l.id,
        "dibuat_pada": l.dibuat_pada.as_second(),
        "level": l.level,
        "sumber": l.sumber,
        "pesan": l.pesan,
        "usaha_id": l.usaha_id,
        "nomor_id": l.nomor_id,
        "sudah_dibaca": l.sudah_dibaca,
    })
}

pub async fn log_error_daftar(arg: Value) -> laravel::Result<Value> {
    let batas = arg.get("batas").and_then(Value::as_u64).unwrap_or(20).clamp(1, 100);
    let mut q = LogError::query();
    if let Some(l) = arg_str(&arg, "level") {
        q = q.filter(LogError::level.eq(l.to_owned()));
    }
    if let Some(s) = arg_str(&arg, "sumber") {
        q = q.filter(LogError::sumber.eq(s.to_owned()));
    }
    if arg.get("hanya_belum_dibaca").and_then(Value::as_bool) == Some(true) {
        q = q.filter(LogError::sudah_dibaca.eq(false));
    }
    let total = q.count().await?;
    let rows = q.order_by(LogError::id.desc()).limit(batas).get().await?;
    Ok(json!({
        "total": total,
        "log": rows.iter().map(ringkas).collect::<Vec<_>>(),
    }))
}

pub async fn log_error_ambil(arg: Value) -> laravel::Result<Value> {
    let id = arg
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| galat("argumen id wajib berupa angka"))?;
    let l = LogError::find(id)
        .await?
        .ok_or_else(|| galat("log error tidak ditemukan"))?;
    let mut hasil = ringkas(&l);
    hasil["konteks"] = l
        .konteks
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null);
    Ok(hasil)
}
