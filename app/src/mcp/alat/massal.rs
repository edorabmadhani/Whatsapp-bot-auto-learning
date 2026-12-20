//! Tool MCP massal (perintah pemilik 2026-12-05, kendala migrasi data):
//! tambah bank/sinonim/fakta berbanyak sekaligus + impor data latihan
//! dari sistem lama (skenario, riwayat, nilai ujian, koreksi OSC).
//!
//! Pola hasil: sukses sebagian — satu item rusak tidak menggagalkan batch.
//! Setiap panggilan menghasilkan SATU jejak handler (otomatis) plus SATU
//! baris jejak rincian di sini yang memuat peta id hasil (untuk impor:
//! id_sumber → id_baru) sebagai log migrasi yang bisa diaudit.
//!
//! Impor bersifat idempoten lewat kolom `id_sumber` (migrasi 0028):
//! mode "lewati" (bawaan) melewati duplikat, mode "timpa" memperbaruinya.

use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde_json::{Value, json};
use std::collections::HashMap;

use crate::models::{
    BankJawaban, FaktaSumberData, GrupSinonim, JejakMcp, PesanLatihan, SesiLatihan, Usaha, UsulanBank,
};
use crate::pengetahuan;

pub const BATAS_BANK: usize = 100;
pub const BATAS_SINONIM: usize = 100;
pub const BATAS_FAKTA: usize = 100;
pub const BATAS_IMPOR: usize = 200;

fn galat(pesan: &str) -> laravel::Error {
    laravel::Error::msg(pesan.to_owned())
}

fn arg_u64(arg: &Value, kunci: &str) -> laravel::Result<u64> {
    arg.get(kunci)
        .and_then(Value::as_u64)
        .ok_or_else(|| galat(&format!("argumen {kunci} wajib berupa angka")))
}

fn arg_str<'a>(arg: &'a Value, kunci: &str) -> Option<&'a str> {
    arg.get(kunci)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn wajib_alasan(arg: &Value) -> laravel::Result<()> {
    if arg_str(arg, "alasan").is_some() {
        Ok(())
    } else {
        Err(galat("argumen alasan wajib diisi untuk tool ini"))
    }
}

async fn wajib_usaha(usaha_id: u64) -> laravel::Result<Usaha> {
    Usaha::find(usaha_id)
        .await?
        .ok_or_else(|| galat("usaha tidak ditemukan"))
}

/// Ambil array item batch; menolak tegas bila bukan array / melebihi batas.
fn ambil_batch<'a>(arg: &'a Value, kunci: &str, batas: usize, nama_tool: &str) -> laravel::Result<&'a Vec<Value>> {
    let arr = arg
        .get(kunci)
        .and_then(Value::as_array)
        .ok_or_else(|| galat(&format!("argumen {kunci} wajib berupa array item")))?;
    if arr.len() > batas {
        return Err(galat(&format!(
            "{nama_tool}: maksimum {batas} item per panggilan, diterima {} — pecah menjadi beberapa panggilan",
            arr.len()
        )));
    }
    if arr.is_empty() {
        return Err(galat(&format!("argumen {kunci} tidak boleh kosong")));
    }
    Ok(arr)
}

fn mode_impor(arg: &Value) -> laravel::Result<bool> {
    // true = timpa, false = lewati (bawaan).
    match arg_str(arg, "mode") {
        None | Some("lewati") => Ok(false),
        Some("timpa") => Ok(true),
        Some(lain) => Err(galat(&format!("mode tidak dikenal: {lain} (pilihan: lewati, timpa)"))),
    }
}

fn sekarang() -> Timestamp {
    laravel::now().into()
}

fn waktu_item(item: &Value, kunci: &str) -> Option<Timestamp> {
    item.get(kunci)
        .and_then(Value::as_i64)
        .and_then(|d| Timestamp::from_second(d).ok())
}

/// Satu baris jejak rincian per panggilan massal: peta id hasil agar
/// migrasi bisa dilacak tanpa menulis satu jejak per item.
async fn catat_rincian(tool: &str, usaha_id: u64, ringkasan: &Value) {
    let mut teks = ringkasan.to_string();
    if teks.len() > 8000 {
        teks = teks.chars().take(8000).collect();
    }
    let _ = create!(JejakMcp {
        token_mcp_id: None,
        oauth_token_id: None,
        nama_token: "(rincian massal)",
        tool: tool,
        argumen: Some(format!("{{\"usaha_id\":{usaha_id},\"rincian\":{teks}}}").as_str()),
        hasil: "ok",
        waktu: laravel::now(),
    })
    .await;
}

