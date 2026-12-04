use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

/// Parameter daftar standar panel (PRD §9.4): halaman, per_halaman, cari, urut.
#[laravel::query]
pub struct ParamDaftar {
    pub halaman: Option<u64>,
    pub per_halaman: Option<u64>,
    pub cari: Option<String>,
    pub urut: Option<String>,
    /// Halaman kelola menyetel ini agar baris nonaktif ikut tampil (dan
    /// bisa diaktifkan lagi); pemilih di halaman lain hanya melihat aktif.
    pub termasuk_nonaktif: Option<bool>,
}

impl ParamDaftar {
    pub fn halaman(&self) -> u64 {
        self.halaman.unwrap_or(1).max(1)
    }
    pub fn per_halaman(&self) -> u64 {
        self.per_halaman.unwrap_or(20).clamp(1, 100)
    }
    pub fn offset(&self) -> u64 {
        (self.halaman() - 1) * self.per_halaman()
    }
}

pub fn bungkus<T: Serialize>(items: Vec<T>, total: u64, param: &ParamDaftar) -> Json<Value> {
    crate::http::balasan::ok(json!({
        "items": serde_json::to_value(items).unwrap_or(json!([])),
        "total": total,
        "halaman": param.halaman(),
        "per_halaman": param.per_halaman(),
    }))
}
