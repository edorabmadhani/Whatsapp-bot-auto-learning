//! Pemotongan teks sadar struktur: target 800–1200 karakter per potongan,
//! tumpang-tindih ±150 karakter, judul seksi (baris pendek diakhiri ':',
//! diawali '#', atau HURUF BESAR semua) jadi metadata potongan berikutnya.

pub const TARGET_MIN: usize = 800;
pub const TARGET_MAKS: usize = 1200;
pub const TUMPANG_TINDIH: usize = 150;

#[derive(Debug, Clone, PartialEq)]
pub struct Potongan {
    pub judul_seksi: Option<String>,
    pub isi: String,
}

fn apakah_judul(baris: &str) -> bool {
    let t = baris.trim();
    if t.is_empty() || t.chars().count() > 80 {
        return false;
    }
    if t.starts_with('#') {
        return true;
    }
    if t.ends_with(':') && t.chars().count() >= 3 {
        return true;
    }
    let huruf: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    !huruf.is_empty() && huruf.iter().all(|c| c.is_uppercase())
}

fn bersihkan_judul(baris: &str) -> String {
    baris
        .trim()
        .trim_start_matches('#')
        .trim()
        .trim_end_matches(':')
        .trim()
        .to_owned()
}

/// Ekor ±n karakter dari teks, mulai di batas kata.
fn ekor(teks: &str, n: usize) -> String {
    if teks.chars().count() <= n {
        return teks.to_owned();
    }
    let potong: String = teks.chars().rev().take(n).collect::<String>().chars().rev().collect();
    match potong.find(' ') {
        Some(i) => potong[i + 1..].to_owned(),
        None => potong,
    }
}

/// Pecah satu blok yang terlalu panjang di batas kalimat/kata.
fn pecah_panjang(blok: &str, judul: Option<&str>, keluar: &mut Vec<Potongan>) {
    let mut sisa: String = blok.trim().to_owned();
    let mut awalan = String::new();
    while !sisa.is_empty() {
        let gabung = if awalan.is_empty() {
            sisa.clone()
        } else {
            format!("{awalan} {sisa}")
        };
        if gabung.chars().count() <= TARGET_MAKS {
            keluar.push(Potongan {
                judul_seksi: judul.map(str::to_owned),
                isi: gabung.trim().to_owned(),
            });
            return;
        }
        // Cari titik potong ≤ TARGET_MAKS: utamakan akhir kalimat.
        let batas = gabung
            .char_indices()
            .take_while(|(i, _)| *i <= TARGET_MAKS)
            .filter(|(_, c)| *c == '.' || *c == '\n')
            .last()
            .map(|(i, _)| i + 1)
            .or_else(|| {
                gabung
                    .char_indices()
                    .take_while(|(i, _)| *i <= TARGET_MAKS)
                    .filter(|(_, c)| *c == ' ')
                    .last()
                    .map(|(i, _)| i)
            })
            .unwrap_or(TARGET_MAKS.min(gabung.len()));
        let (kepala_b, ekor_b) = gabung.split_at(batas);
        let kepala = kepala_b.trim().to_owned();
        let ekor_sisa = ekor_b.trim().to_owned();
        if !kepala.is_empty() {
            keluar.push(Potongan {
                judul_seksi: judul.map(str::to_owned),
                isi: kepala.clone(),
            });
            awalan = ekor(&kepala, TUMPANG_TINDIH);
        }
        sisa = ekor_sisa;
        if kepala.is_empty() {
            return;
        }
    }
}

