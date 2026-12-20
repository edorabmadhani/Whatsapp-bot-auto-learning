//! Klien HTTP ke gateway unofficial WaBotLearning (Node + Baileys, 127.0.0.1:13716).
//! Semua panggilan membawa header `x-gateway-token` (token bersama dari env
//! deploy, tidak pernah masuk repo/log). POST tidak di-retry otomatis.

use laravel::http::client;
use laravel::time::ToSpan;

#[derive(Debug)]
pub enum GalatGateway {
    TakTerjangkau,
    Ditolak(String),
    Lain(String),
}

#[derive(Debug, Clone, Default)]
pub struct GrupGateway {
    pub jid: String,
    pub nama: Option<String>,
    pub peserta: u64,
}

#[derive(Debug, Clone, Default)]
pub struct StatusGateway {
    pub status: String,
    pub qr: Option<String>,
    pub pairing_code: Option<String>,
}

fn baca_status(v: &serde_json::Value) -> StatusGateway {
    StatusGateway {
        status: v["status"].as_str().unwrap_or_default().to_owned(),
        qr: v["qr"].as_str().map(str::to_owned),
        pairing_code: v["pairing_code"].as_str().map(str::to_owned),
    }
}

pub struct KlienGateway {
    base: String,
    token: String,
}

impl KlienGateway {
    pub fn baru() -> Self {
        let ikatan = laravel::config();
        let cfg = ikatan.section::<crate::config::services::Wabot>();
        Self {
            base: cfg.gateway_url.trim_end_matches('/').to_owned(),
            token: cfg.gateway_token.clone().unwrap_or_default(),
        }
    }

    /// Token bersama dari env (dipakai juga endpoint internal panel).
    pub fn token_dari_env() -> String {
        let ikatan = laravel::config();
        ikatan
            .section::<crate::config::services::Wabot>()
            .gateway_token
            .clone()
            .unwrap_or_default()
    }

