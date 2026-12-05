use laravel::model::{create, model, update};
use laravel::time::Timestamp;

use crate::models::KoneksiKirim;

#[model(table = "nomor")]
pub struct Nomor {
    pub id: u64,
    pub nomor: String,
    pub jalur: String,
    pub usaha_id: Option<u64>,
    pub koneksi_kirim_id: Option<u64>,
    pub label: Option<String>,
    #[default]
    pub dipakai_sistem_lama: bool,
    #[default]
    pub auto_reply: bool,
    /// Sakelar utama penerima chat — terpisah dari `status` koneksi.
    /// Default false: nomor baru tertaut mulai nonaktif sampai pemilik
    /// menyalakannya (lihat migrasi 0031).
    #[default]
    pub aktif: bool,
    pub status: String,
    pub status_pada: Option<Timestamp>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Nomor {
    pub fn official(&self) -> bool {
        self.jalur == "official"
    }

    /// Cari baris nomor untuk SATU jalur. Satu nomor boleh punya satu baris
    /// per jalur (registrasi ganda official + unofficial, keputusan pemilik
    /// 2026-12-05) — lookup nomor-saja ambigu dan tidak boleh dipakai untuk
    /// resolusi baris.
    pub async fn cari(nomor: &str, jalur: &str) -> laravel::Result<Option<Nomor>> {
        Nomor::query()
            .filter(Nomor::nomor.eq(nomor.to_owned()) & Nomor::jalur.eq(jalur.to_owned()))
            .first()
            .await
    }

    /// Pastikan baris nomor official untuk koneksi Kirim ini ada & terhubung.
    pub async fn dari_koneksi(k: &KoneksiKirim) -> laravel::Result<Nomor> {
        if let Some(mut n) = Nomor::first_where(Nomor::koneksi_kirim_id.eq(k.id)).await? {
            if n.status != "terhubung" || n.nomor != k.nomor {
                update!(n {
                    nomor: k.nomor.as_str(),
                    status: "terhubung"
                })
                .await?;
            }
            return Ok(n);
        }
        // Fallback nomor HARUS terbatas jalur official: nomor yang sama
        // boleh punya baris unofficial, dan baris itu tidak boleh direbut
        // atau diubah menjadi official oleh sinkronisasi Kirim.
        if let Some(mut n) = Nomor::cari(&k.nomor, "official").await? {
            update!(n {
                koneksi_kirim_id: Some(k.id),
                status: "terhubung"
            })
            .await?;
            return Ok(n);
        }
        create!(Nomor {
            nomor: k.nomor.as_str(),
            jalur: "official",
            koneksi_kirim_id: Some(k.id),
            status: "terhubung",
            dibuat_pada: laravel::now(),
        })
        .await
    }

    /// Koneksi dihapus: nomor tetap terdaftar, status terputus, riwayat aman.
    /// FK null_on_delete sudah men-null-kan koneksi_kirim_id saat koneksi dihapus,
    /// jadi pemanggil menandai baris ini SEBELUM/SESUDAH lewat id nomor.
    pub async fn tandai_terputus(id: u64) -> laravel::Result<()> {
        if let Some(mut n) = Nomor::find(id).await? {
            update!(n {
                koneksi_kirim_id: None::<u64>,
                status: "terputus"
            })
            .await?;
        }
        Ok(())
    }
}
