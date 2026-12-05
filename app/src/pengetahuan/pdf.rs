//! Ekstraktor teks PDF sendiri, di atas parser objek lopdf.
//!
//! Kenapa tidak `Document::extract_text` bawaan lopdf 0.34? Fungsi itu
//! mengurai encoding SEMUA font halaman lebih dulu dan menyerah total
//! (Err) bila satu font pun gagal — parser CMap-nya menolak blok
//! `0 beginbfrange` kosong yang sah menurut spesifikasi. PDF laporan
//! Google Forms (font Type0 + ToUnicode) selalu mengandung blok itu,
//! jadi dokumen yang sebenarnya terbaca bersih oleh pdftotext justru
//! ditandai gagal. Di sini dekode dilakukan per font dengan fallback
//! berlapis: satu font rusak tidak membunuh dokumen.
//!
//! Cakupan: operator Tj/TJ/'/" dengan string literal maupun heksadesimal;
//! font Type0/CID dengan peta ToUnicode (bfchar + bfrange, termasuk
//! bentuk array dan blok kosong) dan lebar kode dari codespacerange;
//! font sederhana dengan tabel Standard/MacRoman/WinAnsi/PDFDoc;
//! fallback Identity (kode 2-byte dibaca sebagai titik kode UTF-16BE)
//! untuk Type0 tanpa ToUnicode.

use std::collections::HashMap;

use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object};

/// Hasil ekstraksi + statistik untuk alasan gagal yang spesifik.
pub struct HasilPdf {
    pub teks: String,
    /// Jumlah operator penampil teks (Tj/TJ/'/") yang ditemui.
    pub operator_teks: usize,
    /// Jumlah kode glyph yang tidak ada di peta font-nya.
    pub kode_tak_terdekode: usize,
}

// ---------- Peta ToUnicode (CMap) ----------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Heks(Vec<u8>),
    Literal(Vec<u8>),
    Nama(String),
    Kata(String),
    BukaKurung,
    TutupKurung,
}

fn tokenisasi_cmap(teks: &str) -> Vec<Token> {
    let b = teks.as_bytes();
    let mut token = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            c if c.is_ascii_whitespace() => i += 1,
            b'%' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'<' if i + 1 < b.len() && b[i + 1] == b'<' => i += 2, // << abaikan
            b'>' => i += 1,                                        // > atau >> abaikan
            b'<' => {
                let mulai = i + 1;
                let mut j = mulai;
                while j < b.len() && b[j] != b'>' {
                    j += 1;
                }
                let heks: Vec<u8> = b[mulai..j]
                    .iter()
                    .copied()
                    .filter(|c| !c.is_ascii_whitespace())
                    .collect();
                let mut bytes = Vec::with_capacity(heks.len() / 2 + 1);
                let mut k = 0;
                while k + 1 < heks.len() {
                    if let (Some(a), Some(d)) = (nilai_heks(heks[k]), nilai_heks(heks[k + 1])) {
                        bytes.push(a * 16 + d);
                    }
                    k += 2;
                }
                if k < heks.len() {
                    if let Some(a) = nilai_heks(heks[k]) {
                        bytes.push(a * 16);
                    }
                }
                token.push(Token::Heks(bytes));
                i = j + 1;
            }
            b'(' => {
                let mut j = i + 1;
                let mut dalam = 1;
                let mut isi = Vec::new();
                while j < b.len() && dalam > 0 {
                    match b[j] {
                        b'\\' if j + 1 < b.len() => {
                            isi.push(b[j + 1]);
                            j += 2;
                        }
                        b'(' => {
                            dalam += 1;
                            isi.push(b[j]);
                            j += 1;
                        }
                        b')' => {
                            dalam -= 1;
                            if dalam > 0 {
                                isi.push(b[j]);
                            }
                            j += 1;
                        }
                        c => {
                            isi.push(c);
                            j += 1;
                        }
                    }
                }
                token.push(Token::Literal(isi));
                i = j;
            }
            b'[' => {
                token.push(Token::BukaKurung);
                i += 1;
            }
            b']' => {
                token.push(Token::TutupKurung);
                i += 1;
            }
            b'/' => {
                let mulai = i + 1;
                let mut j = mulai;
                while j < b.len() && !b[j].is_ascii_whitespace() && !b"<>()[]{}/%".contains(&b[j]) {
                    j += 1;
                }
                token.push(Token::Nama(String::from_utf8_lossy(&b[mulai..j]).into_owned()));
                i = j;
            }
            _ => {
                let mulai = i;
                let mut j = i;
                while j < b.len() && !b[j].is_ascii_whitespace() && !b"<>()[]{}/%".contains(&b[j]) {
                    j += 1;
                }
                if j == mulai {
                    i += 1;
                } else {
                    token.push(Token::Kata(String::from_utf8_lossy(&b[mulai..j]).into_owned()));
                    i = j;
                }
            }
        }
    }
    token
}

