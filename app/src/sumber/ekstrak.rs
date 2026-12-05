//! Ekstrak Sumber Data dari Dokumen: AI membaca potongan dokumen `siap`
//! dan mengusulkan fakta atomik (kunci → nilai) ke antrean
//! `usulan_sumber_data`. Tidak ada fakta yang resmi tanpa persetujuan
//! pemilik. Kutipan sumber diverifikasi verbatim (sesudah normalisasi
//! spasi) terhadap teks dokumen — kutipan yang tidak ditemukan tetap
//! masuk antrean tetapi ditandai `kutipan_valid = false`.
//!
//! Fakta resmi tinggal di `fakta_sumber_data`, di bawah satu sumber_data
//! internal per usaha (jenis `dokumen`), dan diatasi lewat mekanisme
//! placeholder yang sama (`super::ambil_nilai`).

use laravel::model::{create, update};

use crate::models::{DokumenPengetahuan, FaktaSumberData, PotonganDokumen, ProviderAi, SumberData, UsulanSumberData};

/// Anggaran karakter teks dokumen per panggilan AI.
const ANGGARAN_BATCH: usize = 12_000;

pub const JENIS_DOKUMEN: &str = "dokumen";
pub const NAMA_SUMBER_INTERNAL: &str = "Fakta dari Dokumen";

/// Runtun spasi (termasuk baris baru) → satu spasi; trim.
pub fn normalisasi_spasi(teks: &str) -> String {
    teks.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Slug kunci placeholder: huruf kecil, non-alfanumerik → `_`.
pub fn slug_kunci(mentah: &str) -> String {
    let mut out = String::new();
    let mut garis_terakhir = true;
    for c in mentah.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
            garis_terakhir = false;
        } else if !garis_terakhir {
            out.push('_');
            garis_terakhir = true;
        }
    }
    out.trim_matches('_').to_owned()
}