fn hasil_gagal(indeks: usize, pesan: &str) -> Value {
    json!({ "indeks": indeks, "sukses": false, "galat": pesan })
}

// ---------------- Tambah bank massal ----------------

pub async fn tambah_bank_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let entri = ambil_batch(&arg, "entri", BATAS_BANK, "tambah_bank_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut id_baru: Vec<u64> = Vec::new();
    for (i, item) in entri.iter().enumerate() {
        let pemicu = arg_str(item, "pemicu");
        let jawaban = arg_str(item, "jawaban");
        let (Some(pemicu), Some(jawaban)) = (pemicu, jawaban) else {
            hasil.push(hasil_gagal(i, "pemicu dan jawaban wajib diisi"));
            continue;
        };
        let aktif = item.get("aktif").and_then(Value::as_bool).unwrap_or(true);
        match create!(BankJawaban {
            usaha_id: usaha_id,
            pemicu: pemicu,
            jawaban: jawaban,
            kata_unit: arg_str(item, "kata_unit"),
            aktif: aktif,
            dibuat_pada: laravel::now(),
        })
        .await
        {
            Ok(b) => {
                id_baru.push(b.id);
                hasil.push(json!({ "indeks": i, "sukses": true, "id_baru": b.id }));
            }
            Err(e) => hasil.push(hasil_gagal(i, &format!("gagal simpan: {e}"))),
        }
    }
    let sukses = id_baru.len();
    catat_rincian(
        "tambah_bank_massal",
        usaha_id,
        &json!({ "id_baru": id_baru, "sukses": sukses, "gagal": hasil.len() - sukses }),
    )
    .await;
    Ok(json!({
        "total": hasil.len(), "sukses": sukses, "gagal": hasil.len() - sukses,
        "hasil": hasil,
    }))
}

// ---------------- Tambah sinonim massal ----------------

fn kata_dari(item: &Value) -> Vec<String> {
    item.get("kata")
        .and_then(Value::as_array)
        .map(|arr| {
            let mut kata: Vec<String> = arr
                .iter()
                .filter_map(|k| k.as_str().map(str::trim).map(str::to_lowercase))
                .filter(|k| !k.is_empty())
                .collect();
            kata.dedup();
            kata
        })
        .unwrap_or_default()
}

pub async fn tambah_sinonim_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let grup = ambil_batch(&arg, "grup", BATAS_SINONIM, "tambah_sinonim_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut id_baru: Vec<u64> = Vec::new();
    for (i, item) in grup.iter().enumerate() {
        let Some(label) = arg_str(item, "label") else {
            hasil.push(hasil_gagal(i, "label wajib diisi"));
            continue;
        };
        let kata = kata_dari(item);
        if kata.len() < 2 {
            hasil.push(hasil_gagal(i, "kata wajib berisi minimal 2 kata/frasa setara"));
            continue;
        }
        let varian = item
            .get("varian_typo")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|k| k.as_str().map(str::trim).map(str::to_lowercase))
                    .filter(|k| !k.is_empty())
                    .collect::<Vec<_>>()
            })
            .filter(|v: &Vec<String>| !v.is_empty());
        let kata_json = serde_json::to_string(&kata).unwrap_or_else(|_| "[]".to_owned());
        let varian_json = varian.map(|v| serde_json::to_string(&v).unwrap_or_else(|_| "[]".to_owned()));
        match create!(GrupSinonim {
            usaha_id: Some(usaha_id),
            label: label,
            kata: kata_json.as_str(),
            varian_typo: varian_json.as_deref(),
            sumber: "manual",
            aktif: true,
            dibuat_pada: laravel::now(),
        })
        .await
        {
            Ok(g) => {
                id_baru.push(g.id);
                hasil.push(json!({ "indeks": i, "sukses": true, "id_baru": g.id }));
            }
            Err(e) => hasil.push(hasil_gagal(i, &format!("gagal simpan: {e}"))),
        }
    }
    if !id_baru.is_empty() {
        let _ = pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
    }
    let sukses = id_baru.len();
    catat_rincian(
        "tambah_sinonim_massal",
        usaha_id,
        &json!({ "id_baru": id_baru, "sukses": sukses, "gagal": hasil.len() - sukses }),
    )
    .await;
    Ok(json!({
        "total": hasil.len(), "sukses": sukses, "gagal": hasil.len() - sukses,
        "hasil": hasil,
    }))
}

