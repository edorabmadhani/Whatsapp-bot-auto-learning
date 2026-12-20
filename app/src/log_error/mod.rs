//! Pencatatan error terpusat (permintaan pemilik 2026-12-05).
//!
//! Satu pintu: [`catat`]. Semua titik tangkap (middleware API 5xx, job
//! gagal, panggilan AI, tool MCP, kirim WhatsApp) menulis baris `log_error`
//! lewat sini agar penyamaran rahasia dan format konteks konsisten.
//! Pencatatan TIDAK PERNAH melempar: kegagalan mencatat ditelan diam-diam
//! supaya log tidak pernah merusak request/job yang ia amati.

use laravel::model::create;
use serde_json::Value;

use crate::models::LogError;

pub const ERROR: &str = "error";
pub const PERINGATAN: &str = "peringatan";
pub const INFO: &str = "info";

pub const API: &str = "api";
pub const WORKER: &str = "worker";
pub const AI: &str = "ai";
pub const MCP: &str = "mcp";
pub const GATEWAY: &str = "gateway";
pub const PENGETAHUAN: &str = "pengetahuan";
pub const EKSTRAK: &str = "ekstrak";
pub const LATIHAN: &str = "latihan";
pub const WEBHOOK: &str = "webhook";
pub const SISTEM: &str = "sistem";

const BATAS_PESAN: usize = 2000;
const BATAS_KONTEKS: usize = 8000;

/// Kunci konteks yang nilainya dianggap rahasia (dicocokkan longgar,
/// case-insensitive, substring).
fn kunci_rahasia(kunci: &str) -> bool {
    let k = kunci.to_ascii_lowercase();
    [
        "token",
        "api_key",
        "apikey",
        "api-key",
        "secret",
        "authorization",
        "password",
        "sandi",
        "kredensial",
        "credential",
        "otp",
        "private_key",
        "bearer",
        "kunci_api",
    ]
    .iter()
    .any(|p| k.contains(p))
}

fn samarkan_nilai(v: &Value) -> Value {
    match v {
        Value::String(s) if s.chars().count() > 4 => {
            let last4: String = s.chars().rev().take(4).collect::<String>().chars().rev().collect();
            Value::String(format!("****{last4}"))
        }
        _ => Value::String("****".to_owned()),
    }
}

/// Samarkan nilai rahasia di konteks JSON secara rekursif. Kunci yang
/// cocok pola rahasia nilainya diganti `****` + 4 char terakhir (pola
/// `samarkan` yang sama dengan koneksi Kirim); struktur lain utuh.
pub fn samarkan_konteks(v: &Value) -> Value {
    match v {
        Value::Object(peta) => {
            let mut baru = serde_json::Map::with_capacity(peta.len());
            for (k, val) in peta {
                if kunci_rahasia(k) {
                    baru.insert(k.clone(), samarkan_nilai(val));
                } else {
                    baru.insert(k.clone(), samarkan_konteks(val));
                }
            }
            Value::Object(baru)
        }
        Value::Array(items) => Value::Array(items.iter().map(samarkan_konteks).collect()),
        lain => lain.clone(),
    }
}

fn potong(s: &str, batas: usize) -> String {
    if s.chars().count() <= batas {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(batas).collect();
        t.push('…');
        t
    }
}

fn konteks_json(konteks: Option<Value>) -> Option<String> {
    let v = konteks?;
    let aman = samarkan_konteks(&v);
    let teks = serde_json::to_string(&aman).ok()?;
    if teks.chars().count() <= BATAS_KONTEKS {
        Some(teks)
    } else {
        let pratinjau: String = teks.chars().take(1000).collect();
        Some(serde_json::json!({ "terpotong": true, "pratinjau": pratinjau }).to_string())
    }
}

/// Catat satu baris log error. Fire-and-forget secara semantik: hasil
/// insert diabaikan, fungsi ini tidak pernah mengembalikan error.
pub async fn catat(
    level: &str,
    sumber: &str,
    pesan: &str,
    konteks: Option<Value>,
    usaha_id: Option<u64>,
    nomor_id: Option<u64>,
) {
    let level = match level {
        ERROR | PERINGATAN | INFO => level,
        _ => ERROR,
    };
    let _ = create!(LogError {
        dibuat_pada: laravel::now(),
        level: level,
        sumber: sumber,
        pesan: potong(pesan, BATAS_PESAN).as_str(),
        konteks: konteks_json(konteks).as_deref(),
        usaha_id: usaha_id,
        nomor_id: nomor_id,
        sudah_dibaca: false,
    })
    .await;
}

/// Varian latar untuk titik panas (middleware): spawn tugas terpisah
/// supaya pencatatan tidak menahan respons. Memakai `laravel::task::spawn`
/// agar cakupan aplikasi (koneksi DB, `laravel::now()`) ikut terbawa —
/// `tokio::spawn` polos kehilangan cakupan itu dan pencatatan gagal diam-diam.
pub fn catat_latar(
    level: &str,
    sumber: &str,
    pesan: String,
    konteks: Option<Value>,
    usaha_id: Option<u64>,
    nomor_id: Option<u64>,
) {
    let level = level.to_owned();
    let sumber = sumber.to_owned();
    laravel::task::spawn(async move {
        catat(&level, &sumber, &pesan, konteks, usaha_id, nomor_id).await;
    });
}

/// Retensi: hapus baris berumur > 30 hari, lalu batasi total ke 10.000
/// baris terbaru. Mengembalikan (terhapus_kedaluwarsa, terhapus_kelebihan).
/// Dipanggil perintah terjadwal `log:pangkas`; aman dipanggil kapan pun.
pub async fn pangkas() -> (u64, u64) {
    let sekarang = laravel::now().timestamp().as_second();
    let batas =
        laravel::time::Timestamp::from_second(sekarang - 30 * 24 * 3600).unwrap_or_else(|_| laravel::now().into());

    let mut terhapus_lama = 0u64;
    if let Ok(lama) = LogError::query()
        .filter(LogError::dibuat_pada.lt(batas))
        .order_by(LogError::id.asc())
        .limit(5000)
        .get()
        .await
    {
        for baris in lama {
            if baris.delete().await.is_ok() {
                terhapus_lama += 1;
            }
        }
    }

    let mut terhapus_lebih = 0u64;
    if let Ok(total) = LogError::query().count().await {
        if total > 10_000 {
            let lebih = total - 10_000;
            if let Ok(terlama) = LogError::query().order_by(LogError::id.asc()).limit(lebih).get().await {
                for baris in terlama {
                    if baris.delete().await.is_ok() {
                        terhapus_lebih += 1;
                    }
                }
            }
        }
    }
    (terhapus_lama, terhapus_lebih)
}
