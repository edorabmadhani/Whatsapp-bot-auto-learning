use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::http::balasan;
use crate::jalur::PesanMasuk;
use crate::models::{KoneksiKirim, Nomor};

/// Perbandingan constant-time: kedua sisi di-hash dulu (panjang disamarkan),
/// lalu byte digest dibandingkan tanpa early-exit.
fn secret_sama(a: &str, b: &str) -> bool {
    let da = Sha256::digest(a.as_bytes());
    let db = Sha256::digest(b.as_bytes());
    let mut beda: u8 = 0;
    for i in 0..da.len() {
        beda |= da[i] ^ db[i];
    }
    beda == 0
}

fn teks_dari<'a>(v: &'a Value, kunci: &[&str]) -> Option<&'a str> {
    kunci.iter().find_map(|k| v.get(*k).and_then(Value::as_str)).filter(|s| !s.is_empty())
}

fn angka_dari(v: &Value, kunci: &[&str]) -> Option<i64> {
    kunci.iter().find_map(|k| {
        let nilai = v.get(*k)?;
        nilai.as_i64().or_else(|| nilai.as_str().and_then(|s| s.parse().ok()))
    })
}

/// Satu koneksi bisa membawa beberapa nomor: cari lewat baris nomor official
/// tujuan dulu, lalu nomor utama koneksi (koneksi lama tanpa baris nomor).
async fn koneksi_tujuan(nomor_tujuan: &str) -> laravel::Result<Option<KoneksiKirim>> {
    if let Some(kid) = Nomor::cari(nomor_tujuan, "official").await?.and_then(|n| n.koneksi_kirim_id) {
        if let Some(k) = KoneksiKirim::find(kid).await? {
            return Ok(Some(k));
        }
    }
    KoneksiKirim::first_where(KoneksiKirim::nomor.eq(nomor_tujuan)).await
}

/// POST /webhook/kirim — tanpa sesi. Secret diverifikasi per koneksi.
pub async fn tangani(request: Request) -> Response {
    let body: Value = match request.json() {
        Ok(v) => v,
        Err(_) => return balasan::galat(422, "Payload webhook tidak bisa dibaca"),
    };

    let nomor_tujuan = teks_dari(&body, &["nomor", "to", "phone_number", "recipient", "nomor_tujuan"])
        .map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>());
    let Some(nomor_tujuan) = nomor_tujuan.filter(|s| !s.is_empty()) else {
        return balasan::galat(422, "Payload webhook tidak memuat nomor tujuan");
    };

    let koneksi = match koneksi_tujuan(&nomor_tujuan).await {
        Ok(Some(k)) => k,
        Ok(None) => return balasan::galat(404, "Tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Webhook tidak bisa diproses"),
    };

    // Batas per nomor: menahan tebak-secret dan banjir webhook palsu.
    if !crate::batas::izinkan(&format!("webhook:{}", koneksi.id), 1200, std::time::Duration::from_secs(60)) {
        return balasan::galat(429, "Terlalu banyak permintaan");
    }

    let secret_header = request.header("x-webhook-secret").map(str::to_owned);
    let secret_body = teks_dari(&body, &["secret", "webhook_secret"]).map(str::to_owned);
    let secret = secret_header.or(secret_body);
    let benar: &str = &koneksi.webhook_secret;
    match secret {
        Some(s) if secret_sama(&s, benar) => {}
        _ => return balasan::galat(401, "Secret webhook tidak valid"),
    }

    let msg = body.get("pesan").or_else(|| body.get("message")).cloned().unwrap_or_else(|| body.clone());

    let Some(pengirim) = teks_dari(&msg, &["from", "wa_id", "pengirim", "sender"])
        .map(|s| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
        .filter(|s| !s.is_empty())
    else {
        return balasan::galat(422, "Payload webhook tidak memuat pengirim");
    };

    let teks = msg
        .get("text")
        .and_then(|t| t.get("body"))
        .and_then(Value::as_str)
        .or_else(|| msg.get("text").and_then(Value::as_str))
        .or_else(|| teks_dari(&msg, &["body", "caption", "isi"]))
        .map(str::to_owned);

    let media = ["image", "document", "audio", "video", "sticker"]
        .iter()
        .find_map(|k| msg.get(*k).map(|v| json!({ *k: v })));

    if teks.is_none() && media.is_none() {
        return balasan::galat(422, "Payload webhook tidak memuat isi pesan");
    }

    let waktu = angka_dari(&msg, &["timestamp", "waktu", "created_at"]).unwrap_or_else(|| laravel::now().timestamp().as_second());
    let id_eksternal = teks_dari(&msg, &["id", "message_id", "wamid"]).map(str::to_owned);
    let nama = teks_dari(&msg, &["nama", "name", "profile_name"]).map(str::to_owned);

    let nomor = match Nomor::sinkron_koneksi(&koneksi).await {
        Ok(semua) => match semua.iter().position(|n| n.nomor == nomor_tujuan) {
            Some(i) => semua.into_iter().nth(i),
            None => semua.into_iter().next(),
        },
        Err(_) => None,
    };
    let Some(nomor) = nomor else {
        return balasan::galat(500, "Webhook tidak bisa diproses");
    };

    let masuk = PesanMasuk {
        nomor_id: nomor.id,
        pengirim,
        grup: false,
        grup_id: None,
        teks,
        media,
        waktu,
    };

    match crate::percakapan::proses_masuk_baru(&nomor, &masuk, id_eksternal.as_deref(), nama.as_deref()).await {
        Ok(baru) => balasan::ok(json!({ "diterima": true, "baru": baru })).into_response(),
        Err(_) => balasan::galat(500, "Pesan masuk tidak bisa disimpan"),
    }
}
