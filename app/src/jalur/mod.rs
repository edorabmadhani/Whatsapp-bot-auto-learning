//! Kontrak jalur (PRD §9.2): satu bentuk pesan masuk dan satu pintu kirim
//! untuk semua jalur. Fitur di atas lapisan ini tidak tahu nomor itu
//! official atau unofficial.

use serde::{Deserialize, Serialize};

use crate::kirim::{GalatKirim, KlienKirim};
use crate::models::{KoneksiKirim, Nomor, TemplatePesan};

/// Bentuk tunggal pesan masuk dari semua jalur.
/// `waktu` = epoch detik (UTC) saat pesan dibuat di sisi pengirim.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PesanMasuk {
    pub nomor_id: u64,
    pub pengirim: String,
    pub grup: bool,
    pub grup_id: Option<String>,
    pub teks: Option<String>,
    pub media: Option<serde_json::Value>,
    pub waktu: i64,
}

#[derive(Debug)]
pub enum GalatKirimPesan {
    JendelaTutup,
    GatewayBelumTersedia,
    GatewayTakTerjangkau,
    TakTerhubung,
    KeyDitolak,
    TakTerjangkau,
    Lain(String),
}

impl GalatKirimPesan {
    pub fn pesan(&self) -> String {
        match self {
            Self::JendelaTutup => "Di luar jendela 24 jam — gunakan template".into(),
            Self::GatewayBelumTersedia => "gateway belum tersedia".into(),
            Self::GatewayTakTerjangkau => "Gateway tidak bisa dihubungi".into(),
            Self::TakTerhubung => "Nomor tidak terhubung ke Kirim".into(),
            Self::KeyDitolak => "API key Kirim ditolak".into(),
            Self::TakTerjangkau => "Kirim tidak bisa dihubungi".into(),
            Self::Lain(s) => s.clone(),
        }
    }
    /// Status HTTP yang cocok untuk API panel.
    pub fn status(&self) -> u16 {
        match self {
            Self::JendelaTutup | Self::GatewayBelumTersedia | Self::TakTerhubung => 422,
            _ => 502,
        }
    }
}

impl From<crate::gateway::GalatGateway> for GalatKirimPesan {
    fn from(g: crate::gateway::GalatGateway) -> Self {
        match g {
            crate::gateway::GalatGateway::TakTerjangkau => Self::GatewayTakTerjangkau,
            crate::gateway::GalatGateway::Ditolak(s) => Self::Lain(s),
            crate::gateway::GalatGateway::Lain(s) => Self::Lain(s),
        }
    }
}

impl From<GalatKirim> for GalatKirimPesan {
    fn from(g: GalatKirim) -> Self {
        match g {
            GalatKirim::KeyDitolak => Self::KeyDitolak,
            GalatKirim::TakTerjangkau => Self::TakTerjangkau,
            GalatKirim::Lain(s) => Self::Lain(s),
        }
    }
}

/// Klien Kirim koneksi nomor ini + phone_number_id nomornya, supaya pesan
/// keluar dari nomor itu dan bukan nomor bawaan workspace.
async fn klien_untuk(nomor: &Nomor) -> Result<(KlienKirim, Option<String>), GalatKirimPesan> {
    let Some(kid) = nomor.koneksi_kirim_id else {
        return Err(GalatKirimPesan::TakTerhubung);
    };
    let k = match KoneksiKirim::find(kid).await {
        Ok(Some(k)) => k,
        _ => return Err(GalatKirimPesan::TakTerhubung),
    };
    let dari = k.phone_number_id_untuk(&nomor.nomor);
    // Tanpa `from`, Kirim mengirim dari nomor bawaan workspace (= nomor
    // utama koneksi). Untuk nomor lain itu berarti salah pengirim: tolak.
    if dari.is_none() && nomor.nomor != k.nomor {
        return Err(GalatKirimPesan::Lain(
            "phone_number_id nomor ini belum diketahui dari Kirim; tunggu kirim:sinkron atau simpan ulang API key".into(),
        ));
    }
    Ok((KlienKirim::baru(&k.api_key), dari))
}

/// Catat kegagalan kirim ke log error terpusat (sumber gateway).
/// JendelaTutup bukan error — itu aturan bisnis yang diharapkan.
async fn catat_gagal_kirim(nomor: &Nomor, jenis: &str, e: &GalatKirimPesan) {
    if matches!(e, GalatKirimPesan::JendelaTutup) {
        return;
    }
    crate::log_error::catat(
        crate::log_error::ERROR,
        crate::log_error::GATEWAY,
        &format!("Kirim {jenis} gagal: {}", e.pesan()),
        Some(serde_json::json!({
            "nomor_id": nomor.id,
            "jalur": if nomor.official() { "official" } else { "unofficial" },
            "jenis": jenis,
        })),
        None,
        Some(nomor.id),
    )
    .await;
}

/// Kirim pesan teks keluar lewat jalur nomor. Untuk official, jendela 24 jam
/// dicek dulu (`jendela_terbuka` dihitung pemanggil dari percakapan).
pub async fn kirim_pesan(
    nomor: &Nomor,
    tujuan: &str,
    isi: &str,
    jendela_terbuka: bool,
    idempotensi: &str,
) -> Result<String, GalatKirimPesan> {
    let hasil = kirim_pesan_inti(nomor, tujuan, isi, jendela_terbuka, idempotensi).await;
    if let Err(e) = &hasil {
        catat_gagal_kirim(nomor, "teks", e).await;
    }
    hasil
}

async fn kirim_pesan_inti(
    nomor: &Nomor,
    tujuan: &str,
    isi: &str,
    jendela_terbuka: bool,
    idempotensi: &str,
) -> Result<String, GalatKirimPesan> {
    if !nomor.official() {
        // Jalur unofficial: kirim lewat gateway Baileys milik WaBotLearning.
        let klien = crate::gateway::KlienGateway::baru();
        return Ok(klien.kirim(&nomor.nomor, tujuan, isi, idempotensi).await?);
    }
    if !jendela_terbuka {
        return Err(GalatKirimPesan::JendelaTutup);
    }
    let (klien, dari) = klien_untuk(nomor).await?;
    Ok(klien.kirim_pesan(tujuan, isi, dari.as_deref(), idempotensi).await?)
}

/// Kirim template keluar — satu-satunya jalan di luar jendela 24 jam.
pub async fn kirim_template(
    nomor: &Nomor,
    tujuan: &str,
    template: &TemplatePesan,
    parameter: &[String],
    idempotensi: &str,
) -> Result<String, GalatKirimPesan> {
    let hasil = kirim_template_inti(nomor, tujuan, template, parameter, idempotensi).await;
    if let Err(e) = &hasil {
        catat_gagal_kirim(nomor, "template", e).await;
    }
    hasil
}

async fn kirim_template_inti(
    nomor: &Nomor,
    tujuan: &str,
    template: &TemplatePesan,
    parameter: &[String],
    idempotensi: &str,
) -> Result<String, GalatKirimPesan> {
    if !nomor.official() {
        // Template adalah konsep Cloud API; jalur unofficial mengirim teks biasa.
        return Err(GalatKirimPesan::Lain(
            "Template tidak didukung jalur unofficial — kirim teks biasa".into(),
        ));
    }
    let (klien, dari) = klien_untuk(nomor).await?;
    Ok(klien
        .kirim_template(tujuan, &template.nama, &template.bahasa, parameter, dari.as_deref(), idempotensi)
        .await?)
}
