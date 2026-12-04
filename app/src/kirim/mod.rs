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

impl KlienKirim {
    async fn post_pesan(&self, body: serde_json::Value, idempotensi: &str) -> Result<String, GalatKirim> {
        let response = client::post(format!("{}/messages", self.base))
            .token(&self.api_key)
            .accept_json()
            .header("Idempotency-Key", idempotensi)
            .json(body)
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
        let id = body["data"]["id"]
            .as_str()
            .or_else(|| body["data"]["messages"][0]["id"].as_str())
            .or_else(|| body["data"]["message_id"].as_str())
            .unwrap_or_default()
            .to_owned();
        Ok(id)
    }

    /// Kirim pesan teks. Tanpa retry otomatis (PRD §7); Idempotency-Key wajib.
    pub async fn kirim_pesan(&self, tujuan: &str, isi: &str, idempotensi: &str) -> Result<String, GalatKirim> {
        self.post_pesan(
            serde_json::json!({ "to": tujuan, "type": "text", "text": { "body": isi } }),
            idempotensi,
        )
        .await
    }

    /// Kirim pesan template (jalan di luar jendela 24 jam).
    pub async fn kirim_template(
        &self,
        tujuan: &str,
        nama: &str,
        bahasa: &str,
        parameter: &[String],
        idempotensi: &str,
    ) -> Result<String, GalatKirim> {
        let mut template = serde_json::json!({
            "name": nama,
            "language": { "code": bahasa },
        });
        if !parameter.is_empty() {
            let params: Vec<serde_json::Value> = parameter
                .iter()
                .map(|p| serde_json::json!({ "type": "text", "text": p }))
                .collect();
            template["components"] = serde_json::json!([{ "type": "body", "parameters": params }]);
        }
        self.post_pesan(
            serde_json::json!({ "to": tujuan, "type": "template", "template": template }),
            idempotensi,
        )
        .await
    }

    /// Daftar percakapan mentah dari Kirim (cadangan webhook, PRD §7).
    /// Normalisasi bentuk ada di lapisan percakapan, bukan di klien.
    pub async fn daftar_percakapan(&self) -> Result<Vec<serde_json::Value>, GalatKirim> {
        let response = client::get(format!("{}/conversations", self.base))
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
        let daftar = body["data"]
            .as_array()
            .cloned()
            .or_else(|| body["data"]["conversations"].as_array().cloned())
            .unwrap_or_default();
        Ok(daftar)
    }
}
