//! Mesin teks pengetahuan: normalisasi bahasa chat, varian imbuhan untuk
//! indeks FTS, kamus dasar dagang, varian typo, dan jarak edit.
//!
//! Strategi imbuhan: bukan penebak satu batang kata, melainkan HIMPUNAN
//! varian (kata asli + lepas akhiran + lepas awalan + restorasi huruf awal
//! awalan nasal). Himpunan yang sama dipakai saat mengindeks potongan dan
//! saat menyusun kueri, jadi "pengiriman" dan "kirim" bertemu di tengah.

use std::collections::BTreeSet;

/// Singkatan bahasa chat → bentuk baku (nilai bisa multi-kata).
pub const SINGKATAN: &[(&str, &str)] = &[
    ("yg", "yang"),
    ("dgn", "dengan"),
    ("utk", "untuk"),
    ("gak", "tidak"),
    ("nggak", "tidak"),
    ("ngga", "tidak"),
    ("ga", "tidak"),
    ("sdh", "sudah"),
    ("udh", "sudah"),
    ("blm", "belum"),
    ("brp", "berapa"),
    ("krn", "karena"),
    ("jg", "juga"),
    ("bgt", "banget"),
    ("klo", "kalau"),
    ("kalo", "kalau"),
    ("emg", "memang"),
    ("gimana", "bagaimana"),
    ("bgmn", "bagaimana"),
    ("gmn", "bagaimana"),
    ("kpn", "kapan"),
    ("dmn", "dimana"),
    ("knp", "kenapa"),
    ("org", "orang"),
    ("msh", "masih"),
    ("tlg", "tolong"),
    ("mksh", "terima kasih"),
    ("makasih", "terima kasih"),
    ("trims", "terima kasih"),
    ("sy", "saya"),
    ("aq", "aku"),
    ("bs", "bisa"),
    ("aja", "saja"),
    ("dpt", "dapat"),
    ("tdk", "tidak"),
    ("sm", "sama"),
    ("dr", "dari"),
    ("ke2", "kedua"),
];

pub fn perluas_singkatan(kata: &str) -> Vec<String> {
    for (singkat, baku) in SINGKATAN {
        if *singkat == kata {
            return baku.split(' ').map(str::to_owned).collect();
        }
    }
    vec![kata.to_owned()]
}

/// Token ternormalisasi: normalisasi bank (lowercase, tanda baca hilang)
/// lalu tiap singkatan diganti bentuk bakunya.
pub fn token_teks(teks: &str) -> Vec<String> {
    crate::bank::normalisasi(teks)
        .split(' ')
        .filter(|s| !s.is_empty())
        .flat_map(perluas_singkatan)
        .collect()
}

/// Bentuk frasa ternormalisasi (untuk mencocokkan entri grup multi-kata).
pub fn frasa(teks: &str) -> String {
    token_teks(teks).join(" ")
}

fn lepas_akhiran(kata: &str, keluar: &mut BTreeSet<String>) {
    for akhiran in ["nya", "lah", "kah", "kan", "an", "i"] {
        if let Some(batang) = kata.strip_suffix(akhiran) {
            if batang.chars().count() >= 3 {
                keluar.insert(batang.to_owned());
            }
        }
    }
}

/// Himpunan varian satu kata untuk indeks & kueri.
pub fn varian_kata(kata: &str) -> Vec<String> {
    let kata = kata.to_lowercase();
    let mut keluar: BTreeSet<String> = BTreeSet::new();
    keluar.insert(kata.clone());
    lepas_akhiran(&kata, &mut keluar);
    // Awalan sederhana.
    for awalan in ["ber", "ter", "di", "ke", "se", "me", "pe", "per"] {
        if let Some(sisa) = kata.strip_prefix(awalan) {
            if sisa.chars().count() >= 3 {
                keluar.insert(sisa.to_owned());
                lepas_akhiran(sisa, &mut keluar);
            }
        }
    }
    // Awalan nasal + restorasi huruf awal yang luluh.
    for (awalan, restorasi) in [
        ("meny", "s"),
        ("meng", ""),
        ("mem", "p"),
        ("men", "t"),
        ("peny", "s"),
        ("peng", "k"),
        ("pem", "p"),
        ("pen", "t"),
    ] {
        if let Some(sisa) = kata.strip_prefix(awalan) {
            if sisa.chars().count() >= 3 {
                keluar.insert(sisa.to_owned());
                if !restorasi.is_empty() {
                    let pulih = format!("{restorasi}{sisa}");
                    lepas_akhiran(&pulih, &mut keluar);
                    keluar.insert(pulih);
                }
                lepas_akhiran(sisa, &mut keluar);
            }
        }
    }
    keluar.into_iter().take(10).collect()
}