fn nilai_heks(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Nilai kode dari byte heksadesimal (big-endian).
fn kode_dari(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0u32, |acc, &b| (acc << 8) | b as u32)
}

/// String tujuan CMap (UTF-16BE, boleh banyak titik kode / ligatur).
fn unicode_dari(bytes: &[u8]) -> String {
    if bytes.len() % 2 == 1 {
        // Ganjil: bukan UTF-16BE — perlakukan sebagai byte Latin-1.
        return bytes.iter().map(|&b| b as char).collect();
    }
    let unit: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| (c[0] as u16) << 8 | c[1] as u16)
        .collect();
    char::decode_utf16(unit.iter().copied())
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Tambah bilangan pada unit UTF-16 terakhir (semantik increment bfrange).
fn tambah_unit(teks: &str, n: u32) -> String {
    let mut unit: Vec<u16> = teks.encode_utf16().collect();
    if let Some(terakhir) = unit.last_mut() {
        *terakhir = terakhir.wrapping_add(n as u16);
    }
    String::from_utf16_lossy(&unit)
}

/// Peta dekode satu font.
#[derive(Default)]
struct PetaFont {
    /// (awal, akhir, panjang byte) dari begincodespacerange.
    rentang_kode: Vec<(u32, u32, usize)>,
    /// kode → teks unicode.
    peta: HashMap<u32, String>,
    /// Panjang kode bawaan bila rentang tidak cocok (2 untuk Type0).
    lebar_bawaan: usize,
}

impl PetaFont {
    fn panjang_kode(&self, bytes: &[u8], pos: usize) -> usize {
        let sisa = bytes.len() - pos;
        let mut kandidat: Vec<usize> = self.rentang_kode.iter().map(|r| r.2).collect();
        kandidat.sort_unstable_by(|a, b| b.cmp(a));
        kandidat.dedup();
        for lebar in kandidat {
            if lebar == 0 || lebar > sisa || lebar > 4 {
                continue;
            }
            let kode = kode_dari(&bytes[pos..pos + lebar]);
            if self
                .rentang_kode
                .iter()
                .any(|&(lo, hi, l)| l == lebar && kode >= lo && kode <= hi)
            {
                return lebar;
            }
        }
        self.lebar_bawaan.min(sisa.max(1))
    }

    /// Dekode satu string konten; mengembalikan (teks, jumlah kode tak terpetakan).
    fn dekode(&self, bytes: &[u8]) -> (String, usize) {
        let mut teks = String::new();
        let mut tak_terpetakan = 0usize;
        let mut pos = 0;
        while pos < bytes.len() {
            let lebar = self.panjang_kode(bytes, pos).max(1);
            let akhir = (pos + lebar).min(bytes.len());
            let kode = kode_dari(&bytes[pos..akhir]);
            match self.peta.get(&kode) {
                Some(u) => teks.push_str(u),
                None => tak_terpetakan += 1,
            }
            pos = akhir;
        }
        (teks, tak_terpetakan)
    }
}

