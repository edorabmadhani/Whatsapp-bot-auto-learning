use laravel::model::{create, model, update};
use laravel::time::Timestamp;

use crate::models::{KoneksiKirim, NomorUsaha};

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

    /// Semua tempelan usaha nomor ini dari pivot `nomor_usaha`, terurut
    /// usaha utama lebih dulu lalu urutan tempel. Pivot adalah sumber
    /// kebenaran himpunan; bila pivot kosong tetapi cermin `usaha_id`
    /// terisi (baris lama yang ditulis langsung), himpunan dianggap
    /// berisi cermin itu saja agar perilaku lama tidak berubah.
    pub async fn daftar_usaha(&self) -> laravel::Result<Vec<NomorUsaha>> {
        let mut baris = NomorUsaha::query()
            .filter(NomorUsaha::nomor_id.eq(self.id))
            .get()
            .await?;
        baris.sort_by(|a, b| b.utama.cmp(&a.utama).then(a.id.cmp(&b.id)));
        if baris.is_empty() {
            if let Some(uid) = self.usaha_id {
                baris.push(NomorUsaha {
                    id: 0,
                    nomor_id: self.id,
                    usaha_id: uid,
                    utama: true,
                    created_at: self.created_at.clone(),
                    updated_at: self.updated_at.clone(),
                    __connection: Default::default(),
                });
            }
        }
        Ok(baris)
    }

    /// Id usaha utama (primary): baris pivot bertanda utama, jatuh ke
    /// cermin `usaha_id` bila pivot belum terisi.
    pub async fn usaha_utama_id(&self) -> Option<u64> {
        match self.daftar_usaha().await {
            Ok(baris) => baris.iter().find(|b| b.utama).map(|b| b.usaha_id).or(self.usaha_id),
            Err(_) => self.usaha_id,
        }
    }

    /// Id semua usaha yang ditempel, usaha utama di posisi pertama.
    /// Inilah himpunan untuk routing gabung-pengetahuan auto-reply.
    pub async fn himpunan_usaha_id(&self) -> Vec<u64> {
        self.daftar_usaha()
            .await
            .map(|baris| baris.iter().map(|b| b.usaha_id).collect())
            .unwrap_or_else(|_| self.usaha_id.into_iter().collect())
    }

    /// Tetapkan himpunan tempelan usaha nomor ini dalam SATU transaksi:
    /// pivot ditulis ulang dan cermin `usaha_id` diselaraskan ke usaha
    /// utama. Invariant: pivot = sumber kebenaran himpunan;
    /// `usaha_id` = usaha utama himpunan itu (NULL bila himpunan
    /// kosong); tepat satu baris pivot bertanda utama bila himpunan
    /// tidak kosong. `utama` yang tidak termasuk himpunan ditolak;
    /// `utama = None` berarti pertahankan utama lama bila masih
    /// termasuk, selain itu elemen pertama himpunan.
    pub async fn tetapkan_usaha(&mut self, usaha_ids: &[u64], utama: Option<u64>) -> laravel::Result<()> {
        let mut himpunan: Vec<u64> = Vec::new();
        for id in usaha_ids {
            if !himpunan.contains(id) {
                himpunan.push(*id);
            }
        }
        let utama_efektif: Option<u64> = if himpunan.is_empty() {
            None
        } else if let Some(u) = utama {
            if !himpunan.contains(&u) {
                return Err(laravel::Error::msg("usaha utama harus termasuk himpunan tempelan"));
            }
            Some(u)
        } else if let Some(lama) = self.usaha_id.filter(|l| himpunan.contains(l)) {
            Some(lama)
        } else {
            Some(himpunan[0])
        };
        // Utama selalu di depan: urutan pivot mengikuti urutan ini,
        // sehingga daftar_usaha deterministik.
        if let Some(u) = utama_efektif {
            himpunan.retain(|id| *id != u);
            himpunan.insert(0, u);
        }
        let nomor_id = self.id;
        laravel::db::transaction(async move |_tx| {
            let lama = NomorUsaha::query()
                .filter(NomorUsaha::nomor_id.eq(nomor_id))
                .get()
                .await?;
            for b in lama {
                b.delete().await?;
            }
            for uid in &himpunan {
                create!(NomorUsaha {
                    nomor_id: nomor_id,
                    usaha_id: *uid,
                    utama: Some(*uid) == utama_efektif,
                })
                .await?;
            }
            // Cermin primary ikut di dalam transaksi yang sama.
            if let Some(mut n) = Nomor::find(nomor_id).await? {
                update!(n {
                    usaha_id: utama_efektif
                })
                .await?;
            }
            Ok(())
        })
        .await?;
        self.usaha_id = utama_efektif;
        Ok(())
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