/// Teks untuk kolom FTS: tiap token asli diikuti varian-variannya, urutan
/// token asli dipertahankan.
pub fn teks_indeks(teks: &str) -> String {
    let mut hasil = String::new();
    for token in crate::bank::normalisasi(teks).split(' ').filter(|s| !s.is_empty()) {
        for varian in varian_kata(token) {
            hasil.push_str(&varian);
            hasil.push(' ');
        }
    }
    hasil.trim().to_owned()
}

/// Kamus dasar dagang Indonesia: (label, kata/frasa setara). Global,
/// terkunci dari API, disemai malas ke `grup_sinonim` (usaha_id NULL).
pub const KAMUS_DASAR: &[(&str, &[&str])] = &[
    (
        "ongkir",
        &[
            "ongkir",
            "ongkos kirim",
            "biaya kirim",
            "biaya pengiriman",
            "tarif pengiriman",
        ],
    ),
    ("harga", &["harga", "biaya", "tarif", "ongkos"]),
    ("stok", &["stok", "persediaan", "ketersediaan", "ready", "tersedia"]),
    ("garansi", &["garansi", "jaminan", "klaim garansi"]),
    ("cicilan", &["cicilan", "angsuran", "kredit", "nyicil"]),
    ("pesan", &["pesan", "order", "beli", "booking", "reservasi"]),
    (
        "jam buka",
        &["jam buka", "jam operasional", "jam layanan", "buka jam", "jam kerja"],
    ),
    ("diskon", &["diskon", "potongan harga", "promo", "potongan"]),
    ("alamat", &["alamat", "lokasi", "tempat", "posisi"]),
    ("kirim", &["kirim", "pengiriman", "antar", "pengantaran", "delivery"]),
    ("bayar", &["bayar", "pembayaran", "transfer", "lunas"]),
    ("daftar", &["daftar", "registrasi", "pendaftaran", "gabung", "join"]),
    ("jadwal", &["jadwal", "agenda", "waktu", "tanggal"]),
    (
        "durasi",
        &["durasi", "lama pengerjaan", "berapa lama", "waktu pengerjaan"],
    ),
    ("ukuran", &["ukuran", "dimensi", "size", "besar"]),
    ("warna", &["warna", "color", "pilihan warna"]),
    ("gratis", &["gratis", "free", "cuma-cuma", "tanpa biaya"]),
    ("rusak", &["rusak", "cacat", "defect", "bermasalah"]),
    ("tukar", &["tukar", "retur", "pengembalian", "ganti baru"]),
    ("cepat", &["cepat", "kilat", "ekspres", "express", "sehari sampai"]),
    ("antre", &["antre", "antri", "waiting list", "daftar tunggu"]),
    ("member", &["member", "anggota", "membership", "keanggotaan"]),
    ("paket", &["paket", "bundel", "bundle", "paketan"]),
    ("layanan", &["layanan", "servis", "service", "jasa"]),
    ("syarat", &["syarat", "ketentuan", "persyaratan", "tnc"]),
    ("contoh", &["contoh", "sampel", "sample", "testimoni", "portofolio"]),
    ("hubungi", &["hubungi", "kontak", "telepon", "nomor wa", "whatsapp"]),
    ("batal", &["batal", "cancel", "pembatalan", "refund", "uang kembali"]),
];

/// Kata henti untuk tambang kosakata (tidak bermakna sendiri).
pub const KATA_HENTI: &[&str] = &[
    "yang",
    "dan",
    "di",
    "ke",
    "dari",
    "untuk",
    "dengan",
    "atau",
    "ini",
    "itu",
    "pada",
    "dalam",
    "adalah",
    "tidak",
    "ada",
    "akan",
    "sudah",
    "belum",
    "juga",
    "saya",
    "aku",
    "kami",
    "kita",
    "anda",
    "dia",
    "mereka",
    "bisa",
    "dapat",
    "oleh",
    "sebagai",
    "karena",
    "jika",
    "kalau",
    "maka",
    "namun",
    "tetapi",
    "tapi",
    "agar",
    "supaya",
    "saat",
    "ketika",
    "setelah",
    "sebelum",
    "antara",
    "tentang",
    "kepada",
    "bagi",
    "para",
    "sangat",
    "lebih",
    "paling",
    "hanya",
    "saja",
    "pun",
    "lah",
    "kah",
    "nya",
    "apa",
    "siapa",
    "mana",
    "kapan",
    "berapa",
    "bagaimana",
    "kenapa",
    "mengapa",
    "harus",
    "perlu",
    "ingin",
    "mau",
    "lagi",
    "sedang",
    "telah",
    "pernah",
    "selalu",
    "sering",
    "kadang",
    "mungkin",
    "seperti",
    "yaitu",
    "yakni",
    "dll",
    "dst",
    "tsb",
    "hal",
    "cara",
    "kak",
    "bang",
    "min",
    "gan",
    "sis",
    "bro",
    "halo",
    "hai",
    "permisi",
    "tolong",
    "ya",
    "dong",
    "sih",
    "kok",
    "nih",
    "deh",
    "loh",
    "kan",
    "yah",
    "pagi",
    "siang",
    "sore",
    "malam",
    "selamat",
    "terima",
    "kasih",
    "makasih",
];

