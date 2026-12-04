use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "koneksi_kirim")]
pub struct KoneksiKirim {
    pub id: u64,
    pub nomor: String,
    #[serde(skip)]
    pub api_key: Encrypted<String>,
    #[serde(skip)]
    pub webhook_secret: Encrypted<String>,
    pub cakupan: String,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl KoneksiKirim {
    pub fn cakupan_list(&self) -> Vec<String> {
        serde_json::from_str(&self.cakupan).unwrap_or_default()
    }
}

pub fn samarkan(kunci: &str) -> String {
    let last4: String = kunci.chars().rev().take(4).collect::<String>().chars().rev().collect();
    format!("****{last4}")
}
