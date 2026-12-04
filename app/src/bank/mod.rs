//! Bank jawaban: mesin kecocokan murni + render placeholder data live.
//!
//! Skor = Jaccard atas himpunan token unik teks ternormalisasi:
//! `|A∩B| / |A∪B|` ∈ 0..1. Cocok bila skor >= 0.80 DAN aturan unit lolos.

use std::collections::BTreeSet;

use crate::models::BankJawaban;

/// Normalisasi: lowercase, tanda baca → spasi, collapse whitespace.
pub fn normalisasi(teks: &str) -> String {
    let mut out = String::new();
    let mut spasi_terakhir = true;
    for c in teks.to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
            spasi_terakhir = false;
        } else if !spasi_terakhir {
            out.push(' ');
            spasi_terakhir = true;
        }
    }
    out.trim().to_owned()
}

pub fn token(teks: &str) -> BTreeSet<String> {
    normalisasi(teks).split(' ').filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// Skor Jaccard 0..1 antara dua teks (sesudah normalisasi).
pub fn skor(a: &str, b: &str) -> f64 {
    let ta = token(a);
    let tb = token(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let iris = ta.intersection(&tb).count() as f64;
    let gabung = ta.union(&tb).count() as f64;
    iris / gabung
}

pub const AMBANG: f64 = 0.80;

/// Cari entri bank aktif yang cocok: skor >= AMBANG dan (kata_unit kosong
/// atau muncul sebagai token utuh di teks masuk). Skor tertinggi menang.
pub fn cari_cocok<'a>(entri: &'a [BankJawaban], teks: &str) -> Option<(&'a BankJawaban, f64)> {
    let token_masuk = token(teks);
    let mut terbaik: Option<(&BankJawaban, f64)> = None;
    for e in entri.iter().filter(|e| e.aktif) {
        if let Some(unit) = e.kata_unit.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if !token_masuk.contains(&normalisasi(unit)) {
                continue;
            }
        }
        let s = skor(&e.pemicu, teks);
        if s >= AMBANG && terbaik.map(|(_, bs)| s > bs).unwrap_or(true) {
            terbaik = Some((e, s));
        }
    }
    terbaik
}

/// Ekstrak kunci placeholder unik dari template jawaban, urut kemunculan.
/// Bentuk: `{{kunci}}`, `{{produk:x}}`, `{{layanan:x}}` → kunci apa adanya.
pub fn ekstrak_placeholder(jawaban: &str) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    let mut sisa = jawaban;
    while let Some(mulai) = sisa.find("{{") {
        let sesudah = &sisa[mulai + 2..];
        let Some(akhir) = sesudah.find("}}") else { break };
        let kunci = sesudah[..akhir].trim().to_owned();
        if !kunci.is_empty() && !hasil.contains(&kunci) {
            hasil.push(kunci);
        }
        sisa = &sesudah[akhir + 2..];
    }
    hasil
}

/// Render jawaban: ganti semua placeholder dengan nilai dari sumber data
/// usaha. Err(kunci) bila ada placeholder yang tidak teratasi — pemanggil
/// TIDAK boleh mengirim template mentah.
pub async fn render(jawaban: &str, usaha_id: u64) -> Result<String, Vec<String>> {
    let kunci_list = ekstrak_placeholder(jawaban);
    if kunci_list.is_empty() {
        return Ok(jawaban.to_owned());
    }
    let sumber = crate::sumber::sumber_aktif(usaha_id).await.unwrap_or_default();
    let mut hasil = jawaban.to_owned();
    let mut gagal: Vec<String> = Vec::new();
    for kunci in &kunci_list {
        let mut nilai: Option<String> = None;
        for s in &sumber {
            if let Ok(Some(v)) = crate::sumber::ambil_nilai(s, kunci).await {
                nilai = Some(v);
                break;
            }
        }
        match nilai {
            Some(v) => {
                hasil = hasil.replace(&format!("{{{{{kunci}}}}}"), &v);
                // Varian dengan spasi di dalam kurung.
                hasil = hasil.replace(&format!("{{{{ {kunci} }}}}"), &v);
            }
            None => gagal.push(kunci.clone()),
        }
    }
    if gagal.is_empty() {
        Ok(hasil)
    } else {
        Err(gagal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisasi_kapital_spasi_tanda_baca() {
        assert_eq!(normalisasi("  Harga  CUCI,  Mobil! "), "harga cuci mobil");
        assert_eq!(normalisasi("buka jam berapa?"), "buka jam berapa");
    }

    #[test]
    fn skor_batas() {
        // 4 token sama dari 5 gabungan = 0.80 persis → cocok.
        assert!((skor("a b c d", "a b c d e") - 0.80).abs() < 1e-9);
        // 15/19 ≈ 0.789 → di bawah ambang.
        let a = "satu dua tiga empat lima enam tujuh delapan sembilan sepuluh sebelas duabelas tigabelas empatbelas limabelas";
        let b = "satu dua tiga empat lima enam tujuh delapan sembilan sepuluh sebelas duabelas tigabelas empatbelas limabelas enambelas tujuhbelas delapanbelas sembilanbelas";
        let s = skor(a, b);
        assert!(s < 0.80 && s > 0.78, "skor={s}");
        assert_eq!(skor("harga cuci mobil", "harga cuci mobil"), 1.0);
        assert_eq!(skor("", "apa"), 0.0);
    }

    #[test]
    fn ekstrak_placeholder_unik_berurutan() {
        assert_eq!(
            ekstrak_placeholder("Harga {{harga_cuci}} dan {{produk:oli}} lalu {{harga_cuci}}"),
            vec!["harga_cuci".to_string(), "produk:oli".to_string()]
        );
        assert!(ekstrak_placeholder("tanpa placeholder").is_empty());
    }
}
