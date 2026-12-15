use laravel::crypt::Encrypted;
use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "koneksi_kirim")]
pub struct KoneksiKirim {
    pub id: u64,
    pub nomor: String,
    /// Tenant pemilik koneksi Kirim BYOK; NULL hanya data warisan
    /// sebelum tenant pertama ada.
    pub usaha_id: Option<u64>,
    #[serde(skip)]
    pub api_key: Encrypted<String>,
    #[serde(skip)]
    pub webhook_secret: Encrypted<String>,
    pub cakupan: String,
    /// JSON `[{"nomor", "phone_number_id"}]` dari `/me`; NULL = belum
    /// diketahui (koneksi sebelum migrasi 0039).
    pub daftar_nomor: Option<String>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl KoneksiKirim {
    pub fn cakupan_list(&self) -> Vec<String> {
        serde_json::from_str(&self.cakupan).unwrap_or_default()
    }

    /// Semua nomor official koneksi ini, nomor utama dulu. Daftar yang
    /// belum diketahui jatuh ke nomor utama saja.
    pub fn nomor_list(&self) -> Vec<String> {
        let mut daftar = vec![self.nomor.clone()];
        let tersimpan: Vec<serde_json::Value> = self
            .daftar_nomor
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        for v in tersimpan {
            if let Some(n) = v["nomor"].as_str().filter(|n| !n.is_empty()) {
                if !daftar.iter().any(|d| d == n) {
                    daftar.push(n.to_owned());
                }
            }
        }
        daftar
    }

    fn daftar_tersimpan(&self) -> Vec<serde_json::Value> {
        self.daftar_nomor
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default()
    }

    /// phone_number_id Kirim untuk satu nomor koneksi ini (dipakai sebagai
    /// `from` saat mengirim). None = belum diketahui → nomor bawaan Kirim.
    pub fn phone_number_id_untuk(&self, nomor: &str) -> Option<String> {
        self.daftar_tersimpan()
            .iter()
            .find(|v| v["nomor"].as_str() == Some(nomor))
            .and_then(|v| v["phone_number_id"].as_str().map(str::to_owned))
            .filter(|s| !s.is_empty())
    }

    /// Kebalikan `phone_number_id_untuk`: nomor milik phone_number_id ini.
    pub fn nomor_untuk_phone_number_id(&self, pnid: &str) -> Option<String> {
        self.daftar_tersimpan()
            .iter()
            .find(|v| v["phone_number_id"].as_str() == Some(pnid))
            .and_then(|v| v["nomor"].as_str().map(str::to_owned))
    }
}

pub fn samarkan(kunci: &str) -> String {
    let last4: String = kunci.chars().rev().take(4).collect::<String>().chars().rev().collect();
    format!("****{last4}")
}