/// Sumber internal jenis `dokumen` milik usaha (dibuat sekali, dipakai
/// ulang). Semua fakta resmi usaha menempel di sumber ini.
pub async fn sumber_internal(usaha_id: u64) -> laravel::Result<SumberData> {
    let ada = SumberData::query()
        .filter(SumberData::usaha_id.eq(usaha_id) & SumberData::jenis.eq(JENIS_DOKUMEN))
        .first()
        .await?;
    if let Some(s) = ada {
        return Ok(s);
    }
    create!(SumberData {
        usaha_id: usaha_id,
        nama: NAMA_SUMBER_INTERNAL,
        jenis: JENIS_DOKUMEN,
        url: "-",
        token: None,
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
}

/// Nilai fakta resmi untuk satu kunci dari sumber internal. Dipanggil
/// `super::ambil_nilai` untuk sumber berjenis `dokumen`.
pub async fn nilai_fakta(sumber: &SumberData, kunci: &str) -> Option<String> {
    FaktaSumberData::query()
        .filter(
            FaktaSumberData::sumber_data_id.eq(sumber.id)
                & FaktaSumberData::kunci.eq(kunci)
                & FaktaSumberData::aktif.eq(true),
        )
        .first()
        .await
        .ok()
        .flatten()
        .map(|f| f.nilai)
}

#[derive(Debug, Clone)]
pub struct EntriEkstrak {
    pub kunci: String,
    pub label: String,
    pub nilai: String,
    pub kutipan_sumber: String,
    pub potongan_id: Option<u64>,
    pub kutipan_valid: bool,
}

/// Parse array entri dari keluaran AI (defensif, pola parse_juri).
pub fn parse_entri(teks: &str) -> Vec<(String, String, String, String)> {
    let mulai = teks.find('[');
    let akhir = teks.rfind(']');
    let (Some(m), Some(a)) = (mulai, akhir) else {
        return Vec::new();
    };
    if a <= m {
        return Vec::new();
    }
    let nilai: serde_json::Value = match serde_json::from_str(&teks[m..=a]) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let Some(arr) = nilai.as_array() else { return Vec::new() };
    arr.iter()
        .filter_map(|u| {
            let kunci = u["kunci"].as_str()?.trim().to_owned();
            let label = u["label"].as_str().unwrap_or("").trim().to_owned();
            let nilai = u["nilai"].as_str()?.trim().to_owned();
            let kutipan = u["kutipan_sumber"].as_str()?.trim().to_owned();
            if kunci.is_empty() || nilai.is_empty() || kutipan.is_empty() {
                return None;
            }
            Some((kunci, label, nilai, kutipan))
        })
        .collect()
}

const SISTEM: &str = "Kamu mengekstrak fakta atomik dari dokumen usaha untuk dijadikan sumber data \
    (nilai placeholder). Balas HANYA JSON array objek: \
    [{\"kunci\": \"<snake_case>\", \"label\": \"<nama tampil>\", \"nilai\": \"<fakta singkat>\", \
    \"kutipan_sumber\": \"<kalimat PERSIS dari dokumen>\"}]. Aturan ketat: kutipan_sumber HARUS salinan \
    persis satu kalimat/segmen dari teks dokumen (jangan diubah, diringkas, atau diterjemahkan); nilai \
    adalah fakta singkat yang tercantum di kutipan itu (tanggal, hari, jam, lokasi, kuota, harga, nama, \
    nomor kontak); kunci snake_case huruf kecil yang menggambarkan faktanya; JANGAN mengarang fakta \
    yang tidak tertulis di dokumen. Tanpa penjelasan di luar JSON.";

async fn panggil_batch(
    provider: &ProviderAi,
    model: &str,
    fokus: Option<&str>,
    teks_batch: &str,
) -> Result<Vec<(String, String, String, String)>, String> {
    let fokus_teks = fokus.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(
        "ambil semua fakta spesifik: tanggal, hari, jam, lokasi, kuota/kapasitas, harga, nama, dan nomor kontak",
    );
    let user = format!("Fokus ekstraksi dari pemilik: {fokus_teks}\n\nTeks dokumen:\n{teks_batch}");
    let teks = crate::ai::pemanggil::panggil(provider, model, SISTEM, &user)
        .await
        .map_err(|e| format!("AI gagal: {}", e.pesan))?;
    Ok(parse_entri(&teks))
}

/// Jalankan ekstraksi atas satu dokumen `siap`. Mengembalikan jumlah
/// usulan yang masuk antrean. Err = pesan siap tampil (422).
pub async fn ekstrak_dokumen(dokumen_id: u64, fokus: Option<&str>) -> Result<usize, String> {
    let dokumen = DokumenPengetahuan::find(dokumen_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| "dokumen tidak ditemukan".to_owned())?;
    if dokumen.status != "siap" {
        return Err(format!(
            "dokumen belum siap diekstrak (status: {}) — tunggu pemrosesan selesai",
            dokumen.status
        ));
    }
    let (provider, model) = crate::pengetahuan::fungsi_provider("ekstrak").await.map_err(|e| {
        if e.contains("belum diatur") {
            "fungsi ekstrak belum dipasangkan provider — atur dulu di Pengaturan AI".to_owned()
        } else {
            e
        }
    })?;
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(dokumen_id))
        .order_by(PotonganDokumen::urutan.asc())
        .get()
        .await
        .unwrap_or_default();
    if potongan.is_empty() {
        return Err("dokumen tidak mempunyai potongan teks".to_owned());
    }
    // Teks utuh ternormalisasi untuk verifikasi kutipan + peta potongan.
    let teks_utuh = normalisasi_spasi(&potongan.iter().map(|p| p.isi.clone()).collect::<Vec<_>>().join("\n"));
    let peta_potongan: Vec<(u64, String)> = potongan.iter().map(|p| (p.id, normalisasi_spasi(&p.isi))).collect();

    // Bagi potongan menjadi batch sesuai anggaran, panggil AI per batch.
    let mut mentah: Vec<(String, String, String, String)> = Vec::new();
    let mut batch = String::new();
    for p in &potongan {
        let blok = match &p.judul_seksi {
            Some(j) => format!("[Seksi: {j}]\n{}\n\n", p.isi),
            None => format!("{}\n\n", p.isi),
        };
        if !batch.is_empty() && batch.chars().count() + blok.chars().count() > ANGGARAN_BATCH {
            mentah.extend(panggil_batch(&provider, &model, fokus, &batch).await?);
            batch.clear();
        }
        batch.push_str(&blok);
    }
    if !batch.is_empty() {
        mentah.extend(panggil_batch(&provider, &model, fokus, &batch).await?);
    }

    // Dedupe per kunci (yang pertama menang), verifikasi kutipan, simpan.
    let mut sudah: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut dibuat = 0usize;
    for (kunci_mentah, label, nilai, kutipan) in &mentah {
        let kunci = slug_kunci(kunci_mentah);
        if kunci.is_empty() || !sudah.insert(kunci.clone()) {
            continue;
        }
        let kutipan_norm = normalisasi_spasi(kutipan);
        let kutipan_valid = !kutipan_norm.is_empty() && teks_utuh.contains(&kutipan_norm);
        let potongan_id = if kutipan_valid {
            peta_potongan
                .iter()
                .find(|(_, isi)| isi.contains(&kutipan_norm))
                .map(|(id, _)| *id)
        } else {
            None
        };
        let label_simpan = if label.is_empty() {
            kunci.as_str()
        } else {
            label.as_str()
        };
        if create!(UsulanSumberData {
            usaha_id: dokumen.usaha_id,
            dokumen_id: dokumen.id,
            potongan_id: potongan_id,
            kunci: kunci.as_str(),
            label: label_simpan,
            nilai: nilai.as_str(),
            kutipan_sumber: kutipan.as_str(),
            kutipan_valid: kutipan_valid,
            fokus: fokus.map(str::trim).filter(|s| !s.is_empty()),
            status: "menunggu",
            dibuat_pada: laravel::now(),
        })
        .await
        .is_ok()
        {
            dibuat += 1;
        }
    }
    Ok(dibuat)
}

/// Cek drift sesudah dokumen diproses ulang: fakta resmi yang kutipan
/// sumbernya tidak lagi ada di potongan baru ditandai `perlu_ditinjau`.
/// Best-effort — tidak pernah melempar ke pemanggil (pipeline dokumen).
pub async fn periksa_drift_dokumen(dokumen_id: u64) {
    let fakta = FaktaSumberData::query()
        .filter(FaktaSumberData::dokumen_id.eq(dokumen_id))
        .get()
        .await
        .unwrap_or_default();
    if fakta.is_empty() {
        return;
    }
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(dokumen_id))
        .get()
        .await
        .unwrap_or_default();
    let teks_utuh = normalisasi_spasi(&potongan.iter().map(|p| p.isi.clone()).collect::<Vec<_>>().join("\n"));
    for mut f in fakta {
        let hilang = match &f.kutipan_sumber {
            Some(k) => {
                let kn = normalisasi_spasi(k);
                kn.is_empty() || !teks_utuh.contains(&kn)
            }
            None => false,
        };
        if hilang && !f.perlu_ditinjau {
            let _ = update!(f { perlu_ditinjau: true }).await;
        }
    }
}

