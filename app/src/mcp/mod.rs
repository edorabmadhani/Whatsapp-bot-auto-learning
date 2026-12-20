pub mod alat;

use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

pub type HasilAlat = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send>>;

/// Tingkat akses tool: menentukan cakupan yang dituntut dari pemanggil.
/// Token statis "baca" hanya Baca; "baca+ubah" (lama) semua tingkat.
/// Token OAuth: Baca←mcp:baca, Tulis←mcp:tulis, Hapus←mcp:hapus
/// (cakupan yang lebih tinggi mencakup yang lebih rendah).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tingkat {
    Baca,
    Tulis,
    Hapus,
}

impl Tingkat {
    pub fn cakupan_oauth(&self) -> &'static str {
        match self {
            Tingkat::Baca => crate::models::CAKUPAN_BACA,
            Tingkat::Tulis => crate::models::CAKUPAN_TULIS,
            Tingkat::Hapus => crate::models::CAKUPAN_HAPUS,
        }
    }
}

pub struct AlatDef {
    pub nama: &'static str,
    pub deskripsi: &'static str,
    pub tingkat: Tingkat,
    pub panggil: fn(Value) -> HasilAlat,
}

impl AlatDef {
    pub fn ubah(&self) -> bool {
        self.tingkat != Tingkat::Baca
    }
}

macro_rules! alat {
    ($nama:literal, $deskripsi:literal, $tingkat:expr, $modul:ident :: $fungsi:ident) => {
        AlatDef {
            nama: $nama,
            deskripsi: $deskripsi,
            tingkat: $tingkat,
            panggil: |arg| Box::pin(alat::$modul::$fungsi(arg)),
        }
    };
}

