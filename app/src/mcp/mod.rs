pub mod alat;

use serde_json::{Value, json};
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

pub type HasilAlat = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send>>;

pub struct AlatDef {
    pub nama: &'static str,
    pub deskripsi: &'static str,
    pub ubah: bool,
    pub panggil: fn(Value) -> HasilAlat,
}

macro_rules! alat {
    ($nama:literal, $deskripsi:literal, $ubah:expr, $modul:ident :: $fungsi:ident) => {
        AlatDef {
            nama: $nama,
            deskripsi: $deskripsi,
            ubah: $ubah,
            panggil: |arg| Box::pin(alat::$modul::$fungsi(arg)),
        }
    };
}

/// Daftar LENGKAP tool MCP PRD §9.5 (18 tool) + 5 tool pengetahuan &
/// sinonim (fase Pengetahuan): 23 tool. Pengecualian §9.5
/// (rahasia, tambah/hapus nomor, mode jalur/usaha, menyalakan auto-reply)
/// TIDAK ada di sini dan ditegakkan test `tools/list` eksak.
pub fn daftar_alat() -> Vec<AlatDef> {
    let mut semua = vec![
        alat!(
            "ringkasan",
            "Ringkasan ULTIWA hari ini (WIB), status nomor, report menunggu",
            false,
            ringkasan::panggil
        ),
        alat!(
            "daftar_nomor",
            "Daftar nomor WA (jalur, status; nomor tersamar)",
            false,
            lengkap::daftar_nomor
        ),
        alat!("daftar_usaha", "Daftar usaha", false, lengkap::daftar_usaha),
        alat!(
            "daftar_percakapan",
            "Daftar percakapan terakhir (kontak tersamar)",
            false,
            lengkap::daftar_percakapan
        ),
        alat!(
            "baca_percakapan",
            "Baca satu percakapan + pesan-pesannya (kontak tersamar)",
            false,
            lengkap::baca_percakapan
        ),
        alat!(
            "cari_bank",
            "Cari bank jawaban dari kata di pemicu/jawaban",
            false,
            lengkap::cari_bank
        ),
        alat!(
            "daftar_grup",
            "Daftar grup yang dikenal ULTIWA",
            false,
            lengkap::daftar_grup
        ),
        alat!(
            "daftar_report",
            "Daftar report grup (bisa disaring status)",
            false,
            lengkap::daftar_report
        ),
        alat!("baca_report", "Baca satu report grup", false, lengkap::baca_report),
        alat!(
            "hasil_latihan",
            "Hasil sesi latihan & ujian terakhir",
            false,
            lengkap::hasil_latihan
        ),
        alat!(
            "kirim_balasan",
            "Kirim balasan ke percakapan lewat jalurnya (alasan wajib; jendela 24 jam official berlaku)",
            true,
            lengkap::kirim_balasan
        ),
        alat!("jeda_bot", "Jeda bot pada satu percakapan", true, lengkap::jeda_bot),
        alat!(
            "lanjutkan_bot",
            "Lanjutkan bot pada satu percakapan",
            true,
            lengkap::lanjutkan_bot
        ),
        alat!("ubah_bank", "Ubah satu entri bank jawaban", true, lengkap::ubah_bank),
        alat!(
            "tambah_bank",
            "Tambah entri bank jawaban baru",
            true,
            lengkap::tambah_bank
        ),
        alat!(
            "setujui_report",
            "Setujui report dan posting ke grup (alasan wajib; satu-satunya jalur posting MCP)",
            true,
            lengkap::setujui_report
        ),
        alat!(
            "tolak_report",
            "Tolak report (tidak pernah terposting)",
            true,
            lengkap::tolak_report
        ),
        alat!(
            "mulai_latihan",
            "Mulai sesi latihan/ujian baru",
            true,
            lengkap::mulai_latihan
        ),
        alat!(
            "pengetahuan_cari",
            "Cari potongan dokumen pengetahuan satu usaha (sinonim + typo toleran)",
            false,
            pengetahuan::pengetahuan_cari
        ),
        alat!(
            "sinonim_daftar",
            "Daftar grup sinonim (kamus dasar + per usaha bila usaha_id diberikan)",
            false,
            pengetahuan::sinonim_daftar
        ),
        alat!(
            "tambah_sinonim",
            "Tambah grup sinonim baru untuk satu usaha (alasan wajib)",
            true,
            pengetahuan::tambah_sinonim
        ),
        alat!(
            "tambah_dokumen",
            "Tambah dokumen pengetahuan dari teks polos untuk satu usaha (alasan wajib)",
            true,
            pengetahuan::tambah_dokumen
        ),
        alat!(
            "hapus_dokumen",
            "Hapus permanen satu dokumen pengetahuan + potongannya (alasan wajib)",
            true,
            pengetahuan::hapus_dokumen
        ),
    ];
    if let Ok(ekstra) = TAMBAHAN.lock() {
        for a in ekstra.iter() {
            semua.push(AlatDef {
                nama: a.nama,
                deskripsi: a.deskripsi,
                ubah: a.ubah,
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
    fn angka(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "integer", "description": ket }))
    }
    fn teks(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "string", "description": ket }))
    }
    let (mut props, mut wajib): (Vec<(&str, Value)>, Vec<&str>) = (Vec::new(), Vec::new());
    match nama {
        "baca_percakapan" | "jeda_bot" | "lanjutkan_bot" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            wajib.push("percakapan_id");
        }
        "kirim_balasan" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            props.push(teks("isi", "Isi balasan"));
            props.push(teks("alasan", "Alasan mengirim (wajib, tercatat di jejak audit)"));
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
        "baca_report" | "tolak_report" => {
            props.push(angka("report_id", "ID report"));
            wajib.push("report_id");
        }
        "setujui_report" => {
            props.push(angka("report_id", "ID report"));
            props.push(teks(
                "alasan",
                "Alasan menyetujui & memposting (wajib, tercatat di jejak audit)",
            ));
            wajib.extend(["report_id", "alasan"]);
        }
        "tambah_bank" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("pemicu", "Pemicu bank"));
            props.push(teks("jawaban", "Jawaban bank"));
            props.push(teks("kata_unit", "Kata unit (opsional)"));
            wajib.extend(["usaha_id", "pemicu", "jawaban"]);
        }
        "ubah_bank" => {
            props.push(angka("bank_id", "ID bank jawaban"));
            props.push(teks("pemicu", "Pemicu baru (opsional)"));
            props.push(teks("jawaban", "Jawaban baru (opsional)"));
            props.push(teks("kata_unit", "Kata unit baru (opsional)"));
            wajib.push("bank_id");
        }
        "mulai_latihan" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("mode", "latihan atau ujian"));
            props.push(teks("topik", "Topik (opsional)"));
            wajib.extend(["usaha_id", "mode"]);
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
            props.push(teks("alasan", "Alasan menambah (wajib, tercatat di jejak audit)"));
            wajib.extend(["usaha_id", "label", "kata", "alasan"]);
        }
        "tambah_dokumen" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("nama", "Nama dokumen"));
            props.push(teks("isi", "Isi teks dokumen"));
            props.push(teks("alasan", "Alasan menambah (wajib, tercatat di jejak audit)"));
            wajib.extend(["usaha_id", "nama", "isi", "alasan"]);
        }
        "hapus_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen pengetahuan"));
            props.push(teks("alasan", "Alasan menghapus (wajib, tercatat di jejak audit)"));
            wajib.extend(["dokumen_id", "alasan"]);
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
