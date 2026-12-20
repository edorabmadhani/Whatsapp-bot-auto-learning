use serde_json::{Value, json};

use crate::models::{KoneksiKirim, Pengaturan};

pub fn samarkan_nomor(nomor: &str) -> String {
    if nomor.len() > 8 {
        format!("{}****{}", &nomor[..5], &nomor[nomor.len() - 3..])
    } else {
        "****".to_owned()
    }
}

pub async fn panggil(_arg: Value) -> laravel::Result<Value> {
    let setelan = Pengaturan::ambil().await?;
    let koneksi = KoneksiKirim::query().get().await?;
    let nomor_official: Vec<String> =
        koneksi.iter().map(|k| samarkan_nomor(&k.nomor)).collect();

    // Payload lengkap Plan 7: layanan yang sama dengan GET /api/ringkasan,
    // dengan nomor-nomor disamarkan untuk konsumsi MCP.
    let mut hasil = crate::ringkasan::hitung(None).await?;
    if let Some(daftar) = hasil["nomor"].as_array_mut() {
        for n in daftar.iter_mut() {
            if let Some(v) = n["nomor"].as_str().map(samarkan_nomor) {
                n["nomor"] = json!(v);
            }
        }
    }
    hasil["mode_jalur"] = json!(setelan.mode_jalur.as_str());
    hasil["mode_usaha"] = json!(setelan.mode_usaha.as_str());
    hasil["nomor_official"] = json!(nomor_official);
    hasil["versi"] = json!(env!("CARGO_PKG_VERSION"));
    Ok(hasil)
}
