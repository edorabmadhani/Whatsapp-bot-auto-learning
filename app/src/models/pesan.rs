use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "pesan")]
pub struct Pesan {
    pub id: u64,
    pub percakapan_id: u64,
    pub arah: String,
    pub isi: Option<String>,
    pub media: Option<String>,
    pub id_eksternal: Option<String>,
    pub waktu: Timestamp,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Pesan {
    pub fn media_json(&self) -> Option<serde_json::Value> {
        self.media.as_deref().and_then(|m| serde_json::from_str(m).ok())
    }
}
