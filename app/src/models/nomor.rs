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
        if let Some(mut n) = Nomor::first_where(Nomor::nomor.eq(k.nomor.as_str())).await? {
            update!(n {
                koneksi_kirim_id: Some(k.id),
                jalur: "official",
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
