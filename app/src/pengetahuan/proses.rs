//! Pipeline dokumen: berkas → teks → potongan → indeks FTS → tambang kata.
//! Berjalan sebagai job antrean (sync di test). Kegagalan selalu berakhir
//! sebagai status `gagal` + alasan jujur di baris dokumen — tidak melempar.

use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use sha2::{Digest, Sha256};

use crate::models::{DokumenPengetahuan, PotonganDokumen};

pub const MAKS_UKURAN_BERKAS: u64 = 10 * 1024 * 1024;
pub const MAKS_DOKUMEN_PER_USAHA: usize = 20;
pub const MAKS_TOTAL_PER_USAHA: u64 = 100 * 1024 * 1024;
/// Teks hasil ekstraksi di bawah ini dianggap tidak terbaca (PDF pindai).
pub const AMBANG_TEKS_TERBACA: usize = 40;

pub fn hash_isi(berkas: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(berkas);
    hex::encode(hasher.finalize())
}

fn ekstensi(tipe: &str) -> &str {
    tipe
}

/// Direktori dasar penyimpanan berkas pengetahuan (relatif ke cwd app).
pub fn direktori_dasar() -> String {
    std::env::var("ULTIWA_PENGETAHUAN_DIR").unwrap_or_else(|_| "storage/app/pengetahuan".to_owned())
}

pub fn jalur_berkas(usaha_id: u64, dokumen_id: u64, tipe: &str) -> String {
    format!("{}/{}/{}.{}", direktori_dasar(), usaha_id, dokumen_id, ekstensi(tipe))
}

/// Jalur berkas bernama hash isi: `<id>-<hash12>.<tipe>`. Nama berbasis
/// hash membuat berkas kebal tabrakan antar-instance yang berbagi
/// direktori penyimpanan yang sama dengan id dokumen yang sama
/// (kasus nyata: test paralel laravel-rust berbagi cwd — berkas dokumen
/// satu test tertimpa test lain dan pipeline membaca isi yang salah).
pub fn jalur_berkas_hash(usaha_id: u64, dokumen_id: u64, tipe: &str, hash_isi: &str) -> String {
    let ringkas: String = hash_isi.chars().take(12).collect();
    format!(
        "{}/{}/{}-{}.{}",
        direktori_dasar(),
        usaha_id,
        dokumen_id,
        ringkas,
        ekstensi(tipe)
    )
}

pub async fn simpan_berkas(usaha_id: u64, dokumen_id: u64, tipe: &str, berkas: &[u8]) -> std::io::Result<()> {
    let jalur = jalur_berkas_hash(usaha_id, dokumen_id, tipe, &hash_isi(berkas));
    if let Some(induk) = std::path::Path::new(&jalur).parent() {
        tokio::fs::create_dir_all(induk).await?;
    }
    tokio::fs::write(&jalur, berkas).await
}

/// Baca berkas milik baris dokumen: jalur hash dari `hash_isi` baris
/// diutamakan; jalur lama (tanpa hash, berkas sebelum perubahan ini)
/// jadi cadangan.
pub async fn baca_berkas(dokumen: &DokumenPengetahuan) -> Option<Vec<u8>> {
    let jalur_hash = jalur_berkas_hash(dokumen.usaha_id, dokumen.id, &dokumen.tipe, &dokumen.hash_isi);
    if let Ok(b) = tokio::fs::read(&jalur_hash).await {
        return Some(b);
    }
    tokio::fs::read(jalur_berkas(dokumen.usaha_id, dokumen.id, &dokumen.tipe))
        .await
        .ok()
}

/// Hapus semua varian berkas satu dokumen: jalur lama + semua jalur
/// hash untuk tipe ini.
pub async fn hapus_berkas(usaha_id: u64, dokumen_id: u64, tipe: &str) {
    let _ = tokio::fs::remove_file(jalur_berkas(usaha_id, dokumen_id, tipe)).await;
    let dir = format!("{}/{}", direktori_dasar(), usaha_id);
    let awalan = format!("{dokumen_id}-");
    let akhiran = format!(".{}", ekstensi(tipe));
    if let Ok(mut baca) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(entri)) = baca.next_entry().await {
            let nama = entri.file_name().to_string_lossy().into_owned();
            if nama.starts_with(&awalan) && nama.ends_with(&akhiran) {
                let _ = tokio::fs::remove_file(entri.path()).await;
            }
        }
    }
}

/// Job antrean: proses satu dokumen sampai `siap` atau `gagal`.
#[derive(Queueable)]
pub struct ProsesDokumen {
    pub dokumen_id: u64,
}

#[job]
impl ProsesDokumen {
    pub async fn handle(self) -> laravel::Result<()> {
        proses_dokumen(self.dokumen_id).await;
        Ok(())
    }
}

async fn tandai(dokumen_id: u64, status: &str, alasan: Option<String>, jumlah: Option<i64>) {
    if let Ok(Some(mut d)) = DokumenPengetahuan::find(dokumen_id).await {
        let _ = update!(d {
            status: status,
            alasan_gagal: alasan.as_deref(),
            jumlah_potongan: jumlah.unwrap_or(d.jumlah_potongan),
        })
        .await;
    }
}

