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
use crate::models::{Grup, Nomor, PesanGrup};

/// Simpan satu pesan grup masuk bila grupnya terdaftar + direkam + aktif.
/// Mengembalikan true bila baris baru benar-benar tersimpan (dedupe
/// `id_eksternal` per grup: pengiriman ulang tidak menggandakan).
async fn simpan_pesan_grup(nomor: &Nomor, jid: &str, body: &Value) -> laravel::Result<bool> {
    if jid.is_empty() {
        return Ok(false);
    }
    let Some(mut grup) = Grup::query()
        .filter(Grup::nomor_id.eq(nomor.id) & Grup::jid.eq(jid.to_owned()))
        .first()
        .await?
    else {
        return Ok(false);
    };
    if !grup.direkam || !grup.aktif {
        return Ok(false);
    }
    // Segarkan nama grup dari payload bila berubah (best-effort).
    if let Some(nama) = teks_dari(body, &["nama_grup"]) {
        if grup.nama != nama {
            let nama = nama.to_owned();
            let _ = update!(grup { nama: nama.as_str() }).await;
        }
    }
    let Some(pengirim) = teks_dari(body, &["pengirim"]) else {
        return Ok(false);
    };
    let id_eksternal = teks_dari(body, &["id_eksternal"]).map(str::to_owned);
    if let Some(id_ext) = id_eksternal.as_deref() {
        let sudah = PesanGrup::query()
            .filter(PesanGrup::grup_id.eq(grup.id) & PesanGrup::id_eksternal.eq(id_ext.to_owned()))
            .first()
            .await?;
        if sudah.is_some() {
            return Ok(false);
        }
    }
    let waktu = body
        .get("waktu")
        .and_then(|w| w.as_i64())
        .unwrap_or_else(|| laravel::now().timestamp().as_second());
    laravel::model::create!(PesanGrup {
        grup_id: grup.id,
        pengirim: pengirim,
        nama_pengirim: teks_dari(body, &["nama_kontak"]),
        isi: teks_dari(body, &["teks"]),
        id_eksternal: id_eksternal.as_deref(),
        waktu: crate::models::percakapan::dari_epoch(waktu),
    })
    .await?;
    Ok(true)
}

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
    // Endpoint internal tidak boleh dijangkau dari internet: permintaan
    // yang melewati Cloudflare Tunnel/proxy membawa header ini, sedangkan
    // gateway memanggil langsung lewat loopback/jaringan compose.
    if request.header("cf-connecting-ip").is_some() || request.header("x-forwarded-for").is_some() {
        return Err(balasan::galat(404, "Tidak ditemukan"));
    }
    let seharusnya = KlienGateway::token_dari_env();
    if seharusnya.is_empty() {
        return Err(balasan::galat(503, "Token gateway belum diatur di server"));
    }
    match request.header("x-gateway-token") {
        Some(t) if token_sama(t, &seharusnya) => Ok(()),
        _ => {
            if !crate::batas::izinkan("gateway_gagal", 30, std::time::Duration::from_secs(60)) {
                return Err(balasan::galat(429, "Terlalu banyak percobaan"));
            }
            Err(balasan::galat(401, "Token gateway tidak valid"))
        }
    }
}

async fn cari_nomor(nomor: &str) -> Result<Nomor, Response> {
    // Gateway Baileys hanya mengenal baris unofficial — nomor yang sama
    // boleh juga punya baris official (Kirim), dan pesan/status gateway
    // tidak boleh pernah mendarat di baris itu.
    match Nomor::cari(nomor, "unofficial").await {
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
        // Rencana 6: simpan HANYA bila grup terdaftar untuk nomor ini DAN
        // pemilik menyalakan `direkam`. Selain itu akui (200) tapi buang —
        // perilaku seam Rencana 3 tidak berubah.
        let jid = teks_dari(&body, &["grup_id"]).unwrap_or("");
        return match simpan_pesan_grup(&nomor, jid, &body).await {
            Ok(disimpan) => balasan::ok(json!({ "diterima": true, "disimpan": disimpan })).into_response(),
            Err(_) => balasan::galat(500, "Pesan grup tidak bisa disimpan"),
        };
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
    match crate::percakapan::proses_masuk_baru(&nomor, &masuk, id_eksternal.as_deref(), nama.as_deref()).await {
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
    match update!(n {
        status: status_baru.as_str(),
        status_pada: Some(laravel::now())
    })
    .await
    {
        Ok(_) => balasan::ok(json!({ "diterima": true })).into_response(),
        Err(_) => balasan::galat(500, "Status nomor tidak bisa disimpan"),
    }
}
