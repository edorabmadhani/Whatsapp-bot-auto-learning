use laravel::http::client::{self, Backoff, Error};
use laravel::time::ToSpan;

const BATAS_PESAN_UPSTREAM: usize = 160;

fn boleh_diulang(galat: &Error) -> bool {
    matches!(galat, Error::Connection(_)) && !galat.is_timeout()
}

/// Ringkasan `message` dari body galat Kirim yang aman ditampilkan ke pemilik:
/// satu baris, dipotong, dan tanpa API key.
fn pesan_upstream(body: &str, api_key: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let mentah = json["message"]
        .as_str()
        .or_else(|| json["error"]["message"].as_str())
        .or_else(|| json["error"].as_str())?;
    let mut pesan: String = mentah
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !api_key.is_empty() {
        pesan = pesan.replace(api_key, "****");
    }
    if pesan.is_empty() {
        return None;
    }
    if pesan.chars().count() > BATAS_PESAN_UPSTREAM {
        pesan = pesan.chars().take(BATAS_PESAN_UPSTREAM).collect::<String>() + "…";
    }
    Some(pesan)
}

#[derive(Debug)]
pub enum GalatKirim {
    KeyDitolak,
    TakTerjangkau,
    Lain(String),
}

pub struct NomorKirim {
    pub nomor: String,
    pub phone_number_id: Option<String>,
}

pub struct ProfilKirim {
    /// Nomor utama: `data.phone`, atau `data.phones[0]` bila tidak ada.
    pub nomor: String,
    /// Semua nomor key ini (utama lebih dulu), digit saja, tanpa duplikat.
    pub daftar: Vec<NomorKirim>,
    pub cakupan: Vec<String>,
}

impl ProfilKirim {
    pub fn daftar_json(&self) -> String {
        let arr: Vec<serde_json::Value> = self
            .daftar
            .iter()
            .map(|n| serde_json::json!({ "nomor": n.nomor, "phone_number_id": n.phone_number_id }))
            .collect();
        serde_json::Value::Array(arr).to_string()
    }
}

fn nomor_dari(v: &serde_json::Value) -> Option<NomorKirim> {
    let nomor: String = v["display_phone_number"]
        .as_str()?
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if nomor.is_empty() {
        return None;
    }
    let phone_number_id = v["phone_number_id"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| v["phone_number_id"].as_u64().map(|i| i.to_string()));
    Some(NomorKirim { nomor, phone_number_id })
}

/// Urutan dipertahankan, utama di depan; nomor ganda dibuang.
fn daftar_nomor(data: &serde_json::Value) -> Vec<NomorKirim> {
    let mut daftar: Vec<NomorKirim> = Vec::new();
    let utama = nomor_dari(&data["phone"]);
    let lain = data["phones"].as_array().into_iter().flatten().filter_map(nomor_dari);
    for n in utama.into_iter().chain(lain) {
        if !daftar.iter().any(|d| d.nomor == n.nomor) {
            daftar.push(n);
        }
    }
    daftar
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

    /// GET /me idempoten, jadi gangguan transport sesaat dicoba ulang. Status HTTP
    /// tidak pernah diulang, begitu pula timeout (agar latensi tetap ~20 detik).
    pub async fn saya(&self) -> Result<ProfilKirim, GalatKirim> {
        let hasil = client::get(format!("{}/me", self.base))
            .token(&self.api_key)
            .accept_json()
            .timeout(20.seconds())
            .retry(3, Backoff::exponential(300.milliseconds()))
            .retry_when(|galat, _| boleh_diulang(galat))
            .await;
        let response = match hasil {
            Ok(r) => r,
            Err(Error::Status(r)) => *r,
            Err(_) => return Err(GalatKirim::TakTerjangkau),
        };

        let status = response.status().as_u16();
        if status == 401 || status == 403 {
            return Err(GalatKirim::KeyDitolak);
        }
        if !(200..300).contains(&status) {
            let pesan = match pesan_upstream(&response.text(), &self.api_key) {
                Some(m) => format!("Kirim membalas status {status}: {m}"),
                None => format!("Kirim membalas status {status}"),
            };
            return Err(GalatKirim::Lain(pesan));
        }

        let body: serde_json::Value = response
            .json()
            .map_err(|_| GalatKirim::Lain("Balasan Kirim tidak bisa dibaca".into()))?;

        let daftar = daftar_nomor(&body["data"]);
        let Some(nomor) = daftar.first().map(|n| n.nomor.clone()) else {
            return Err(GalatKirim::Lain("Balasan Kirim tidak memuat nomor telepon".into()));
        };

        let cakupan = body["data"]["scopes"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();

        Ok(ProfilKirim { nomor, daftar, cakupan })
    }
}

impl KlienKirim {
    async fn post_pesan(
        &self,
        mut body: serde_json::Value,
        dari: Option<&str>,
        idempotensi: &str,
    ) -> Result<String, GalatKirim> {
        if let Some(pnid) = dari {
            body["from"] = serde_json::Value::from(pnid);
        }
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
    /// `dari` = phone_number_id pengirim; kosong = nomor bawaan workspace.
    pub async fn kirim_pesan(
        &self,
        tujuan: &str,
        isi: &str,
        dari: Option<&str>,
        idempotensi: &str,
    ) -> Result<String, GalatKirim> {
        self.post_pesan(
            serde_json::json!({ "to": tujuan, "type": "text", "text": { "body": isi } }),
            dari,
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
        dari: Option<&str>,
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
            dari,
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

/// HMAC-SHA256 (RFC 2104) dalam hex. Ditulis di atas `sha2` 0.10 karena
/// crate `hmac` yang cocok dengan versi digest itu tidak ada di dependensi.
pub fn hmac_sha256_hex(kunci: &[u8], data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    const BLOK: usize = 64;
    let mut k = [0u8; BLOK];
    if kunci.len() > BLOK {
        k[..32].copy_from_slice(&Sha256::digest(kunci));
    } else {
        k[..kunci.len()].copy_from_slice(kunci);
    }
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let dalam = Sha256::new().chain_update(&ipad).chain_update(data).finalize();
    let luar = Sha256::new().chain_update(&opad).chain_update(dalam).finalize();
    hex::encode(luar)
}

/// Nilai header `X-Kirim-Signature` untuk satu kiriman webhook:
/// `sha256=` + HMAC-SHA256 hex dari `"<X-Kirim-Timestamp>.<badan mentah>"`.
pub fn tanda_tangan_webhook(rahasia: &str, stempel: &str, badan: &[u8]) -> String {
    let mut data = Vec::with_capacity(stempel.len() + 1 + badan.len());
    data.extend_from_slice(stempel.as_bytes());
    data.push(b'.');
    data.extend_from_slice(badan);
    format!("sha256={}", hmac_sha256_hex(rahasia.as_bytes(), &data))
}