pub fn potong_teks(teks: &str) -> Vec<Potongan> {
    // Blok = paragraf (dipisah baris kosong); judul memperbarui seksi aktif.
    let mut hasil: Vec<Potongan> = Vec::new();
    let mut seksi: Option<String> = None;
    let mut penampung = String::new();
    let mut seksi_penampung: Option<String> = None;

    let tutup = |penampung: &mut String, seksi_penampung: &Option<String>, hasil: &mut Vec<Potongan>| {
        let isi = penampung.trim().to_owned();
        penampung.clear();
        if !isi.is_empty() {
            hasil.push(Potongan {
                judul_seksi: seksi_penampung.clone(),
                isi,
            });
        }
    };

    for mentah in teks.replace("\r\n", "\n").split("\n\n") {
        let blok = mentah.trim();
        if blok.is_empty() {
            continue;
        }
        // Blok satu baris yang merupakan judul memperbarui seksi.
        if !blok.contains('\n') && apakah_judul(blok) {
            if penampung.chars().count() >= TARGET_MIN {
                tutup(&mut penampung, &seksi_penampung, &mut hasil);
            }
            seksi = Some(bersihkan_judul(blok));
            continue;
        }
        if blok.chars().count() > TARGET_MAKS {
            tutup(&mut penampung, &seksi_penampung, &mut hasil);
            pecah_panjang(blok, seksi.as_deref(), &mut hasil);
            continue;
        }
        if penampung.is_empty() {
            seksi_penampung = seksi.clone();
        }
        if !penampung.is_empty() && penampung.chars().count() + blok.chars().count() + 2 > TARGET_MAKS {
            let ekor_lama = ekor(&penampung, TUMPANG_TINDIH);
            tutup(&mut penampung, &seksi_penampung, &mut hasil);
            penampung = ekor_lama;
            seksi_penampung = seksi.clone();
        }
        if !penampung.is_empty() {
            penampung.push_str("\n\n");
        }
        penampung.push_str(blok);
        if penampung.chars().count() >= TARGET_MIN {
            let ekor_lama = ekor(&penampung, TUMPANG_TINDIH);
            let lanjut = penampung.chars().count() >= TARGET_MAKS;
            tutup(&mut penampung, &seksi_penampung, &mut hasil);
            if lanjut {
                penampung = ekor_lama;
                seksi_penampung = seksi.clone();
            }
        }
    }
    tutup(&mut penampung, &seksi_penampung, &mut hasil);
    hasil.into_iter().filter(|p| p.isi.chars().count() >= 10).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judul_terdeteksi() {
        assert!(apakah_judul("HARGA CUCI MOBIL"));
        assert!(apakah_judul("## Daftar Harga"));
        assert!(apakah_judul("Biaya Pengiriman:"));
        assert!(!apakah_judul(
            "Harga cuci mobil mulai lima puluh ribu rupiah untuk semua ukuran"
        ));
        assert!(!apakah_judul(""));
    }

    #[test]
    fn potong_memakai_seksi() {
        let teks = format!(
            "Biaya Pengiriman:\n\n{}\n\nJam Operasional:\n\n{}",
            "Isi seksi satu yang cukup panjang. ".repeat(30),
            "Isi seksi dua yang cukup panjang. ".repeat(30)
        );
        let hasil = potong_teks(&teks);
        assert!(!hasil.is_empty());
        assert!(
            hasil
                .iter()
                .all(|p| p.isi.chars().count() <= TARGET_MAKS + TUMPANG_TINDIH)
        );
        assert!(
            hasil
                .iter()
                .any(|p| p.judul_seksi.as_deref() == Some("Biaya Pengiriman"))
        );
    }

    #[test]
    fn teks_pendek_satu_potongan() {
        let hasil = potong_teks("Halo, ini dokumen pendek saja.");
        assert_eq!(hasil.len(), 1);
        assert_eq!(hasil[0].isi, "Halo, ini dokumen pendek saja.");
    }

    #[test]
    fn blok_raksasa_terpecah() {
        let teks = "Kalimat panjang sekali. ".repeat(200);
        let hasil = potong_teks(&teks);
        assert!(hasil.len() >= 3, "dapat {} potongan", hasil.len());
        assert!(hasil.iter().all(|p| p.isi.chars().count() <= TARGET_MAKS + 5));
    }
}