/// Daftar tool MCP: 23 tool awal (PRD §9.5 + pengetahuan/sinonim) ditambah
/// cakupan CRUD penuh semua fitur di `alat::crud` (perintah pemilik
/// 2026-12-05: MCP bisa Read, Edit, Delete semua fitur — pengecualian
/// lama §9.5 untuk nomor/pengaturan/mode dinyatakan tidak berlaku lagi
/// oleh pemilik; lihat docs/MCP.md).
pub fn daftar_alat() -> Vec<AlatDef> {
    let mut semua = vec![
        alat!(
            "ringkasan",
            "Ringkasan WaBotLearning hari ini (WIB), status nomor, report menunggu",
            Tingkat::Baca,
            ringkasan::panggil
        ),
        alat!(
            "daftar_nomor",
            "Daftar nomor WA (jalur, status; nomor tersamar)",
            Tingkat::Baca,
            lengkap::daftar_nomor
        ),
        alat!("daftar_usaha", "Daftar usaha", Tingkat::Baca, lengkap::daftar_usaha),
        alat!(
            "daftar_percakapan",
            "Daftar percakapan terakhir (kontak tersamar)",
            Tingkat::Baca,
            lengkap::daftar_percakapan
        ),
        alat!(
            "baca_percakapan",
            "Baca satu percakapan + pesan-pesannya (kontak tersamar)",
            Tingkat::Baca,
            lengkap::baca_percakapan
        ),
        alat!(
            "cari_bank",
            "Cari bank jawaban dari kata di pemicu/jawaban",
            Tingkat::Baca,
            lengkap::cari_bank
        ),
        alat!(
            "daftar_grup",
            "Daftar grup yang dikenal WaBotLearning",
            Tingkat::Baca,
            lengkap::daftar_grup
        ),
        alat!(
            "daftar_report",
            "Daftar report grup (bisa disaring status)",
            Tingkat::Baca,
            lengkap::daftar_report
        ),
        alat!(
            "baca_report",
            "Baca satu report grup",
            Tingkat::Baca,
            lengkap::baca_report
        ),
        alat!(
            "hasil_latihan",
            "Hasil sesi latihan & ujian terakhir",
            Tingkat::Baca,
            lengkap::hasil_latihan
        ),
        alat!(
            "kirim_balasan",
            "Kirim balasan ke percakapan lewat jalurnya (alasan wajib; jendela 24 jam official berlaku)",
            Tingkat::Tulis,
            lengkap::kirim_balasan
        ),
        alat!(
            "jeda_bot",
            "Jeda bot pada satu percakapan",
            Tingkat::Tulis,
            lengkap::jeda_bot
        ),
        alat!(
            "lanjutkan_bot",
            "Lanjutkan bot pada satu percakapan",
            Tingkat::Tulis,
            lengkap::lanjutkan_bot
        ),
        alat!(
            "ubah_bank",
            "Ubah satu entri bank jawaban",
            Tingkat::Tulis,
            lengkap::ubah_bank
        ),
        alat!(
            "tambah_bank",
            "Tambah entri bank jawaban baru",
            Tingkat::Tulis,
            lengkap::tambah_bank
        ),
        alat!(
            "setujui_report",
            "Setujui report dan posting ke grup (alasan wajib; satu-satunya jalur posting MCP)",
            Tingkat::Tulis,
            lengkap::setujui_report
        ),
        alat!(
            "tolak_report",
            "Tolak report (tidak pernah terposting)",
            Tingkat::Tulis,
            lengkap::tolak_report
        ),
        alat!(
            "mulai_latihan",
            "Mulai sesi latihan/ujian baru",
            Tingkat::Tulis,
            lengkap::mulai_latihan
        ),
        alat!(
            "pengetahuan_cari",
            "Cari potongan dokumen pengetahuan satu usaha (sinonim + typo toleran)",
            Tingkat::Baca,
            pengetahuan::pengetahuan_cari
        ),
        alat!(
            "sinonim_daftar",
            "Daftar grup sinonim (kamus dasar + per usaha bila usaha_id diberikan)",
            Tingkat::Baca,
            pengetahuan::sinonim_daftar
        ),
        alat!(
            "tambah_sinonim",
            "Tambah grup sinonim baru untuk satu usaha (alasan wajib)",
            Tingkat::Tulis,
            pengetahuan::tambah_sinonim
        ),
        alat!(
            "tambah_dokumen",
            "Tambah dokumen pengetahuan dari teks polos untuk satu usaha (alasan wajib)",
            Tingkat::Tulis,
            pengetahuan::tambah_dokumen
        ),
        alat!(
            "hapus_dokumen",
            "Hapus permanen satu dokumen pengetahuan + potongannya (alasan wajib)",
            Tingkat::Hapus,
            pengetahuan::hapus_dokumen
        ),
        alat!(
            "log_error_daftar",
            "Daftar log error terpusat (saring level/sumber/belum dibaca)",
            Tingkat::Baca,
            log_error::log_error_daftar
        ),
        alat!(
            "log_error_ambil",
            "Baca satu log error lengkap dengan konteksnya",
            Tingkat::Baca,
            log_error::log_error_ambil
        ),
        alat!(
            "tambah_bank_massal",
            "Tambah banyak entri bank jawaban sekaligus (maks 100/panggilan, sukses sebagian)",
            Tingkat::Tulis,
            massal::tambah_bank_massal
        ),
        alat!(
            "tambah_sinonim_massal",
            "Tambah banyak grup sinonim sekaligus (maks 100/panggilan, sukses sebagian)",
            Tingkat::Tulis,
            massal::tambah_sinonim_massal
        ),
        alat!(
            "tambah_fakta_massal",
            "Tambah banyak fakta sumber data sekaligus (maks 100/panggilan, sukses sebagian)",
            Tingkat::Tulis,
            massal::tambah_fakta_massal
        ),
        alat!(
            "impor_skenario_massal",
            "Impor massal skenario latihan (sesi) dari sistem lama — idempoten via id_sumber (maks 200/panggilan)",
            Tingkat::Tulis,
            massal::impor_skenario_massal
        ),
        alat!(
            "impor_riwayat_latihan_massal",
            "Impor massal riwayat pesan latihan per sesi (rujuk sesi via sesi_id_sumber) — idempoten (maks 200/panggilan)",
            Tingkat::Tulis,
            massal::impor_riwayat_latihan_massal
        ),
        alat!(
            "impor_nilai_ujian_massal",
            "Impor massal nilai ujian ke sesi yang sudah diimpor (rujuk via sesi_id_sumber) — idempoten (maks 200/panggilan)",
            Tingkat::Tulis,
            massal::impor_nilai_ujian_massal
        ),
        alat!(
            "impor_koreksi_massal",
            "Impor massal koreksi (usulan bank) dari sistem lama, status dipertahankan — idempoten (maks 200/panggilan)",
            Tingkat::Tulis,
            massal::impor_koreksi_massal
        ),
        alat!(
            "jadwal_latihan_daftar",
            "Daftar jadwal latihan 24 jam (sesi otomatis terjadwal)",
            Tingkat::Baca,
            jadwal::jadwal_latihan_daftar
        ),
        alat!(
            "jadwal_latihan_tambah",
            "Tambah jadwal latihan 24 jam: jenis interval (tiap N jam) atau harian (jam HH:MM WIB) (alasan wajib)",
            Tingkat::Tulis,
            jadwal::jadwal_latihan_tambah
        ),
        alat!(
            "jadwal_latihan_ubah",
            "Ubah jadwal latihan 24 jam (mode/topik/giliran/pola/aktif) (alasan wajib)",
            Tingkat::Tulis,
            jadwal::jadwal_latihan_ubah
        ),
        alat!(
            "jadwal_latihan_hapus",
            "Hapus permanen satu jadwal latihan 24 jam (alasan wajib)",
            Tingkat::Hapus,
            jadwal::jadwal_latihan_hapus
        ),
    ];
    semua.extend(alat::crud::daftar());
    if let Ok(ekstra) = TAMBAHAN.lock() {
        for a in ekstra.iter() {
            semua.push(AlatDef {
                nama: a.nama,
                deskripsi: a.deskripsi,
                tingkat: a.tingkat,
                panggil: a.panggil,
            });
        }
    }
    semua
}

