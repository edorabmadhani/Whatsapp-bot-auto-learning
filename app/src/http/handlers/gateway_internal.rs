//! Endpoint internal gateway → panel. Bukan API publik: tanpa sesi, dijaga
//! token bersama `GATEWAY_TOKEN` (header `x-gateway-token`, constant-time).
//! Gateway hanya memanggil ini lewat 127.0.0.1 (PRD §7).

use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::gateway::KlienGateway;
use crate::http::balasan;
use crate::jalur::PesanMasuk;
use crate::models::Nomor;

/// Perbandingan constant-time lewat hash kedua sisi (pola webhook Kirim).
fn token_sama(a: &str, b: &str) -> bool {
    let da = Sha256::digest(a.as_bytes());
    let db = Sha256::digest(b.as_bytes());
    let mut beda: u8 = 0;
    for i in 0..da.len() {
        beda |= da[i] ^ db[i];
    }
    beda == 0
}

fn cek_token(request: &Request) -> Result<(), Response> {
    let seharusnya = KlienGateway::token_dari_env();
    if seharusnya.is_empty() {
        return Err(balasan::galat(503, "Token gateway belum diatur di server"));
    }
    match request.header("x-gateway-token") {
        Some(t) if token_sama(t, &seharusnya) => Ok(()),
        _ => Err(balasan::galat(401, "Token gateway tidak valid")),
    }
}

async fn cari_nomor(nomor: &str) -> Result<Nomor, Response> {
    match Nomor::first_where(Nomor::nomor.eq(nomor)).await {
        Ok(Some(n)) => Ok(n),
        Ok(None) => Err(balasan::galat(404, "Tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Pesan gateway tidak bisa diproses")),
    }
}

fn teks_dari<'a>(v: &'a Value, kunci: &[&str]) -> Option<&'a str> {
    kunci
        .iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
}

/// POST /internal/gateway/pesan — pesan masuk dari gateway Baileys.
/// 1-on-1 disimpan lewat layanan percakapan yang sama dengan webhook Kirim.
/// Grup: seam Rencana 6 — disimpan HANYA bila grupnya terdaftar; tabel `grup`
/// belum ada di Rencana 3, jadi grup selalu diakui-dan-dibuang di sini.
pub async fn tangani_pesan(request: Request) -> Response {
    if let Err(r) = cek_token(&request) {
        return r;
    }
    let body: Value = match request.json() {
        Ok(v) => v,
        Err(_) => return balasan::galat(422, "Payload gateway tidak bisa dibaca"),
    };
    let Some(nomor_str) = teks_dari(&body, &["nomor"]) else {
        return balasan::galat(422, "Payload gateway tidak memuat nomor");
    };
    let nomor = match cari_nomor(nomor_str).await {
        Ok(n) => n,
        Err(r) => return r,
    };

    let grup = body.get("grup").and_then(Value::as_bool).unwrap_or(false);
    if grup {
        // Rencana 6 akan mengecek tabel grup di titik ini. Selama belum ada,
        // tidak ada grup yang terdaftar → akui (200) tapi jangan simpan.
        tracing::info!(
            grup_id = body.get("grup_id").and_then(|v| v.as_str()).unwrap_or(""),
            "pesan grup gateway diakui dan dibuang (grup belum terdaftar, seam rencana 6)"
        );
        return balasan::ok(json!({ "diterima": true, "disimpan": false, "alasan": "grup-belum-terdaftar" }))
            .into_response();
    }

    let Some(pengirim) = teks_dari(&body, &["pengirim"]) else {
        return balasan::galat(422, "Payload gateway tidak memuat pengirim");
    };
    let teks = teks_dari(&body, &["teks"]).map(str::to_owned);
    let media = body.get("media").filter(|m| !m.is_null()).cloned();
    if teks.is_none() && media.is_none() {
        return balasan::galat(422, "Payload gateway tidak memuat isi pesan");
    }
    let waktu = body
        .get("waktu")
        .and_then(|w| w.as_i64())
        .unwrap_or_else(|| laravel::now().timestamp().as_second());
    let id_eksternal = teks_dari(&body, &["id_eksternal"]).map(str::to_owned);
    let nama = teks_dari(&body, &["nama_kontak"]).map(str::to_owned);

    let masuk = PesanMasuk {
        nomor_id: nomor.id,
        pengirim: pengirim.to_owned(),
        grup: false,
        grup_id: None,
        teks,
        media,
        waktu,
    };
    match crate::percakapan::impor(&nomor, &masuk, id_eksternal.as_deref(), nama.as_deref()).await {
        Ok(baru) => balasan::ok(json!({ "diterima": true, "disimpan": baru })).into_response(),
        Err(_) => balasan::galat(500, "Pesan gateway tidak bisa disimpan"),
    }
}

/// POST /internal/gateway/status — laporan status nomor dari gateway.
pub async fn tangani_status(request: Request) -> Response {
    if let Err(r) = cek_token(&request) {
        return r;
    }
    let body: Value = match request.json() {
        Ok(v) => v,
        Err(_) => return balasan::galat(422, "Payload gateway tidak bisa dibaca"),
    };
    let (Some(nomor_str), Some(status)) = (teks_dari(&body, &["nomor"]), teks_dari(&body, &["status"])) else {
        return balasan::galat(422, "Payload status tidak lengkap");
    };
    let mut n = match cari_nomor(nomor_str).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    let status_baru = status.to_owned();
    match update!(n { status: status_baru.as_str(), status_pada: Some(laravel::now()) }).await {
        Ok(_) => balasan::ok(json!({ "diterima": true })).into_response(),
        Err(_) => balasan::galat(500, "Status nomor tidak bisa disimpan"),
    }
}