// ---------------- Tambah fakta massal ----------------

pub async fn tambah_fakta_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let entri = ambil_batch(&arg, "entri", BATAS_FAKTA, "tambah_fakta_massal")?;
    let sumber = crate::sumber::ekstrak::sumber_internal(usaha_id).await?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut id_baru: Vec<u64> = Vec::new();
    for (i, item) in entri.iter().enumerate() {
        let Some(kunci) = arg_str(item, "kunci") else {
            hasil.push(hasil_gagal(i, "kunci wajib diisi"));
            continue;
        };
        let Some(nilai) = arg_str(item, "nilai") else {
            hasil.push(hasil_gagal(i, "nilai wajib diisi"));
            continue;
        };
        let ada = FaktaSumberData::query()
            .filter(FaktaSumberData::usaha_id.eq(usaha_id) & FaktaSumberData::kunci.eq(kunci))
            .first()
            .await?;
        if ada.is_some() {
            hasil.push(hasil_gagal(
                i,
                &format!("kunci \"{kunci}\" sudah dipakai fakta lain di usaha ini"),
            ));
            continue;
        }
        match create!(FaktaSumberData {
            usaha_id: usaha_id,
            sumber_data_id: sumber.id,
            kunci: kunci,
            label: arg_str(item, "label").unwrap_or(kunci),
            nilai: nilai,
            dokumen_id: None,
            potongan_id: None,
            kutipan_sumber: None,
            perlu_ditinjau: false,
            aktif: true,
            dibuat_pada: laravel::now(),
        })
        .await
        {
            Ok(f) => {
                id_baru.push(f.id);
                hasil.push(json!({ "indeks": i, "sukses": true, "id_baru": f.id }));
            }
            Err(e) => hasil.push(hasil_gagal(i, &format!("gagal simpan: {e}"))),
        }
    }
    let sukses = id_baru.len();
    catat_rincian(
        "tambah_fakta_massal",
        usaha_id,
        &json!({ "id_baru": id_baru, "sukses": sukses, "gagal": hasil.len() - sukses }),
    )
    .await;
    Ok(json!({
        "total": hasil.len(), "sukses": sukses, "gagal": hasil.len() - sukses,
        "hasil": hasil,
    }))
}

// ---------------- Impor latihan ----------------

async fn sesi_dari_sumber(usaha_id: u64, id_sumber: &str) -> laravel::Result<Option<SesiLatihan>> {
    SesiLatihan::query()
        .filter(SesiLatihan::usaha_id.eq(usaha_id) & SesiLatihan::id_sumber.eq(id_sumber))
        .first()
        .await
}

/// Resolusi sesi dari id_sumber dengan cache per panggilan (riwayat 200
/// item biasanya menunjuk segelintir sesi yang sama).
async fn resolusi_sesi(cache: &mut HashMap<String, Option<u64>>, usaha_id: u64, id_sumber: &str) -> Option<u64> {
    if let Some(v) = cache.get(id_sumber) {
        return *v;
    }
    let id = sesi_dari_sumber(usaha_id, id_sumber).await.ok().flatten().map(|s| s.id);
    cache.insert(id_sumber.to_owned(), id);
    id
}

fn hasil_impor(indeks: usize, id_sumber: Option<&str>, aksi: &str, id_baru: Option<u64>, galat: Option<&str>) -> Value {
    let mut v = json!({
        "indeks": indeks, "id_sumber": id_sumber, "aksi": aksi, "id_baru": id_baru,
    });
    if let Some(g) = galat {
        v["galat"] = json!(g);
    }
    v
}

struct RingkasanImpor {
    dibuat: usize,
    dilewati: usize,
    ditimpa: usize,
    gagal: usize,
}