/// Tandai semua fakta dari satu dokumen sebagai perlu ditinjau (dokumen
/// dihapus: fakta tetap hidup, asal-usulnya yang hilang).
pub async fn tandai_drift_dokumen(dokumen_id: u64) {
    let fakta = FaktaSumberData::query()
        .filter(FaktaSumberData::dokumen_id.eq(dokumen_id) & FaktaSumberData::perlu_ditinjau.eq(false))
        .get()
        .await
        .unwrap_or_default();
    for mut f in fakta {
        let _ = update!(f { perlu_ditinjau: true }).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisasi_dan_slug() {
        assert_eq!(normalisasi_spasi("  a\n\n b\t c "), "a b c");
        assert_eq!(slug_kunci("Kuota Peserta!"), "kuota_peserta");
        assert_eq!(slug_kunci("tanggal-kopdar"), "tanggal_kopdar");
        assert_eq!(slug_kunci("  Harga (Rp) "), "harga_rp");
    }

    #[test]
    fn parse_entri_defensif() {
        let v = parse_entri(
            "baik: [{\"kunci\": \"kuota_peserta\", \"label\": \"Kuota\", \"nilai\": \"20 orang\", \"kutipan_sumber\": \"Kuota peserta 20 orang.\"}, {\"kunci\": \"\", \"nilai\": \"x\", \"kutipan_sumber\": \"y\"}]",
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, "kuota_peserta");
        assert!(parse_entri("bukan json").is_empty());
    }
}
