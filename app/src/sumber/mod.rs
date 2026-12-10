//! Sumber data live per usaha: resolusi nilai placeholder.
//! - `http`: GET <url>?kunci=<kunci> → JSON {"nilai": "..."}.
//! - `dokumen`: sumber internal — nilai dari fakta resmi hasil ekstrak
//!   dokumen (lihat `ekstrak`), dicari lokal per kunci.
//! - `mcp`: JSON-RPC tools/call, params.name = kunci,
//!   params.arguments = {"kunci": x} untuk `produk:x`/`layanan:x`, {}
//!   untuk kunci polos; nilai dari result.content[0].text / result.nilai.

pub mod ekstrak;

use laravel::http::client;
use laravel::time::ToSpan;

use crate::models::SumberData;

pub async fn sumber_aktif(usaha_id: u64) -> laravel::Result<Vec<SumberData>> {
    SumberData::query()
        .filter(SumberData::usaha_id.eq(usaha_id) & SumberData::aktif.eq(true))
        .order_by(SumberData::id.asc())
        .get()
        .await
}

fn token_dari(s: &SumberData) -> String {
    s.token.as_deref().cloned().unwrap_or_default()
}

/// Ambil nilai satu kunci dari satu sumber. Ok(None) = sumber tidak punya
/// nilai itu (pemanggil mencoba sumber berikutnya); Err = sumber gagal.
pub async fn ambil_nilai(s: &SumberData, kunci: &str) -> Result<Option<String>, String> {
    let token = token_dari(s);
    // Sumber tenant non-utama tidak boleh menembak alamat internal (SSRF),
    // juga untuk baris lama yang tersimpan sebelum penjaga ada.
    // Anti SSRF + DNS rebinding: resolusi dan validasi semua jawaban,
    // lalu pin alamat tervalidasi ke transport (tanpa resolusi kedua,
    // tanpa redirect, tanpa proxy) untuk sumber tenant non-utama.
    let pin: Option<(String, std::net::SocketAddr)> = if s.jenis != "dokumen" {
        let milik_utama = matches!(crate::models::Usaha::utama().await, Ok(u) if u.id == s.usaha_id);
        if milik_utama {
            None
        } else {
            match crate::batas::resolusi_publik(&s.url).await {
                Ok(alamat) => crate::batas::host_port(&s.url)
                    .and_then(|(host, _)| alamat.into_iter().next().map(|a| (host, a))),
                Err(_) => return Err("alamat sumber tidak diizinkan".to_string()),
            }
        }
    } else {
        None
    };
    match s.jenis.as_str() {
        // Sumber internal: fakta resmi hasil ekstrak dokumen (lokal).
        "dokumen" => Ok(ekstrak::nilai_fakta(s, kunci).await),
        "mcp" => {
            let argumen = match kunci.split_once(':') {
                Some((_, x)) => serde_json::json!({ "kunci": x }),
                None => serde_json::json!({}),
            };
            let mut req = client::post(s.url.clone())
                .accept_json()
                .configure_transport({
                    let pin = pin.clone();
                    move |t| {
                        let t = t.redirect(client::reqwest::redirect::Policy::none()).no_proxy();
                        match &pin {
                            Some((host, addr)) => t.resolve(host, *addr),
                            None => t,
                        }
                    }
                })
                .json(serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "tools/call",
                    "params": { "name": kunci, "arguments": argumen },
                }))
                .timeout(15.seconds());
            if !token.is_empty() {
                req = req.token(&token);
            }
            let response = req.await.map_err(|_| "sumber MCP tidak bisa dihubungi".to_string())?;
            if !(200..300).contains(&response.status().as_u16()) {
                return Err(format!("sumber MCP membalas status {}", response.status().as_u16()));
            }
            let body: serde_json::Value = response
                .json()
                .map_err(|_| "balasan MCP tidak bisa dibaca".to_string())?;
            if let Some(v) = body["result"]["nilai"].as_str() {
                return Ok(Some(v.to_owned()));
            }
            if let Some(v) = body["result"]["content"][0]["text"].as_str() {
                return Ok(Some(v.to_owned()));
            }
            Ok(None)
        }
        _ => {
            let url = format!(
                "{}{}kunci={}",
                s.url,
                if s.url.contains('?') { "&" } else { "?" },
                crate::ai::oauth::url_encode(kunci),
            );
            let mut req = client::get(url)
                .accept_json()
                .timeout(15.seconds())
                .configure_transport({
                    let pin = pin.clone();
                    move |t| {
                        let t = t.redirect(client::reqwest::redirect::Policy::none()).no_proxy();
                        match &pin {
                            Some((host, addr)) => t.resolve(host, *addr),
                            None => t,
                        }
                    }
                });
            if !token.is_empty() {
                req = req.token(&token);
            }
            let response = req.await.map_err(|_| "sumber HTTP tidak bisa dihubungi".to_string())?;
            if !(200..300).contains(&response.status().as_u16()) {
                return Err(format!("sumber HTTP membalas status {}", response.status().as_u16()));
            }
            let body: serde_json::Value = response
                .json()
                .map_err(|_| "balasan HTTP tidak bisa dibaca".to_string())?;
            Ok(body["nilai"].as_str().map(str::to_owned))
        }
    }
}