/// Urai aliran ToUnicode CMap menjadi PetaFont. Toleran: blok kosong
/// (`0 beginbfrange`), banyak blok, bfrange bentuk array, tujuan nama
/// (diabaikan — jarang dan tak terpetakan lebih jujur daripada salah).
fn uraikan_cmap(teks: &str, lebar_bawaan: usize) -> PetaFont {
    let token = tokenisasi_cmap(teks);
    let mut peta = PetaFont {
        lebar_bawaan,
        ..Default::default()
    };
    let mut i = 0;
    fn kata<'a>(t: &'a Token) -> Option<&'a str> {
        match t {
            Token::Kata(s) => Some(s.as_str()),
            _ => None,
        }
    }
    while i < token.len() {
        match kata(&token[i]) {
            Some("begincodespacerange") => {
                i += 1;
                while i + 1 < token.len() && kata(&token[i]) != Some("endcodespacerange") {
                    if let (Token::Heks(a), Token::Heks(b)) = (&token[i], &token[i + 1]) {
                        peta.rentang_kode.push((kode_dari(a), kode_dari(b), a.len().max(1)));
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            Some("beginbfchar") => {
                i += 1;
                while i + 1 < token.len() && kata(&token[i]) != Some("endbfchar") {
                    if let Token::Heks(src) = &token[i] {
                        let kode = kode_dari(src);
                        match &token[i + 1] {
                            Token::Heks(dst) | Token::Literal(dst) => {
                                peta.peta.insert(kode, unicode_dari(dst));
                                i += 2;
                            }
                            _ => i += 1,
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            Some("beginbfrange") => {
                i += 1;
                while i < token.len() && kata(&token[i]) != Some("endbfrange") {
                    if let (Token::Heks(lo_b), Token::Heks(hi_b)) = (&token[i], &token[i + 1]) {
                        let (lo, hi) = (kode_dari(lo_b), kode_dari(hi_b));
                        match token.get(i + 2) {
                            Some(Token::Heks(dst)) => {
                                let dasar = unicode_dari(dst);
                                for (geser, kode) in (lo..=hi).enumerate() {
                                    peta.peta.insert(kode, tambah_unit(&dasar, geser as u32));
                                }
                                i += 3;
                            }
                            Some(Token::BukaKurung) => {
                                let mut kode = lo;
                                let mut j = i + 3;
                                while j < token.len() && token[j] != Token::TutupKurung {
                                    match &token[j] {
                                        Token::Heks(dst) | Token::Literal(dst) => {
                                            peta.peta.insert(kode, unicode_dari(dst));
                                            kode += 1;
                                        }
                                        _ => {}
                                    }
                                    j += 1;
                                }
                                i = j + 1;
                            }
                            _ => i += 1,
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            _ => i += 1,
        }
    }
    peta
}

// ---------- Dekode font ----------

enum Dekoder {
    /// Font CID/Type0 atau sederhana dengan peta ToUnicode.
    Peta(PetaFont),
    /// Font sederhana: byte → teks lewat tabel yang dibangun dari
    /// encoding font itu sendiri (atau WinAnsi sebagai cadangan).
    Tabel(HashMap<u8, String>),
    /// Type0 tanpa ToUnicode: kode 2-byte sebagai titik kode (Identity-H).
    Identitas,
}

impl Dekoder {
    fn dekode(&self, bytes: &[u8]) -> (String, usize) {
        match self {
            Dekoder::Peta(p) => p.dekode(bytes),
            Dekoder::Tabel(tabel) => {
                let mut teks = String::new();
                let mut tak = 0usize;
                for b in bytes {
                    match tabel.get(b) {
                        Some(s) => teks.push_str(s),
                        None => tak += 1,
                    }
                }
                (teks, tak)
            }
            Dekoder::Identitas => {
                let mut teks = String::new();
                let mut tak = 0usize;
                for pasang in bytes.chunks_exact(2) {
                    let kode = (pasang[0] as u32) << 8 | pasang[1] as u32;
                    match char::from_u32(kode) {
                        Some(c) if kode >= 0x20 => teks.push(c),
                        _ => tak += 1,
                    }
                }
                (teks, tak)
            }
        }
    }
}

/// Dekode WinAnsi manual (cadangan terakhir font sederhana): ASCII apa
/// adanya, 0xA0–0xFF mengikuti Latin-1, 0x80–0x9F tanda khusus WinAnsi.
fn dekode_winansi(bytes: &[u8]) -> String {
    const KHUSUS: [Option<char>; 32] = [
        Some('\u{20AC}'),
        None,
        Some('\u{201A}'),
        Some('\u{0192}'),
        Some('\u{201E}'),
        Some('\u{2026}'),
        Some('\u{2020}'),
        Some('\u{2021}'),
        Some('\u{02C6}'),
        Some('\u{2030}'),
        Some('\u{0160}'),
        Some('\u{2039}'),
        Some('\u{0152}'),
        None,
        Some('\u{017D}'),
        None,
        None,
        Some('\u{2018}'),
        Some('\u{2019}'),
        Some('\u{201C}'),
        Some('\u{201D}'),
        Some('\u{2022}'),
        Some('\u{2013}'),
        Some('\u{2014}'),
        Some('\u{02DC}'),
        Some('\u{2122}'),
        Some('\u{0161}'),
        Some('\u{203A}'),
        Some('\u{0153}'),
        None,
        Some('\u{017E}'),
        Some('\u{0178}'),
    ];
    let mut teks = String::new();
    for &b in bytes {
        match b {
            0x80..=0x9F => {
                if let Some(c) = KHUSUS[(b - 0x80) as usize] {
                    teks.push(c);
                }
            }
            _ => teks.push(b as char),
        }
    }
    teks
}

/// Tabel byte→teks untuk font sederhana: utamakan encoding bawaan font
/// lewat API publik lopdf (per font — kegagalannya tidak menular), dengan
/// WinAnsi manual sebagai cadangan bila tabelnya kosong.
fn tabel_font_sederhana(doc: &Document, font: &Dictionary) -> HashMap<u8, String> {
    let mut tabel = HashMap::new();
    if let Ok(encoding) = font.get_font_encoding(doc) {
        for b in 0u8..=255 {
            if let Ok(s) = Document::decode_text(&encoding, &[b]) {
                if !s.is_empty() {
                    tabel.insert(b, s);
                }
            }
        }
    }
    if tabel.len() < 32 {
        tabel.clear();
        for b in 0u8..=255 {
            let s = dekode_winansi(&[b]);
            if !s.is_empty() {
                tabel.insert(b, s);
            }
        }
    }
    tabel
}

fn aliran_tounicode(doc: &Document, font: &Dictionary) -> Option<Vec<u8>> {
    let objek = font.get(b"ToUnicode").ok()?;
    let stream = match objek {
        Object::Stream(s) => Some(s.clone()),
        Object::Reference(id) => doc.get_object(*id).ok()?.as_stream().ok().cloned(),
        _ => None,
    }?;
    // get_plain_content, BUKAN decompressed_content: yang terakhir
    // mengembalikan Vec kosong untuk stream tanpa filter.
    stream.get_plain_content().ok()
}

fn dekoder_font(doc: &Document, font: &Dictionary) -> Dekoder {
    let subtipe = font
        .get(b"Subtype")
        .ok()
        .and_then(|o| o.as_name().ok())
        .unwrap_or(b"".as_slice());
    let type0 = subtipe == b"Type0";
    if let Some(cmap_bytes) = aliran_tounicode(doc, font) {
        let teks = String::from_utf8_lossy(&cmap_bytes).into_owned();
        let peta = uraikan_cmap(&teks, if type0 { 2 } else { 1 });
        if !peta.peta.is_empty() {
            return Dekoder::Peta(peta);
        }
    }
    if type0 {
        return Dekoder::Identitas;
    }
    Dekoder::Tabel(tabel_font_sederhana(doc, font))
}

// ---------- Penelusuran konten ----------

fn angka(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn tambah_baris(teks: &mut String) {
    if !teks.is_empty() && !teks.ends_with('\n') {
        teks.push('\n');
    }
}

fn tambah_spasi(teks: &mut String) {
    if !teks.is_empty() && !teks.ends_with([' ', '\n']) {
        teks.push(' ');
    }
}

/// Ekstrak teks dari dokumen PDF yang sudah dibuka lopdf.
pub fn ekstrak_teks(doc: &Document) -> HasilPdf {
    let mut hasil = HasilPdf {
        teks: String::new(),
        operator_teks: 0,
        kode_tak_terdekode: 0,
    };
    let mut halaman: Vec<u32> = doc.get_pages().keys().copied().collect();
    halaman.sort_unstable();
    let peta_halaman = doc.get_pages();
    for nomor in halaman {
        let Some(&page_id) = peta_halaman.get(&nomor) else {
            continue;
        };
        let font_halaman = doc.get_page_fonts(page_id).unwrap_or_default();
        let mut dekoder: HashMap<Vec<u8>, Dekoder> = HashMap::new();
        for (nama, font) in &font_halaman {
            dekoder.insert(nama.clone(), dekoder_font(doc, font));
        }
        let Ok(isi) = doc.get_page_content(page_id) else {
            continue;
        };
        let Ok(konten) = Content::decode(&isi) else { continue };
        let mut aktif: Option<&Dekoder> = None;
        // Posisi vertikal baris terakhir (untuk Tm): sebagian pembangkit
        // PDF menempatkan tiap glyph dengan Tm/Td pada baris yang sama —
        // baris hanya putus bila y benar-benar berubah.
        let mut y_baris: Option<f32> = None;
        for op in &konten.operations {
            match op.operator.as_ref() {
                "Tf" => {
                    if let Some(Object::Name(nama)) = op.operands.first() {
                        aktif = dekoder.get(nama.as_slice());
                    }
                }
                "Tj" | "'" | "\"" => {
                    if op.operator != "Tj" {
                        tambah_baris(&mut hasil.teks);
                    }
                    hasil.operator_teks += 1;
                    if let (Some(dek), Some(Object::String(bytes, _))) = (aktif, op.operands.first()) {
                        let (t, tak) = dek.dekode(bytes);
                        hasil.teks.push_str(&t);
                        hasil.kode_tak_terdekode += tak;
                    }
                }
                "TJ" => {
                    hasil.operator_teks += 1;
                    if let (Some(dek), Some(Object::Array(elemen))) = (aktif, op.operands.first()) {
                        for el in elemen {
                            match el {
                                Object::String(bytes, _) => {
                                    let (t, tak) = dek.dekode(bytes);
                                    hasil.teks.push_str(&t);
                                    hasil.kode_tak_terdekode += tak;
                                }
                                Object::Integer(n) if *n < -100 => tambah_spasi(&mut hasil.teks),
                                Object::Real(n) if *n < -100.0 => tambah_spasi(&mut hasil.teks),
                                _ => {}
                            }
                        }
                    }
                }
                // Td/TD: gerak vertikal (ty != 0) = baris baru; gerak
                // horizontal murni (ty == 0) adalah cara sebagian
                // pembangkit menempatkan glyph sebaris — bukan baris baru.
                "Td" | "TD" => {
                    let ty = op.operands.get(1).and_then(angka).unwrap_or(0.0);
                    if ty != 0.0 {
                        tambah_baris(&mut hasil.teks);
                        y_baris = None;
                    }
                }
                "T*" => {
                    tambah_baris(&mut hasil.teks);
                    y_baris = None;
                }
                "Tm" => {
                    let y_baru = op.operands.get(5).and_then(angka);
                    if let (Some(lama), Some(baru)) = (y_baris, y_baru) {
                        if (baru - lama).abs() > 0.5 {
                            tambah_baris(&mut hasil.teks);
                        }
                    }
                    if y_baru.is_some() {
                        y_baris = y_baru;
                    }
                }
                "ET" => {
                    tambah_baris(&mut hasil.teks);
                    y_baris = None;
                }
                _ => {}
            }
        }
        tambah_baris(&mut hasil.teks);
    }
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMAP_CONTOH: &str = "/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Adobe-Identity-UCS def
/CMapType 2 def
1 begincodespacerange
<0000> <FFFF>
endcodespacerange
0 beginbfrange
endbfrange
1 beginbfchar
<0004> <0020>
endbfchar
2 beginbfrange
<0009> <000a> <0025>
<0025> <0027> [<0041> <0042> <0043>]
endbfrange
endcmap
end
end";

    #[test]
    fn cmap_blok_kosong_dan_bentuk_array() {
        let peta = uraikan_cmap(CMAP_CONTOH, 2);
        assert_eq!(peta.peta.get(&0x0004).map(String::as_str), Some(" "));
        assert_eq!(peta.peta.get(&0x0009).map(String::as_str), Some("%"));
        assert_eq!(peta.peta.get(&0x000a).map(String::as_str), Some("&"));
        assert_eq!(peta.peta.get(&0x0025).map(String::as_str), Some("A"));
        assert_eq!(peta.peta.get(&0x0027).map(String::as_str), Some("C"));
        // <48 65> = "He" (dua titik kode dalam satu tujuan).
        let (teks, tak) = {
            let mut p = PetaFont {
                lebar_bawaan: 2,
                ..Default::default()
            };
            p.rentang_kode.push((0, 0xFFFF, 2));
            p.peta.insert(0x0001, "He".to_owned());
            p.peta.insert(0x0002, "llo".to_owned());
            p.dekode(&[0, 1, 0, 2])
        };
        assert_eq!(teks, "Hello");
        assert_eq!(tak, 0);
    }
}
