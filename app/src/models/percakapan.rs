use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "percakapan")]
pub struct Percakapan {
    pub id: u64,
    pub nomor_id: u64,
    pub usaha_id: Option<u64>,
    pub kontak: String,
    pub nama_kontak: Option<String>,
    pub terakhir_masuk_pada: Option<Timestamp>,
    pub terakhir_pesan_pada: Option<Timestamp>,
    pub jendela_kedaluwarsa_pada: Option<Timestamp>,
    #[default]
    pub status_bot: String,
    pub terakhir_dibalas_pada: Option<Timestamp>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Percakapan {
    pub fn jendela_terbuka(&self) -> bool {
        match self.jendela_kedaluwarsa_pada {
            Some(k) => epoch(&k) > laravel::now().timestamp().as_second(),
            None => false,
        }
    }
}

/// Epoch detik dari Timestamp framework.
pub fn epoch(ts: &Timestamp) -> i64 {
    ts.as_second()
}

/// Timestamp framework dari epoch detik.
pub fn dari_epoch(det: i64) -> Timestamp {
    Timestamp::from_second(det).unwrap_or_else(|_| laravel::now().into())
}
