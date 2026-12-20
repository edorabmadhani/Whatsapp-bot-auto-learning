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
    // Ekstraktor sendiri (modul pdf): extract_text bawaan lopdf menyerah
    // total bila satu font gagal diurai ToUnicode-nya.
    let hasil = super::pdf::ekstrak_teks(&doc);
    if hasil.teks.trim().is_empty() {
        if hasil.operator_teks == 0 {
            return Err(
                "Tidak ada operator teks ditemukan di PDF — kemungkinan berkas hasil pindaian/gambar; OCR belum didukung"
                    .to_owned(),
            );
        }
        if hasil.kode_tak_terdekode > 0 {
            return Err(
                "Teks ditemukan di PDF tapi tidak dapat didekode (peta ToUnicode font tidak terbaca)".to_owned(),
            );
        }
    }
    Ok(hasil.teks)
}

/// PDF sintetis dengan sifat struktural PDF laporan Google Forms:
/// font Type0 + ToUnicode berisi blok `0 beginbfrange` KOSONG (sah,
/// tapi membuat parser CMap lopdf menyerah), bfchar + bfrange
/// (termasuk bentuk array), teks heksadesimal via Tj dan TJ.
/// Kode: 1=H 2=A 3=L 4=O 5=spasi 6=D 7=U 8=N 9=I.
/// Dipakai tes regresi (unit + integrasi) — bukan API produksi.
#[doc(hidden)]
pub fn fixture_pdf_type0() -> Vec<u8> {
    use lopdf::content::{Content, Operation};
    use lopdf::{Dictionary, Document, Object, Stream, StringFormat};

    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
        /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
        /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
        1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
        0 beginbfrange\nendbfrange\n\
        14 beginbfchar\n<0001> <0048>\n<0002> <0041>\n<0004> <004F>\n<0007> <0055>\n<0008> <004E>\n<000A> <0061>\n<000B> <006C>\n<000C> <006F>\n<000D> <0064>\n<000E> <0075>\n<000F> <006E>\n<0010> <0069>\n<0011> <0068>\n<0012> <002E>\nendbfchar\n\
        1 beginbfrange\n<0003> <0003> <004C>\nendbfrange\n\
        2 beginbfrange\n<0005> <0006> [<0020> <0044>]\n<0009> <0009> <0049>\nendbfrange\n\
        endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend";
    let mut doc = Document::with_version("1.4");
    let cmap_id = doc.add_object(Stream::new(Dictionary::new(), cmap.as_bytes().to_vec()));
    let mut turunan = Dictionary::new();
    turunan.set("Type", "Font");
    turunan.set("Subtype", "CIDFontType2");
    turunan.set("BaseFont", "UjiType0");
    turunan.set("DW", 1000);
    let turunan_id = doc.add_object(Object::Dictionary(turunan));
    let mut font = Dictionary::new();
    font.set("Type", "Font");
    font.set("Subtype", "Type0");
    font.set("BaseFont", "UjiType0");
    font.set("Encoding", "Identity-H");
    font.set("DescendantFonts", vec![Object::Reference(turunan_id)]);
    font.set("ToUnicode", Object::Reference(cmap_id));
    let font_id = doc.add_object(Object::Dictionary(font));
    let heks = |kode: &[u16]| {
        Object::String(
            kode.iter().flat_map(|k| k.to_be_bytes()).collect::<Vec<u8>>(),
            StringFormat::Hexadecimal,
        )
    };
    // Kalimat campuran huruf besar/kecil (teks HURUF BESAR semua akan
    // dianggap judul seksi oleh pemotong) — cukup panjang melewati
    // ambang teks terbaca pipeline (40 karakter).
    let mut kalimat: Vec<u16> = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 2, 5]; // "HALO DUNIA "
    kalimat.extend([1, 10, 11, 12, 5, 13, 14, 15, 16, 10, 5]); // "Halo dunia "
    for _ in 0..3 {
        kalimat.extend([17, 10, 11, 12, 5, 13, 14, 15, 16, 10, 5]); // "halo dunia "
    }
    kalimat.push(18); // "."
    let isi = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), Object::Integer(24)]),
            // "HALO DUNIA …" sebagai satu string heksadesimal.
            Operation::new("Tj", vec![heks(&kalimat)]),
            // "HA LO" via TJ: potongan heksadesimal + geseran -250.
            Operation::new(
                "TJ",
                vec![Object::Array(vec![heks(&[1, 2]), Object::Integer(-250), heks(&[3, 4])])],
            ),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(Dictionary::new(), isi.encode().unwrap()));
    let pages_id = doc.new_object_id();
    let mut sumber = Dictionary::new();
    let mut font_map = Dictionary::new();
    font_map.set("F1", Object::Reference(font_id));
    sumber.set("Font", Object::Dictionary(font_map));
    let mut halaman = Dictionary::new();
    halaman.set("Type", "Page");
    halaman.set("Parent", pages_id);
    halaman.set("Contents", Object::Reference(content_id));
    halaman.set("Resources", Object::Dictionary(sumber));
    let page_id = doc.add_object(Object::Dictionary(halaman));
    let mut pages = Dictionary::new();
    pages.set("Type", "Pages");
    pages.set("Kids", vec![Object::Reference(page_id)]);
    pages.set("Count", 1);
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let mut katalog = Dictionary::new();
    katalog.set("Type", "Catalog");
    katalog.set("Pages", Object::Reference(pages_id));
    let katalog_id = doc.add_object(Object::Dictionary(katalog));
    doc.trailer.set("Root", Object::Reference(katalog_id));
    let mut buf: Vec<u8> = Vec::new();
    doc.save_to(&mut buf).unwrap();
    buf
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

    #[test]
    fn pdf_type0_tounicode_terbaca() {
        let teks = ekstrak("pdf", &fixture_pdf_type0()).unwrap();
        assert!(teks.contains("HALO DUNIA"), "teks: {teks:?}");
        assert!(teks.contains("HA LO"), "teks: {teks:?}");
    }
}
