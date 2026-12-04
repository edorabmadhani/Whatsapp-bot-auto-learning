//! Ekstraksi teks polos dari berkas dokumen (pdf/docx/txt/md/csv).
//! Mengembalikan Err(String) dengan pesan siap tampil bila berkas tidak
//! bisa dibaca — pemanggil menandainya sebagai status `gagal` yang jujur.

use std::io::{Cursor, Read};

pub const TIPE_DIDUKUNG: [&str; 5] = ["pdf", "docx", "txt", "md", "csv"];

/// Tipe dari ekstensi nama berkas (huruf kecil, tanpa titik).
pub fn tipe_dari_nama(nama_file: &str) -> Option<String> {
    let ekstensi = nama_file.rsplit('.').next()?.to_lowercase();
    if TIPE_DIDUKUNG.contains(&ekstensi.as_str()) {
        Some(ekstensi)
    } else {
        None
    }
}

pub fn ekstrak(tipe: &str, berkas: &[u8]) -> Result<String, String> {
    match tipe {
        "txt" | "md" => Ok(String::from_utf8_lossy(berkas).into_owned()),
        "csv" => Ok(ekstrak_csv(&String::from_utf8_lossy(berkas))),
        "docx" => ekstrak_docx(berkas),
        "pdf" => ekstrak_pdf(berkas),
        lain => Err(format!("Format {lain} tidak didukung")),
    }
}

/// CSV → teks: sel digabung " | ", satu baris per rekaman (baris pertama
/// biasanya kepala kolom dan ikut jadi teks agar bisa dicari).
fn ekstrak_csv(teks: &str) -> String {
    let mut hasil = String::new();
    for baris in teks.lines() {
        let sel = parse_csv_baris(baris);
        if sel.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        hasil.push_str(&sel.join(" | "));
        hasil.push('\n');
    }
    hasil
}

fn parse_csv_baris(baris: &str) -> Vec<String> {
    let mut sel = Vec::new();
    let mut kini = String::new();
    let mut dalam_kutip = false;
    let mut chars = baris.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if dalam_kutip && chars.peek() == Some(&'"') => {
                kini.push('"');
                chars.next();
            }
            '"' => dalam_kutip = !dalam_kutip,
            ',' if !dalam_kutip => {
                sel.push(kini.trim().to_owned());
                kini = String::new();
            }
            _ => kini.push(c),
        }
    }
    sel.push(kini.trim().to_owned());
    sel
}

fn ekstrak_docx(berkas: &[u8]) -> Result<String, String> {
    let mut arsip = zip::ZipArchive::new(Cursor::new(berkas))
        .map_err(|_| "Berkas DOCX tidak bisa dibuka (bukan arsip ZIP yang sah)".to_owned())?;
    let mut xml = String::new();
    {
        let mut entri = arsip
            .by_name("word/document.xml")
            .map_err(|_| "Berkas DOCX tidak memuat word/document.xml".to_owned())?;
        entri
            .read_to_string(&mut xml)
            .map_err(|_| "Isi DOCX tidak bisa dibaca".to_owned())?;
    }
    Ok(xml_ke_teks(&xml))
}

/// document.xml → teks: paragraf jadi baris baru, tab jadi \t, semua tag
/// dibuang, entitas XML diuraikan.
fn xml_ke_teks(xml: &str) -> String {
    let bertanda = xml
        .replace("</w:p>", "\n")
        .replace("<w:tab/>", "\t")
        .replace("<w:br/>", "\n");
    let mut hasil = String::with_capacity(bertanda.len());
    let mut dalam_tag = false;
    for c in bertanda.chars() {
        match c {
            '<' => dalam_tag = true,
            '>' => dalam_tag = false,
            _ if !dalam_tag => hasil.push(c),
            _ => {}
        }
    }
    hasil
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn ekstrak_pdf(berkas: &[u8]) -> Result<String, String> {
    let doc = lopdf::Document::load_mem(berkas)
        .map_err(|_| "Berkas PDF tidak bisa dibuka (rusak atau terenkripsi)".to_owned())?;
    let mut halaman: Vec<u32> = doc.get_pages().keys().copied().collect();
    halaman.sort_unstable();
    doc.extract_text(&halaman)
        .map_err(|_| "Berkas PDF tidak bisa dibaca teksnya".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tipe_dari_ekstensi() {
        assert_eq!(tipe_dari_nama("Katalog 2026.PDF").as_deref(), Some("pdf"));
        assert_eq!(tipe_dari_nama("harga.csv").as_deref(), Some("csv"));
        assert_eq!(tipe_dari_nama("gambar.png"), None);
        assert_eq!(tipe_dari_nama("tanpa-ekstensi"), None);
    }

    #[test]
    fn csv_jadi_teks() {
        let teks = ekstrak_csv("nama,harga\n\"Cuci, Mobil\",50000\nPoles,75000\n");
        assert!(teks.contains("nama | harga"));
        assert!(teks.contains("Cuci, Mobil | 50000"));
    }

    #[test]
    fn xml_docx_jadi_teks() {
        let xml = "<w:body><w:p><w:r><w:t>Harga &amp; Promo</w:t></w:r></w:p><w:p><w:r><w:t>Baris dua</w:t></w:r></w:p></w:body>";
        let teks = xml_ke_teks(xml);
        assert!(teks.contains("Harga & Promo"));
        assert!(teks.contains("\nBaris dua") || teks.contains("Baris dua"));
        assert!(!teks.contains("<w:"));
    }

    #[test]
    fn txt_lolos() {
        assert_eq!(ekstrak("txt", b"halo dunia").unwrap(), "halo dunia");
    }
}
