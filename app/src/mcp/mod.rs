pub mod alat;

use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

pub type HasilAlat = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send>>;

pub struct AlatDef {
    pub nama: &'static str,
    pub deskripsi: &'static str,
    pub ubah: bool,
    pub panggil: fn(Value) -> HasilAlat,
}

fn ringkasan_def() -> AlatDef {
    AlatDef {
        nama: "ringkasan",
        deskripsi: "Ringkasan ULTIWA: mode jalur, mode usaha, nomor official tersamar, versi",
        ubah: false,
        panggil: |arg| Box::pin(alat::ringkasan::panggil(arg)),
    }
}

static TAMBAHAN: Mutex<Vec<AlatDef>> = Mutex::new(Vec::new());

pub fn daftar_alat() -> Vec<AlatDef> {
    let mut semua = vec![ringkasan_def()];
    if let Ok(ekstra) = TAMBAHAN.lock() {
        for a in ekstra.iter() {
            semua.push(AlatDef { nama: a.nama, deskripsi: a.deskripsi, ubah: a.ubah, panggil: a.panggil });
        }
    }
    semua
}

/// Dipakai test untuk mendaftarkan tool palsu.
pub fn daftar_alat_uji(alat: AlatDef) {
    if let Ok(mut ekstra) = TAMBAHAN.lock() {
        if !ekstra.iter().any(|a| a.nama == alat.nama) {
            ekstra.push(alat);
        }
    }
}

pub fn alat_json() -> Value {
    let daftar: Vec<Value> = daftar_alat()
        .iter()
        .map(|a| json!({
            "name": a.nama,
            "description": a.deskripsi,
            "inputSchema": { "type": "object", "properties": {} },
        }))
        .collect();
    json!(daftar)
}