impl RingkasanImpor {
    fn baru() -> Self {
        Self {
            dibuat: 0,
            dilewati: 0,
            ditimpa: 0,
            gagal: 0,
        }
    }
    fn catat(&mut self, aksi: &str) {
        match aksi {
            "dibuat" => self.dibuat += 1,
            "dilewati" => self.dilewati += 1,
            "ditumpa" => self.ditimpa += 1,
            _ => self.gagal += 1,
        }
    }
    fn json(&self, hasil: Vec<Value>) -> Value {
        json!({
            "total": hasil.len(), "dibuat": self.dibuat, "dilewati": self.dilewati,
            "ditumpa": self.ditimpa, "gagal": self.gagal, "hasil": hasil,
        })
    }
}

pub async fn impor_skenario_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let timpa = mode_impor(&arg)?;
    let items = ambil_batch(&arg, "items", BATAS_IMPOR, "impor_skenario_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut peta: Vec<Value> = Vec::new();
    let mut r = RingkasanImpor::baru();
    for (i, item) in items.iter().enumerate() {
        let Some(id_sumber) = arg_str(item, "id_sumber") else {
            r.catat("gagal");
            hasil.push(hasil_impor(i, None, "gagal", None, Some("id_sumber wajib diisi")));
            continue;
        };
        let mode = arg_str(item, "mode").unwrap_or("latihan");
        if mode != "latihan" && mode != "ujian" {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some("mode harus latihan atau ujian"),
            ));
            continue;
        }
        let status = arg_str(item, "status").unwrap_or("selesai");
        let topik = arg_str(item, "topik");
        let jumlah = item.get("jumlah_giliran").and_then(Value::as_i64).unwrap_or(5);
        let dibuat = waktu_item(item, "dibuat_pada");
        let selesai = waktu_item(item, "selesai_pada");

        match sesi_dari_sumber(usaha_id, id_sumber).await? {
            Some(s) if !timpa => {
                r.catat("dilewati");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": s.id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "dilewati", Some(s.id), None));
            }
            Some(mut s) => {
                let id = s.id;
                let _ = update!(s {
                    mode: mode,
                    topik: topik,
                    status: status,
                    jumlah_giliran: jumlah,
                    selesai_pada: selesai,
                })
                .await;
                r.catat("ditumpa");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "ditumpa", Some(id), None));
            }
            None => match create!(SesiLatihan {
                usaha_id: usaha_id,
                id_sumber: Some(id_sumber),
                mode: mode,
                topik: topik,
                status: status,
                jumlah_giliran: jumlah,
                dibuat_pada: dibuat.unwrap_or_else(sekarang),
                selesai_pada: selesai,
            })
            .await
            {
                Ok(s) => {
                    r.catat("dibuat");
                    peta.push(json!({ "id_sumber": id_sumber, "id_baru": s.id }));
                    hasil.push(hasil_impor(i, Some(id_sumber), "dibuat", Some(s.id), None));
                }
                Err(e) => {
                    r.catat("gagal");
                    hasil.push(hasil_impor(
                        i,
                        Some(id_sumber),
                        "gagal",
                        None,
                        Some(&format!("gagal simpan: {e}")),
                    ));
                }
            },
        }
    }
    catat_rincian("impor_skenario_massal", usaha_id, &json!({ "peta": peta })).await;
    Ok(r.json(hasil))
}