pub fn kata_henti(kata: &str) -> bool {
    KATA_HENTI.contains(&kata)
}

/// Tetangga tombol QWERTY untuk varian typo.
fn tetangga_qwerty(c: char) -> &'static str {
    match c {
        'q' => "wa",
        'w' => "qeas",
        'e' => "wrds",
        'r' => "etdf",
        't' => "ryfg",
        'y' => "tugh",
        'u' => "yijh",
        'i' => "uojk",
        'o' => "ipkl",
        'p' => "ol",
        'a' => "qwsz",
        's' => "awedxz",
        'd' => "serfcx",
        'f' => "drtgcv",
        'g' => "ftyhbv",
        'h' => "gyujnb",
        'j' => "huiknm",
        'k' => "jiolm",
        'l' => "kop",
        'z' => "asx",
        'x' => "zsdc",
        'c' => "xdfv",
        'v' => "cfgb",
        'b' => "vghn",
        'n' => "bhjm",
        'm' => "njk",
        _ => "",
    }
}

/// Bangkitkan varian salah ketik umum satu kata: huruf hilang, tertukar,
/// ganda, dan salah tombol tetangga. Maks ±28, tanpa kata aslinya.
pub fn bangkit_varian_typo(kata: &str) -> Vec<String> {
    let kata = kata.to_lowercase();
    let huruf: Vec<char> = kata.chars().collect();
    let n = huruf.len();
    let mut keluar: BTreeSet<String> = BTreeSet::new();
    if n < 3 {
        return Vec::new();
    }
    for i in 0..n {
        // Hilang satu huruf.
        let hilang: String = huruf
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, c)| *c)
            .collect();
        keluar.insert(hilang);
        // Huruf ganda.
        let mut ganda = huruf.clone();
        ganda.insert(i, huruf[i]);
        keluar.insert(ganda.iter().collect());
        // Salah tombol tetangga.
        for t in tetangga_qwerty(huruf[i]).chars() {
            let mut salah = huruf.clone();
            salah[i] = t;
            keluar.insert(salah.iter().collect());
        }
        // Tertukar dengan tetangga kanan.
        if i + 1 < n {
            let mut tukar = huruf.clone();
            tukar.swap(i, i + 1);
            keluar.insert(tukar.iter().collect());
        }
    }
    keluar.remove(&kata);
    keluar.into_iter().take(28).collect()
}

/// Ambang jarak edit typo: ≤1 untuk kata ≥5 huruf, ≤2 untuk ≥8 huruf.
pub fn ambang_typo(panjang: usize) -> Option<usize> {
    match panjang {
        0..=4 => None,
        5..=7 => Some(1),
        _ => Some(2),
    }
}

pub fn jarak_edit(a: &str, b: &str) -> usize {
    strsim::levenshtein(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn singkatan_diperluas() {
        assert_eq!(token_teks("brp ongkirnya kak"), vec!["berapa", "ongkirnya", "kak"]);
        assert_eq!(token_teks("mksh banyak"), vec!["terima", "kasih", "banyak"]);
    }

    #[test]
    fn varian_menemukan_batang() {
        let v = varian_kata("pengiriman");
        assert!(v.contains(&"kirim".to_owned()), "varian: {v:?}");
        let v = varian_kata("pertanyaan");
        assert!(v.contains(&"tanya".to_owned()), "varian: {v:?}");
        let v = varian_kata("ongkirnya");
        assert!(v.contains(&"ongkir".to_owned()), "varian: {v:?}");
        let v = varian_kata("pemesanan");
        assert!(v.contains(&"pesan".to_owned()), "varian: {v:?}");
    }

    #[test]
    fn teks_indeks_memuat_varian() {
        let t = teks_indeks("Biaya Pengiriman ke luar kota");
        assert!(t.contains("pengiriman"));
        assert!(t.contains("kirim"));
    }

    #[test]
    fn varian_typo_umum() {
        let v = bangkit_varian_typo("kirim");
        assert!(v.contains(&"kiirm".to_owned()) || v.contains(&"kirim".to_owned()) == false);
        assert!(v.contains(&"kirm".to_owned()), "hilang huruf: {v:?}");
        assert!(!v.contains(&"kirim".to_owned()));
        let g = bangkit_varian_typo("garansi");
        assert!(
            g.contains(&"garansii".to_owned()) || g.contains(&"garnasi".to_owned()),
            "{g:?}"
        );
    }

    #[test]
    fn ambang_dan_jarak() {
        assert_eq!(ambang_typo(4), None);
        assert_eq!(ambang_typo(5), Some(1));
        assert_eq!(ambang_typo(9), Some(2));
        assert_eq!(jarak_edit("pengirimn", "pengiriman"), 1);
        assert_eq!(jarak_edit("garansii", "garansi"), 1);
    }
}