    async fn tangani(
        &self,
        hasil: Result<laravel::http::client::Response, laravel::http::client::Error>,
    ) -> Result<serde_json::Value, GalatGateway> {
        let response = hasil.map_err(|_| GalatGateway::TakTerjangkau)?;
        let status = response.status().as_u16();
        let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
        if (200..300).contains(&status) {
            return Ok(body["data"].clone());
        }
        let pesan = body["message"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Gateway membalas status {status}"));
        if status == 422 || status == 404 || status == 409 {
            return Err(GalatGateway::Ditolak(pesan));
        }
        if status >= 500 {
            // Gateway sendiri rusak/down di balik proxy lokal: bagi pemanggil
            // ini sama dengan tidak terjangkau.
            return Err(GalatGateway::TakTerjangkau);
        }
        Err(GalatGateway::Lain(pesan))
    }

    /// Minta gateway memulai penautan nomor (QR / pairing).
    pub async fn mulai(&self, nomor: &str, pairing: bool) -> Result<StatusGateway, GalatGateway> {
        let data = self
            .tangani(
                client::post(format!("{}/nomor", self.base))
                    .header("x-gateway-token", &self.token)
                    .accept_json()
                    .json(serde_json::json!({ "nomor": nomor, "pairing": pairing }))
                    .timeout(20.seconds())
                    .await,
            )
            .await?;
        Ok(baca_status(&data))
    }

    /// Status satu nomor di gateway; `None` bila gateway tidak mengenalnya.
    pub async fn status(&self, nomor: &str) -> Result<Option<StatusGateway>, GalatGateway> {
        let hasil = client::get(format!("{}/nomor/{}/status", self.base, nomor))
            .header("x-gateway-token", &self.token)
            .accept_json()
            .timeout(20.seconds())
            .await;
        match hasil {
            Ok(r) if r.status().as_u16() == 404 => Ok(None),
            hasil => Ok(Some(baca_status(&self.tangani(hasil).await?))),
        }
    }

    /// Minta pairing code untuk nomor yang sedang ditautkan.
    pub async fn kode(&self, nomor: &str) -> Result<String, GalatGateway> {
        let data = self
            .tangani(
                client::post(format!("{}/nomor/{}/kode", self.base, nomor))
                    .header("x-gateway-token", &self.token)
                    .accept_json()
                    .json(serde_json::json!({}))
                    .timeout(20.seconds())
                    .await,
            )
            .await?;
        data["pairing_code"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| GalatGateway::Lain("Gateway tidak mengembalikan pairing code".into()))
    }

    /// Kirim teks 1-on-1 lewat nomor unofficial. Mengembalikan id pesan WA.
    pub async fn kirim(&self, nomor: &str, tujuan: &str, isi: &str, idempotensi: &str) -> Result<String, GalatGateway> {
        let data = self
            .tangani(
                client::post(format!("{}/nomor/{}/kirim", self.base, nomor))
                    .header("x-gateway-token", &self.token)
                    .accept_json()
                    .json(serde_json::json!({
                        "tujuan": tujuan,
                        "isi": isi,
                        "idempotency_key": idempotensi,
                    }))
                    .timeout(20.seconds())
                    .await,
            )
            .await?;
        Ok(data["id"].as_str().unwrap_or_default().to_owned())
    }

    /// Daftar grup yang diikuti nomor ini di gateway.
    pub async fn daftar_grup(&self, nomor: &str) -> Result<Vec<GrupGateway>, GalatGateway> {
        let data = self
            .tangani(
                client::get(format!("{}/nomor/{}/grup", self.base, nomor))
                    .header("x-gateway-token", &self.token)
                    .accept_json()
                    .timeout(20.seconds())
                    .await,
            )
            .await?;
        let daftar = data
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| {
                        Some(GrupGateway {
                            jid: g["jid"].as_str()?.to_owned(),
                            nama: g["nama"].as_str().map(str::to_owned),
                            peserta: g["peserta"].as_u64().unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(daftar)
    }

    /// Kirim teks ke grup (JID apa adanya) lewat nomor unofficial.
    /// Mengembalikan id pesan WA. Dipakai HANYA oleh report::kirim_ke_grup.
    pub async fn kirim_grup(
        &self,
        nomor: &str,
        jid: &str,
        isi: &str,
        idempotensi: &str,
    ) -> Result<String, GalatGateway> {
        let data = self
            .tangani(
                client::post(format!("{}/nomor/{}/kirim-grup", self.base, nomor))
                    .header("x-gateway-token", &self.token)
                    .accept_json()
                    .json(serde_json::json!({
                        "jid": jid,
                        "isi": isi,
                        "idempotency_key": idempotensi,
                    }))
                    .timeout(20.seconds())
                    .await,
            )
            .await?;
        Ok(data["id"].as_str().unwrap_or_default().to_owned())
    }

    /// Putuskan sesi nomor di gateway TANPA menghapus kredensial —
    /// nomor bisa disambungkan ulang tanpa QR selama kredensial masih sah.
    pub async fn putus(&self, nomor: &str) -> Result<(), GalatGateway> {
        let hasil = client::post(format!("{}/nomor/{}/putus", self.base, nomor))
            .header("x-gateway-token", &self.token)
            .accept_json()
            .json(serde_json::json!({}))
            .timeout(20.seconds())
            .await;
        match hasil {
            Ok(r) if r.status().as_u16() == 404 => Ok(()),
            hasil => {
                self.tangani(hasil).await?;
                Ok(())
            }
        }
    }

    /// Logout + hapus sesi nomor di gateway.
    pub async fn hapus(&self, nomor: &str) -> Result<(), GalatGateway> {
        let hasil = client::delete(format!("{}/nomor/{}", self.base, nomor))
            .header("x-gateway-token", &self.token)
            .accept_json()
            .timeout(20.seconds())
            .await;
        match hasil {
            Ok(r) if r.status().as_u16() == 404 => Ok(()),
            hasil => {
                self.tangani(hasil).await?;
                Ok(())
            }
        }
    }
}
