use laravel::http::client;
use laravel::time::ToSpan;

#[derive(Debug)]
pub enum GalatKirim {
    KeyDitolak,
    TakTerjangkau,
    Lain(String),
}

pub struct ProfilKirim {
    pub nomor: String,
    pub cakupan: Vec<String>,
}

pub struct KlienKirim {
    api_key: String,
    base: String,
}

impl KlienKirim {
    pub fn baru(api_key: &str) -> Self {
        let base = laravel::config()
            .section::<crate::config::services::Ultiwa>()
            .kirim_api_url
            .trim_end_matches('/')
            .to_owned();
        Self { api_key: api_key.to_owned(), base }
    }

    pub async fn saya(&self) -> Result<ProfilKirim, GalatKirim> {
        let response = client::get(format!("{}/me", self.base))
            .token(&self.api_key)
            .accept_json()
            .timeout(20.seconds())
            .await
            .map_err(|_| GalatKirim::TakTerjangkau)?;

        let status = response.status().as_u16();
        if status == 401 || status == 403 {
            return Err(GalatKirim::KeyDitolak);
        }
        if !(200..300).contains(&status) {
            return Err(GalatKirim::Lain(format!("Kirim membalas status {status}")));
        }

        let body: serde_json::Value = response
            .json()
            .map_err(|_| GalatKirim::Lain("Balasan Kirim tidak bisa dibaca".into()))?;

        let mentah = body["data"]["phone"]["display_phone_number"]
            .as_str()
            .ok_or_else(|| GalatKirim::Lain("Balasan Kirim tidak memuat nomor telepon".into()))?;
        let nomor: String = mentah.chars().filter(|c| c.is_ascii_digit()).collect();
        if nomor.is_empty() {
            return Err(GalatKirim::Lain("Nomor dari Kirim kosong".into()));
        }

        let cakupan = body["data"]["scopes"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();

        Ok(ProfilKirim { nomor, cakupan })
    }
}
