use laravel::db::{self, FromRow, values};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeJalur {
    Cloud,
    Baileys,
    Campuran,
}

impl ModeJalur {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "cloud" => Some(Self::Cloud),
            "baileys" => Some(Self::Baileys),
            "campuran" => Some(Self::Campuran),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cloud => "cloud",
            Self::Baileys => "baileys",
            Self::Campuran => "campuran",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeUsaha {
    Satu,
    Multi,
}

impl ModeUsaha {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "satu" => Some(Self::Satu),
            "multi" => Some(Self::Multi),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Satu => "satu",
            Self::Multi => "multi",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SetelanUltiwa {
    pub mode_jalur: ModeJalur,
    pub mode_usaha: ModeUsaha,
    pub nomor_pemilik: Option<String>,
}

#[derive(FromRow)]
struct Baris {
    kunci: String,
    nilai: String,
}

pub struct Pengaturan;

impl Pengaturan {
    pub async fn ambil() -> laravel::Result<SetelanUltiwa> {
        let rows: Vec<Baris> = db::table("pengaturan").get().await?;
        let peta: HashMap<String, String> =
            rows.into_iter().map(|b| (b.kunci, b.nilai)).collect();

        Ok(SetelanUltiwa {
            mode_jalur: peta
                .get("mode_jalur")
                .and_then(|v| ModeJalur::parse(v))
                .unwrap_or(ModeJalur::Campuran),
            mode_usaha: peta
                .get("mode_usaha")
                .and_then(|v| ModeUsaha::parse(v))
                .unwrap_or(ModeUsaha::Satu),
            nomor_pemilik: peta.get("nomor_pemilik").cloned().filter(|v| !v.is_empty()),
        })
    }

    pub async fn simpan(kunci: &str, nilai: &str) -> laravel::Result<()> {
        db::table("pengaturan")
            .upsert(
                values! { kunci: kunci, nilai: nilai },
                ["kunci"],
                ["nilai"],
            )
            .await?;
        Ok(())
    }

    /// Nilai mentah satu kunci pengaturan (None bila belum diatur).
    pub async fn nilai(kunci: &str) -> laravel::Result<Option<String>> {
        let rows: Vec<Baris> = db::table("pengaturan")
            .filter(db::col("kunci").eq(kunci))
            .get()
            .await?;
        Ok(rows.into_iter().next().map(|b| b.nilai))
    }

    pub async fn hapus(kunci: &str) -> laravel::Result<()> {
        db::table("pengaturan")
            .filter(db::col("kunci").eq(kunci))
            .delete()
            .await?;
        Ok(())
    }
}

pub fn nomor_valid(nomor: &str) -> bool {
    let digits = nomor.strip_prefix("62").unwrap_or("");
    (8..=13).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}