static TAMBAHAN: Mutex<Vec<AlatDef>> = Mutex::new(Vec::new());

/// Dipakai test untuk mendaftarkan tool palsu.
pub fn daftar_alat_uji(alat: AlatDef) {
    if let Ok(mut ekstra) = TAMBAHAN.lock() {
        if !ekstra.iter().any(|a| a.nama == alat.nama) {
            ekstra.push(alat);
        }
    }
}

fn skema_untuk(nama: &str) -> Value {
    if let Some(s) = alat::crud::skema(nama) {
        return s;
    }
    fn angka(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "integer", "description": ket }))
    }
    fn teks(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "string", "description": ket }))
    }
    fn alasan() -> (&'static str, Value) {
        teks("alasan", "Alasan melakukan aksi ini (wajib, tercatat di jejak audit)")
    }
    let (mut props, mut wajib): (Vec<(&str, Value)>, Vec<&str>) = (Vec::new(), Vec::new());
    match nama {
        "baca_percakapan" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            wajib.push("percakapan_id");
        }
        "jeda_bot" | "lanjutkan_bot" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            props.push(alasan());
            wajib.extend(["percakapan_id", "alasan"]);
        }
        "kirim_balasan" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            props.push(teks("isi", "Isi balasan"));
            props.push(alasan());
            wajib.extend(["percakapan_id", "isi", "alasan"]);
        }
        "cari_bank" => {
            props.push(teks("kata", "Kata yang dicari"));
            props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            wajib.push("kata");
        }
        "daftar_percakapan" | "hasil_latihan" => {
            props.push(angka("batas", "Jumlah maksimum (bawaan 20)"));
            if nama == "hasil_latihan" {
                props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            }
        }
        "daftar_report" => {
            props.push(teks(
                "status",
                "Saring status: draf/menunggu/ditolak/terkirim/gagal (opsional)",
            ));
        }
        "baca_report" => {
            props.push(angka("report_id", "ID report"));
            wajib.push("report_id");
        }
        "setujui_report" | "tolak_report" => {
            props.push(angka("report_id", "ID report"));
            props.push(alasan());
            wajib.extend(["report_id", "alasan"]);
        }
        "tambah_bank" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("pemicu", "Pemicu bank"));
            props.push(teks("jawaban", "Jawaban bank"));
            props.push(teks("kata_unit", "Kata unit (opsional)"));
            props.push(alasan());
            wajib.extend(["usaha_id", "pemicu", "jawaban", "alasan"]);
        }
        "ubah_bank" => {
            props.push(angka("bank_id", "ID bank jawaban"));
            props.push(teks("pemicu", "Pemicu baru (opsional)"));
            props.push(teks("jawaban", "Jawaban baru (opsional)"));
            props.push(teks("kata_unit", "Kata unit baru (opsional)"));
            props.push(alasan());
            wajib.extend(["bank_id", "alasan"]);
        }
        "mulai_latihan" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("mode", "latihan atau ujian"));
            props.push(teks("topik", "Topik (opsional)"));
            props.push(alasan());
            wajib.extend(["usaha_id", "mode", "alasan"]);
        }
        "pengetahuan_cari" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("kueri", "Pertanyaan/kata kunci pencarian"));
            wajib.extend(["usaha_id", "kueri"]);
        }
        "sinonim_daftar" => {
            props.push(angka("usaha_id", "ID usaha (opsional; tanpa ini hanya kamus dasar)"));
        }
        "tambah_sinonim" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("label", "Label grup (kata utama)"));
            props.push((
                "kata",
                json!({ "type": "array", "items": { "type": "string" }, "description": "Kata/frasa setara (min 2)" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "label", "kata", "alasan"]);
        }
        "tambah_dokumen" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("nama", "Nama dokumen"));
            props.push(teks("isi", "Isi teks dokumen"));
            props.push(alasan());
            wajib.extend(["usaha_id", "nama", "isi", "alasan"]);
        }
        "hapus_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen pengetahuan"));
            props.push(alasan());
            wajib.extend(["dokumen_id", "alasan"]);
        }
        "log_error_daftar" => {
            props.push(teks("level", "Saring level: error/peringatan/info (opsional)"));
            props.push(teks(
                "sumber",
                "Saring sumber: api/worker/ai/mcp/gateway/pengetahuan/ekstrak/latihan/webhook/sistem (opsional)",
            ));
            props.push(angka("batas", "Jumlah maksimum (bawaan 20, maks 100)"));
            props.push((
                "hanya_belum_dibaca",
                json!({ "type": "boolean", "description": "Hanya yang belum dibaca (opsional)" }),
            ));
        }
        "log_error_ambil" => {
            props.push(angka("id", "ID log error"));
            wajib.push("id");
        }
        "tambah_bank_massal" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push((
                "entri",
                json!({ "type": "array", "items": { "type": "object" }, "description": "Entri bank: {pemicu, jawaban, kata_unit?, aktif?} — maks 100" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "entri", "alasan"]);
        }
        "tambah_sinonim_massal" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push((
                "grup",
                json!({ "type": "array", "items": { "type": "object" }, "description": "Grup sinonim: {label, kata: [min 2], varian_typo?} — maks 100" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "grup", "alasan"]);
        }
        "tambah_fakta_massal" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push((
                "entri",
                json!({ "type": "array", "items": { "type": "object" }, "description": "Fakta: {kunci, nilai, label?} — maks 100" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "entri", "alasan"]);
        }
        "jadwal_latihan_daftar" => {
            props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            props.push(angka("batas", "Jumlah maksimum (bawaan 20, maks 100)"));
        }
        "jadwal_latihan_tambah" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("mode", "latihan atau ujian (bawaan latihan)"));
            props.push(teks("topik", "Topik sesi (opsional)"));
            props.push(angka("jumlah_giliran", "Jumlah giliran 1–10 (bawaan 5)"));
            props.push(teks("jenis", "interval (tiap N jam) atau harian (jam HH:MM WIB)"));
            props.push(angka("interval_jam", "Untuk jenis interval: tiap berapa jam (1–24)"));
            props.push(teks("jam_harian", "Untuk jenis harian: jam terbit HH:MM WIB"));
            props.push((
                "aktif",
                json!({ "type": "boolean", "description": "Langsung aktif (bawaan true)" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "alasan"]);
        }
        "jadwal_latihan_ubah" => {
            props.push(angka("jadwal_id", "ID jadwal latihan"));
            props.push(teks("mode", "latihan atau ujian (opsional)"));
            props.push(teks("topik", "Topik baru (opsional)"));
            props.push(angka("jumlah_giliran", "Jumlah giliran 1–10 (opsional)"));
            props.push(teks("jenis", "interval atau harian (opsional)"));
            props.push(angka("interval_jam", "Untuk jenis interval: tiap berapa jam (1–24)"));
            props.push(teks("jam_harian", "Untuk jenis harian: jam terbit HH:MM WIB"));
            props.push((
                "aktif",
                json!({ "type": "boolean", "description": "Aktif/nonaktif (opsional)" }),
            ));
            props.push(alasan());
            wajib.extend(["jadwal_id", "alasan"]);
        }
        "jadwal_latihan_hapus" => {
            props.push(angka("jadwal_id", "ID jadwal latihan"));
            props.push(alasan());
            wajib.extend(["jadwal_id", "alasan"]);
        }
        "impor_skenario_massal"
        | "impor_riwayat_latihan_massal"
        | "impor_nilai_ujian_massal"
        | "impor_koreksi_massal" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("mode", "Duplikat: lewati (bawaan) atau timpa"));
            props.push((
                "items",
                json!({ "type": "array", "items": { "type": "object" }, "description": "Item impor (maks 200) — lihat deskripsi tool & docs/MCP.md untuk bentuk per tool" }),
            ));
            props.push(alasan());
            wajib.extend(["usaha_id", "items", "alasan"]);
        }
        _ => {}
    }
    let mut properties = json!({});
    for (k, v) in props {
        properties[k] = v;
    }
    let mut skema = json!({ "type": "object", "properties": properties });
    if !wajib.is_empty() {
        skema["required"] = json!(wajib);
    }
    skema
}

pub fn alat_json() -> Value {
    let daftar: Vec<Value> = daftar_alat()
        .iter()
        .map(|a| {
            json!({
                "name": a.nama,
                "description": a.deskripsi,
                "inputSchema": skema_untuk(a.nama),
            })
        })
        .collect();
    json!(daftar)
}