pub async fn impor_riwayat_latihan_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let timpa = mode_impor(&arg)?;
    let items = ambil_batch(&arg, "items", BATAS_IMPOR, "impor_riwayat_latihan_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut peta: Vec<Value> = Vec::new();
    let mut r = RingkasanImpor::baru();
    let mut cache: HashMap<String, Option<u64>> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        let id_sumber = arg_str(item, "id_sumber");
        let sesi_sumber = arg_str(item, "sesi_id_sumber");
        let (Some(id_sumber), Some(sesi_sumber)) = (id_sumber, sesi_sumber) else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                id_sumber,
                "gagal",
                None,
                Some("id_sumber dan sesi_id_sumber wajib diisi"),
            ));
            continue;
        };
        let Some(sesi_id) = resolusi_sesi(&mut cache, usaha_id, sesi_sumber).await else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some(&format!(
                    "sesi_id_sumber \"{sesi_sumber}\" tidak ditemukan — impor skenarionya dulu"
                )),
            ));
            continue;
        };
        let peran = arg_str(item, "peran").unwrap_or("");
        if !matches!(peran, "siswa" | "cs" | "juri") {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some("peran harus siswa, cs, atau juri"),
            ));
            continue;
        }
        let Some(isi) = arg_str(item, "isi") else {
            r.catat("gagal");
            hasil.push(hasil_impor(i, Some(id_sumber), "gagal", None, Some("isi wajib diisi")));
            continue;
        };
        let skor = item.get("skor_giliran").and_then(Value::as_f64);
        let waktu = waktu_item(item, "waktu").unwrap_or_else(sekarang);

        let ada = PesanLatihan::query()
            .filter(PesanLatihan::sesi_id.eq(sesi_id) & PesanLatihan::id_sumber.eq(id_sumber))
            .first()
            .await?;
        match ada {
            Some(p) if !timpa => {
                r.catat("dilewati");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": p.id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "dilewati", Some(p.id), None));
            }
            Some(mut p) => {
                let id = p.id;
                let _ = update!(p {
                    peran: peran,
                    isi: isi,
                    skor_giliran: skor,
                    waktu: waktu,
                })
                .await;
                r.catat("ditumpa");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "ditumpa", Some(id), None));
            }
            None => match create!(PesanLatihan {
                sesi_id: sesi_id,
                id_sumber: Some(id_sumber),
                peran: peran,
                isi: isi,
                skor_giliran: skor,
                waktu: waktu,
            })
            .await
            {
                Ok(p) => {
                    r.catat("dibuat");
                    peta.push(json!({ "id_sumber": id_sumber, "id_baru": p.id }));
                    hasil.push(hasil_impor(i, Some(id_sumber), "dibuat", Some(p.id), None));
                }
                Err(e) => {
                    r.catat("gagal");
                    hasil.push(hasil_impor(
                        i,
                        Some(id_sumber),
                        "gagal",
                        None,
                        Some(&format!("gagal simpan: {e}")),
                    ));
                }
            },
        }
    }
    catat_rincian("impor_riwayat_latihan_massal", usaha_id, &json!({ "peta": peta })).await;
    Ok(r.json(hasil))
}

pub async fn impor_nilai_ujian_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let timpa = mode_impor(&arg)?;
    let items = ambil_batch(&arg, "items", BATAS_IMPOR, "impor_nilai_ujian_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut peta: Vec<Value> = Vec::new();
    let mut r = RingkasanImpor::baru();
    for (i, item) in items.iter().enumerate() {
        let sesi_sumber = arg_str(item, "sesi_id_sumber");
        let Some(sesi_sumber) = sesi_sumber else {
            r.catat("gagal");
            hasil.push(hasil_impor(i, None, "gagal", None, Some("sesi_id_sumber wajib diisi")));
            continue;
        };
        let Some(skor) = item.get("skor").and_then(Value::as_f64) else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(sesi_sumber),
                "gagal",
                None,
                Some("skor wajib berupa angka"),
            ));
            continue;
        };
        let skor = skor.clamp(0.0, 100.0);
        match sesi_dari_sumber(usaha_id, sesi_sumber).await? {
            None => {
                r.catat("gagal");
                hasil.push(hasil_impor(
                    i,
                    Some(sesi_sumber),
                    "gagal",
                    None,
                    Some(&format!(
                        "sesi_id_sumber \"{sesi_sumber}\" tidak ditemukan — impor skenarionya dulu"
                    )),
                ));
            }
            Some(s) if s.skor.is_some() && !timpa => {
                r.catat("dilewati");
                peta.push(json!({ "id_sumber": sesi_sumber, "id_baru": s.id }));
                hasil.push(hasil_impor(i, Some(sesi_sumber), "dilewati", Some(s.id), None));
            }
            Some(mut s) => {
                let sudah_ada = s.skor.is_some();
                let id = s.id;
                let lulus = item
                    .get("lulus")
                    .and_then(Value::as_bool)
                    .unwrap_or(skor >= crate::latihan::ambang_lulus().await);
                let selesai = waktu_item(item, "selesai_pada").unwrap_or_else(sekarang);
                let _ = update!(s {
                    skor: Some(skor),
                    lulus: Some(lulus),
                    status: "selesai",
                    selesai_pada: Some(selesai),
                })
                .await;
                if let Some(ringkasan) = arg_str(item, "ringkasan_juri") {
                    let _ = update!(s {
                        ringkasan_juri: Some(ringkasan)
                    })
                    .await;
                }
                let aksi = if sudah_ada { "ditumpa" } else { "dibuat" };
                r.catat(aksi);
                peta.push(json!({ "id_sumber": sesi_sumber, "id_baru": id }));
                hasil.push(hasil_impor(i, Some(sesi_sumber), aksi, Some(id), None));
            }
        }
    }
    catat_rincian("impor_nilai_ujian_massal", usaha_id, &json!({ "peta": peta })).await;
    Ok(r.json(hasil))
}

