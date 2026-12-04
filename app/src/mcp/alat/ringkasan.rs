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
    let nomor: Vec<String> = koneksi.iter().map(|k| samarkan_nomor(&k.nomor)).collect();

    Ok(json!({
        "mode_jalur": setelan.mode_jalur.as_str(),
        "mode_usaha": setelan.mode_usaha.as_str(),
        "nomor_official": nomor,
        "versi": env!("CARGO_PKG_VERSION"),
    }))
}