/// Proses satu dokumen. Tidak pernah melempar. Sesudah pipeline selesai
/// (sukses maupun gagal), fakta sumber data yang tertaut dokumen ini
/// diperiksa drift-nya: kutipan yang hilang dari potongan baru ditandai
/// `perlu_ditinjau` di fakta terkait.
pub async fn proses_dokumen(dokumen_id: u64) {
    proses_dokumen_inti(dokumen_id).await;
    // Kegagalan proses dokumen masuk log error terpusat (sumber
    // pengetahuan) — status + alasan dibaca ulang dari baris dokumen.
    if let Ok(Some(d)) = DokumenPengetahuan::find(dokumen_id).await {
        if d.status == "gagal" {
            let alasan = d
                .alasan_gagal
                .clone()
                .unwrap_or_else(|| "Proses dokumen gagal".to_owned());
            crate::log_error::catat(
                crate::log_error::ERROR,
                crate::log_error::PENGETAHUAN,
                &format!("Dokumen \"{}\" gagal diproses: {alasan}", d.nama_file),
                Some(serde_json::json!({
                    "dokumen_id": d.id,
                    "nama_file": d.nama_file,
                    "alasan": alasan,
                })),
                Some(d.usaha_id),
                None,
            )
            .await;
        }
    }
    crate::sumber::ekstrak::periksa_drift_dokumen(dokumen_id).await;
}

async fn proses_dokumen_inti(dokumen_id: u64) {
    let dokumen = match DokumenPengetahuan::find(dokumen_id).await {
        Ok(Some(d)) => d,
        _ => return,
    };
    tandai(dokumen_id, "memproses", None, None).await;
    let berkas = match baca_berkas(&dokumen).await {
        Some(b) => b,
        None => {
            tandai(
                dokumen_id,
                "gagal",
                Some("Berkas dokumen tidak ditemukan di penyimpanan".to_owned()),
                None,
            )
            .await;
            return;
        }
    };
    if hash_isi(&berkas) != dokumen.hash_isi {
        tandai(
            dokumen_id,
            "gagal",
            Some(
                "Berkas di penyimpanan tidak cocok dengan dokumen ini (hash berbeda) — unggah ulang berkasnya"
                    .to_owned(),
            ),
            None,
        )
        .await;
        return;
    }
    let teks = match crate::pengetahuan::ekstrak::ekstrak(&dokumen.tipe, &berkas) {
        Ok(t) => t,
        Err(pesan) => {
            tandai(dokumen_id, "gagal", Some(pesan), None).await;
            return;
        }
    };
    if teks.trim().chars().count() < AMBANG_TEKS_TERBACA {
        tandai(
            dokumen_id,
            "gagal",
            Some("Teks tidak terbaca — kemungkinan berkas hasil pindaian/gambar; OCR belum didukung".to_owned()),
            None,
        )
        .await;
        return;
    }
    let potongan = crate::pengetahuan::potong::potong_teks(&teks);
    if potongan.is_empty() {
        tandai(
            dokumen_id,
            "gagal",
            Some("Tidak ada potongan teks yang bisa diindeks".to_owned()),
            None,
        )
        .await;
        return;
    }
    // Bersihkan potongan + indeks lama (untuk proses ulang/ganti berkas).
    if let Err(e) = super::hapus_indeks_dokumen(dokumen.id).await {
        tandai(
            dokumen_id,
            "gagal",
            Some(format!("Indeks lama tidak bisa dibersihkan: {e}")),
            None,
        )
        .await;
        return;
    }
    let lama = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(dokumen.id))
        .get()
        .await
        .unwrap_or_default();
    for p in lama {
        let _ = p.delete().await;
    }
    let mut jumlah = 0i64;
    for (i, p) in potongan.iter().enumerate() {
        let dibuat = create!(PotonganDokumen {
            dokumen_id: dokumen.id,
            usaha_id: dokumen.usaha_id,
            urutan: i as i64,
            judul_seksi: p.judul_seksi.as_deref(),
            isi: p.isi.as_str(),
            dibuat_pada: laravel::now(),
        })
        .await;
        match dibuat {
            Ok(baris) => {
                if let Err(e) = super::indeks_potongan(&baris).await {
                    tandai(
                        dokumen_id,
                        "gagal",
                        Some(format!("Potongan tidak bisa diindeks: {e}")),
                        None,
                    )
                    .await;
                    return;
                }
                jumlah += 1;
            }
            Err(_) => {
                tandai(
                    dokumen_id,
                    "gagal",
                    Some("Potongan tidak bisa disimpan".to_owned()),
                    None,
                )
                .await;
                return;
            }
        }
    }
    tandai(dokumen_id, "siap", None, Some(jumlah)).await;
    // Kosakata usaha berubah — tambang ulang (best-effort).
    let _ = super::tambang::tambang_kata(dokumen.usaha_id).await;
}