pub async fn impor_koreksi_massal(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let timpa = mode_impor(&arg)?;
    let items = ambil_batch(&arg, "items", BATAS_IMPOR, "impor_koreksi_massal")?;

    let mut hasil: Vec<Value> = Vec::new();
    let mut peta: Vec<Value> = Vec::new();
    let mut r = RingkasanImpor::baru();
    let mut cache: HashMap<String, Option<u64>> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        let id_sumber = arg_str(item, "id_sumber");
        let sesi_sumber = arg_str(item, "sesi_id_sumber");
        let (Some(id_sumber), Some(sesi_sumber)) = (id_sumber, sesi_sumber) else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                id_sumber,
                "gagal",
                None,
                Some("id_sumber dan sesi_id_sumber wajib diisi"),
            ));
            continue;
        };
        let Some(sesi_id) = resolusi_sesi(&mut cache, usaha_id, sesi_sumber).await else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some(&format!(
                    "sesi_id_sumber \"{sesi_sumber}\" tidak ditemukan — impor skenarionya dulu"
                )),
            ));
            continue;
        };
        let (Some(pemicu), Some(jawaban)) = (arg_str(item, "pemicu"), arg_str(item, "jawaban")) else {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some("pemicu dan jawaban wajib diisi"),
            ));
            continue;
        };
        let status = arg_str(item, "status").unwrap_or("menunggu");
        if !matches!(status, "menunggu" | "disetujui" | "ditolak") {
            r.catat("gagal");
            hasil.push(hasil_impor(
                i,
                Some(id_sumber),
                "gagal",
                None,
                Some("status harus menunggu, disetujui, atau ditolak"),
            ));
            continue;
        }
        let kata_unit = arg_str(item, "kata_unit");
        let dibuat = waktu_item(item, "dibuat_pada").unwrap_or_else(sekarang);

        let ada = UsulanBank::query()
            .filter(UsulanBank::sesi_id.eq(sesi_id) & UsulanBank::id_sumber.eq(id_sumber))
            .first()
            .await?;
        match ada {
            Some(u) if !timpa => {
                r.catat("dilewati");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": u.id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "dilewati", Some(u.id), None));
            }
            Some(mut u) => {
                let id = u.id;
                let _ = update!(u {
                    pemicu: pemicu,
                    jawaban: jawaban,
                    kata_unit: kata_unit,
                    status: status,
                })
                .await;
                r.catat("ditumpa");
                peta.push(json!({ "id_sumber": id_sumber, "id_baru": id }));
                hasil.push(hasil_impor(i, Some(id_sumber), "ditumpa", Some(id), None));
            }
            None => match create!(UsulanBank {
                sesi_id: sesi_id,
                id_sumber: Some(id_sumber),
                pemicu: pemicu,
                jawaban: jawaban,
                kata_unit: kata_unit,
                status: status,
                dibuat_pada: dibuat,
            })
            .await
            {
                Ok(u) => {
                    r.catat("dibuat");
                    peta.push(json!({ "id_sumber": id_sumber, "id_baru": u.id }));
                    hasil.push(hasil_impor(i, Some(id_sumber), "dibuat", Some(u.id), None));
                }
                Err(e) => {
                    r.catat("gagal");
                    hasil.push(hasil_impor(
                        i,
                        Some(id_sumber),
                        "gagal",
                        None,
                        Some(&format!("gagal simpan: {e}")),
                    ));
                }
            },
        }
    }
    catat_rincian("impor_koreksi_massal", usaha_id, &json!({ "peta": peta })).await;
    Ok(r.json(hasil))
}
