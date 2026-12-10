//! Latihan & ujian (PRD §4 no.8): bot siswa (fungsi AI `siswa`) berlatih
//! melawan inti penjawab ULTIWA sendiri (`autoreply::putuskan_jawaban` —
//! bank ≥80% + unit, selain itu AI fungsi `balas`), lalu bot juri (fungsi
//! AI `juri`) menilai sesi dan mengusulkan koreksi bank (`usulan_bank`).
//!
//! Mesin ini INTERNAL: tidak pernah mengirim pesan lewat jalur apa pun.
//! Kegagalan AI tidak melempar — sesi ditutup `selesai` dengan ringkasan
//! galat yang jelas di `ringkasan_juri`.

pub mod jadwal;

use laravel::model::{create, update};
use laravel::queue::{Queueable, job};

use crate::autoreply::SumberJawaban;
use crate::models::{
    FungsiAi, Pengaturan, PesanLatihan, PotonganDokumen, ProviderAi, SesiLatihan, Usaha, UsulanBank, UsulanSinonim,
};

pub const AMBANG_LULUS_BAWAAN: f64 = 70.0;

pub async fn ambang_lulus() -> f64 {
    match Pengaturan::nilai("latihan.ambang_lulus").await {
        Ok(Some(v)) => v.parse().unwrap_or(AMBANG_LULUS_BAWAAN),
        _ => AMBANG_LULUS_BAWAAN,
    }
}

/// Job antrean: jalankan satu sesi latihan/ujian sampai selesai.
#[derive(Queueable)]
pub struct JalankanLatihan {
    pub sesi_id: u64,
}

#[job]
impl JalankanLatihan {
    pub async fn handle(self) -> laravel::Result<()> {
        jalankan_sesi(self.sesi_id).await;
        Ok(())
    }
}

/// Resolusi (provider, model) satu fungsi AI; Err = pesan galat siap tampil.
async fn fungsi_provider(nama: &str, usaha_id: u64) -> Result<(ProviderAi, String), String> {
    let fungsi = FungsiAi::untuk(nama, Some(usaha_id)).await.ok().flatten();
    let (Some(provider_id), Some(model)) = (
        fungsi.as_ref().and_then(|f| f.provider_ai_id),
        fungsi
            .as_ref()
            .and_then(|f| f.model.clone().filter(|m| !m.trim().is_empty())),
    ) else {
        return Err(format!("fungsi {nama} belum diatur"));
    };
    match ProviderAi::untuk_usaha(provider_id, Some(usaha_id)).await {
        Ok(Some(p)) => Ok((p, model)),
        _ => Err(format!("provider fungsi {nama} tidak ditemukan")),
    }
}

async fn simpan_pesan(sesi_id: u64, peran: &str, isi: &str) -> Option<PesanLatihan> {
    create!(PesanLatihan {
        sesi_id: sesi_id,
        peran: peran,
        isi: isi,
        waktu: laravel::now(),
    })
    .await
    .ok()
}

async fn tutup_sesi(sesi_id: u64, ringkasan: &str, skor: Option<f64>, lulus: Option<bool>) {
    if let Ok(Some(mut s)) = SesiLatihan::find(sesi_id).await {
        let ringkasan = ringkasan.to_owned();
        let _ = update!(s {
            status: "selesai",
            ringkasan_juri: Some(ringkasan.as_str()),
            skor: skor,
            lulus: lulus,
            selesai_pada: Some(laravel::now()),
        })
        .await;
    }
    let _ = simpan_pesan(sesi_id, "juri", ringkasan).await;
}

fn transkrip(pesan: &[PesanLatihan]) -> String {
    pesan
        .iter()
        .filter(|p| p.peran != "juri")
        .map(|p| {
            format!(
                "{}: {}",
                match p.peran.as_str() {
                    "siswa" => "Siswa (pelanggan)",
                    "cs" => "CS",
                    _ => "Lainnya",
                },
                p.isi
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Jalankan sesi sampai selesai. Tidak pernah melempar.
pub async fn jalankan_sesi(sesi_id: u64) {
    let sesi = match SesiLatihan::find(sesi_id).await {
        Ok(Some(s)) if s.status == "berjalan" => s,
        _ => return,
    };
    let usaha = Usaha::find(sesi.usaha_id).await.ok().flatten();
    let nama_usaha = usaha
        .as_ref()
        .map(|u| u.nama.clone())
        .unwrap_or_else(|| "usaha ini".to_owned());
    let gaya = usaha
        .as_ref()
        .and_then(|u| u.gaya_bahasa.clone())
        .filter(|g| !g.trim().is_empty());

    // --- Bot siswa ---
    let (mut siswa_provider, mut siswa_model) = match fungsi_provider("siswa", sesi.usaha_id).await {
        Ok(v) => v,
        Err(pesan) => {
            tutup_sesi(sesi_id, &pesan, None, None).await;
            return;
        }
    };
    let topik = sesi.topik.clone().filter(|t| !t.trim().is_empty());
    // Materi dari dokumen resmi usaha: siswa bertanya seperti pelanggan
    // yang membaca katalog/dokumen usaha (bila usaha punya dokumen siap).
    let materi = materi_dokumen(sesi.usaha_id, sesi.id).await;
    let sistem_siswa = format!(
        "Kamu berperan sebagai pelanggan dari usaha \"{nama_usaha}\" yang menghubungi customer service lewat WhatsApp. \
         Tulis SATU pesan pelanggan berikutnya saja: singkat, wajar, dalam Bahasa Indonesia, seperti orang sungguhan. \
         Jangan memakai awalan nama, jangan menjelaskan bahwa ini latihan.{}{}",
        topik
            .as_ref()
            .map(|t| format!(" Topik kebutuhanmu kali ini: {t}."))
            .unwrap_or_default(),
        materi
            .as_ref()
            .map(|m| format!("\n\nMateri usaha yang mungkin kamu tanyakan (dari dokumen resminya):\n{m}"))
            .unwrap_or_default()
    );

    let jumlah = sesi.jumlah_giliran.clamp(1, 10);
    for _ in 0..jumlah {
        // Segarkan resolusi fungsi siswa tiap giliran: bila fallback
        // model memulihkan fungsi di tengah sesi, giliran berikutnya
        // langsung memakai model yang terbukti bekerja.
        if let Ok(v) = fungsi_provider("siswa", sesi.usaha_id).await {
            (siswa_provider, siswa_model) = v;
        }
        if let Err(pesan) = crate::kuota::pakai_ai(sesi.usaha_id, &siswa_provider).await {
            tutup_sesi(sesi_id, &pesan, None, None).await;
            return;
        }
        let riwayat = PesanLatihan::query()
            .filter(PesanLatihan::sesi_id.eq(sesi_id))
            .order_by(PesanLatihan::id.asc())
            .get()
            .await
            .unwrap_or_default();
        let user_siswa = if riwayat.is_empty() {
            "Mulai percakapan: tulis pesan pertamamu sebagai pelanggan.".to_owned()
        } else {
            format!(
                "Percakapan sejauh ini:\n{}\n\nTulis pesan pelanggan berikutnya (tanggapi jawaban CS terakhir).",
                transkrip(&riwayat)
            )
        };
        let pesan_siswa = match crate::ai::pemanggil::panggil_fungsi(
            "siswa",
            &siswa_provider,
            &siswa_model,
            &sistem_siswa,
            &user_siswa,
        )
        .await
        {
            Ok(t) if !t.trim().is_empty() => t.trim().to_owned(),
            Ok(_) => {
                tutup_sesi(sesi_id, "AI siswa membalas kosong", None, None).await;
                return;
            }
            Err(e) => {
                tutup_sesi(sesi_id, &format!("AI siswa gagal: {}", e.pesan), None, None).await;
                return;
            }
        };
        if simpan_pesan(sesi_id, "siswa", &pesan_siswa).await.is_none() {
            tutup_sesi(sesi_id, "pesan latihan tidak bisa disimpan", None, None).await;
            return;
        }

        // --- CS yang dilatih: inti penjawab ULTIWA, tanpa kirim ---
        let riwayat = PesanLatihan::query()
            .filter(PesanLatihan::sesi_id.eq(sesi_id))
            .order_by(PesanLatihan::id.asc())
            .get()
            .await
            .unwrap_or_default();
        let konteks: Vec<(bool, String)> = riwayat
            .iter()
            .filter(|p| p.peran != "juri")
            .map(|p| (p.peran == "siswa", p.isi.clone()))
            .collect();
        let keputusan = crate::autoreply::putuskan_jawaban(sesi.usaha_id, &pesan_siswa, &konteks, "latihan").await;
        if keputusan.sumber == SumberJawaban::Gagal {
            tutup_sesi(sesi_id, &keputusan.alasan, None, None).await;
            return;
        }
        let jawaban_cs = keputusan.teks.unwrap_or_default();
        if simpan_pesan(sesi_id, "cs", &jawaban_cs).await.is_none() {
            tutup_sesi(sesi_id, "pesan latihan tidak bisa disimpan", None, None).await;
            return;
        }
    }

    // --- Bot juri ---
    let (juri_provider, juri_model) = match fungsi_provider("juri", sesi.usaha_id).await {
        Ok(v) => v,
        Err(pesan) => {
            tutup_sesi(sesi_id, &pesan, None, None).await;
            return;
        }
    };
    if let Err(pesan) = crate::kuota::pakai_ai(sesi.usaha_id, &juri_provider).await {
        tutup_sesi(sesi_id, &pesan, None, None).await;
        return;
    }
    let riwayat = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(sesi_id))
        .order_by(PesanLatihan::id.asc())
        .get()
        .await
        .unwrap_or_default();
    let sistem_juri = format!(
        "Kamu adalah juri yang menilai kualitas jawaban customer service (CS) usaha \"{nama_usaha}\" dalam sesi {} ini. \
         Nilai ketepatan, kelengkapan, dan kesopanan jawaban CS.{} \
         Bila ada jawaban CS yang salah atau kurang lengkap, usulkan koreksi sebagai entri bank jawaban (pemicu = contoh pertanyaan pelanggan, jawaban = jawaban yang benar). \
         Bila pelanggan memakai kata/frasa lain yang setara dengan istilah resmi usaha, kamu boleh melampirkan usulan grup sinonim. \
         Balas HANYA dengan JSON persis berbentuk: {{\"skor\": <0-100 atau null>, \"ringkasan\": \"<penilaian umum>\", \"skor_giliran\": [<skor per jawaban CS, urut>], \"usulan\": [{{\"pemicu\": \"...\", \"jawaban\": \"...\", \"kata_unit\": \"<satu kata unit atau null>\"}}], \"usulan_sinonim\": [{{\"label\": \"...\", \"kata\": [\"...\", \"...\"]}}]}} \
         Untuk mode latihan, \"skor\" boleh null dan penilaian ditulis kualitatif di \"ringkasan\".",
        sesi.mode,
        gaya.as_ref()
            .map(|g| format!(" Gaya bahasa usaha: {g}"))
            .unwrap_or_default()
    );
    // Rujukan dokumen: nilai ketepatan CS terhadap dokumen resmi usaha.
    let pertanyaan_siswa: Vec<String> = riwayat
        .iter()
        .filter(|p| p.peran == "siswa")
        .take(3)
        .map(|p| p.isi.clone())
        .collect();
    let rujukan = if pertanyaan_siswa.is_empty() {
        None
    } else {
        crate::pengetahuan::konteks(sesi.usaha_id, &pertanyaan_siswa.join(" ")).await
    };
    let user_juri = format!(
        "Transkrip sesi:\n{}{}",
        transkrip(&riwayat),
        rujukan
            .as_ref()
            .map(|r| format!("\n\nRujukan dokumen resmi usaha (nilai ketepatan jawaban CS terhadap rujukan ini):\n{r}"))
            .unwrap_or_default()
    );
    let teks_juri =
        match crate::ai::pemanggil::panggil_fungsi("juri", &juri_provider, &juri_model, &sistem_juri, &user_juri).await
        {
            Ok(t) => t,
            Err(e) => {
                tutup_sesi(sesi_id, &format!("AI juri gagal: {}", e.pesan), None, None).await;
                return;
            }
        };

    match parse_juri(&teks_juri) {
        None => {
            // Output tidak ter-parse: ringkasan = teks mentah, tanpa skor/usulan.
            tutup_sesi(sesi_id, teks_juri.trim(), None, None).await;
        }
        Some(verdict) => {
            // skor_giliran opsional: isi hanya bila jumlahnya pas.
            let mut pesan_cs: Vec<PesanLatihan> = riwayat.into_iter().filter(|p| p.peran == "cs").collect();
            if !verdict.skor_giliran.is_empty() && verdict.skor_giliran.len() == pesan_cs.len() {
                for (p, skor) in pesan_cs.iter_mut().zip(verdict.skor_giliran.iter()) {
                    let s = *skor;
                    let _ = update!(p { skor_giliran: Some(s) }).await;
                }
            }
            for u in &verdict.usulan {
                let _ = create!(UsulanBank {
                    sesi_id: sesi_id,
                    pemicu: u.pemicu.as_str(),
                    jawaban: u.jawaban.as_str(),
                    kata_unit: u.kata_unit.as_deref(),
                    status: "menunggu",
                    dibuat_pada: laravel::now(),
                })
                .await;
            }
            for (label, kata) in &verdict.usulan_sinonim {
                let kata_json = serde_json::to_string(kata).unwrap_or_else(|_| "[]".to_owned());
                let _ = create!(UsulanSinonim {
                    usaha_id: sesi.usaha_id,
                    label: label.as_str(),
                    kata: kata_json.as_str(),
                    sumber: "juri",
                    sesi_id: Some(sesi_id),
                    status: "menunggu",
                    dibuat_pada: laravel::now(),
                })
                .await;
            }
            let (skor, lulus) = if sesi.mode == "ujian" {
                match verdict.skor {
                    Some(s) => (Some(s), Some(s >= ambang_lulus().await)),
                    None => (None, None),
                }
            } else {
                (None, None)
            };
            tutup_sesi(sesi_id, &verdict.ringkasan, skor, lulus).await;
        }
    }
}

// ---------- Parser juri (defensif) ----------

#[derive(Debug, Clone, PartialEq)]
pub struct UsulanMentah {
    pub pemicu: String,
    pub jawaban: String,
    pub kata_unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerdictJuri {
    pub skor: Option<f64>,
    pub ringkasan: String,
    pub skor_giliran: Vec<f64>,
    pub usulan: Vec<UsulanMentah>,
    pub usulan_sinonim: Vec<(String, Vec<String>)>,
}

/// Parse output juri berbentuk JSON terdokumentasi. Mengembalikan None bila
/// teks tidak memuat JSON yang bisa dipakai — pemanggil memakai teks mentah
/// sebagai ringkasan dan TIDAK membuat usulan apa pun.
pub fn parse_juri(teks: &str) -> Option<VerdictJuri> {
    let mulai = teks.find('{')?;
    let akhir = teks.rfind('}')?;
    if akhir <= mulai {
        return None;
    }
    // Coba irisan {..} utuh dulu; model yang ceroboh kadang menutup
    // dengan kurung berlebih / ekor teks — parser streaming mengambil
    // nilai JSON lengkap PERTAMA dan mengabaikan sisanya (pola yang
    // sama dengan parse_body pemanggil AI; terbukti live 2026-12-05:
    // verdict valid dari router gagal parse karena satu kurung ekstra).
    let nilai: serde_json::Value = serde_json::from_str(&teks[mulai..=akhir]).ok().or_else(|| {
        serde_json::Deserializer::from_str(&teks[mulai..])
            .into_iter::<serde_json::Value>()
            .next()
            .and_then(Result::ok)
    })?;
    if !nilai.is_object() {
        return None;
    }
    let ringkasan = nilai["ringkasan"].as_str().unwrap_or("").trim().to_owned();
    let skor = nilai["skor"].as_f64().map(|s| s.clamp(0.0, 100.0));
    if ringkasan.is_empty() && skor.is_none() {
        return None;
    }
    let skor_giliran = nilai["skor_giliran"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_f64().map(|s| s.clamp(0.0, 100.0)))
                .collect()
        })
        .unwrap_or_default();
    let usulan = nilai["usulan"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|u| {
                    let pemicu = u["pemicu"].as_str()?.trim().to_owned();
                    let jawaban = u["jawaban"].as_str()?.trim().to_owned();
                    if pemicu.is_empty() || jawaban.is_empty() {
                        return None;
                    }
                    let kata_unit = u["kata_unit"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    Some(UsulanMentah {
                        pemicu,
                        jawaban,
                        kata_unit,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let usulan_sinonim = nilai["usulan_sinonim"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|u| {
                    let label = u["label"].as_str()?.trim().to_owned();
                    let kata: Vec<String> = u["kata"]
                        .as_array()?
                        .iter()
                        .filter_map(|k| k.as_str().map(str::trim).map(str::to_owned))
                        .filter(|k| !k.is_empty())
                        .collect();
                    if label.is_empty() || kata.len() < 2 {
                        return None;
                    }
                    Some((label, kata))
                })
                .collect()
        })
        .unwrap_or_default();
    Some(VerdictJuri {
        skor,
        ringkasan,
        skor_giliran,
        usulan,
        usulan_sinonim,
    })
}

/// Sampel materi dokumen usaha untuk prompt siswa: sampai 3 cuplikan
/// potongan (diputar menurut id sesi agar bervariasi antar sesi).
async fn materi_dokumen(usaha_id: u64, sesi_id: u64) -> Option<String> {
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::usaha_id.eq(usaha_id))
        .order_by(PotonganDokumen::id.asc())
        .limit(50)
        .get()
        .await
        .unwrap_or_default();
    if potongan.is_empty() {
        return None;
    }
    let mulai = (sesi_id as usize) % potongan.len();
    let mut baris: Vec<String> = Vec::new();
    for i in 0..potongan.len().min(3) {
        let p = &potongan[(mulai + i) % potongan.len()];
        let cuplikan: String = p.isi.chars().take(300).collect();
        baris.push(format!("- {cuplikan}"));
    }
    Some(baris.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_json_bersih() {
        let v = parse_juri(
            r#"{"skor": 85, "ringkasan": "Bagus", "skor_giliran": [90, 80], "usulan": [{"pemicu": "harga cuci motor berapa", "jawaban": "Rp25.000", "kata_unit": "motor"}]}"#,
        )
        .unwrap();
        assert_eq!(v.skor, Some(85.0));
        assert_eq!(v.ringkasan, "Bagus");
        assert_eq!(v.skor_giliran, vec![90.0, 80.0]);
        assert_eq!(v.usulan.len(), 1);
        assert_eq!(v.usulan[0].kata_unit.as_deref(), Some("motor"));
    }

    #[test]
    fn parse_json_berbalut() {
        let v =
            parse_juri("Baik, ini penilaian saya:\n```json\n{\"skor\": 120, \"ringkasan\": \"Cukup\"}\n```").unwrap();
        assert_eq!(v.skor, Some(100.0)); // di-clamp
        assert_eq!(v.ringkasan, "Cukup");
        assert!(v.usulan.is_empty());
    }

    #[test]
    fn parse_teks_bukan_json() {
        assert!(parse_juri("Jawaban CS sudah cukup baik secara umum.").is_none());
        assert!(parse_juri("{}").is_none());
        assert!(parse_juri("").is_none());
    }

    #[test]
    fn parse_usulan_tak_lengkap_dibuang() {
        let v = parse_juri(
            r#"{"ringkasan": "Ada koreksi", "usulan": [{"pemicu": "", "jawaban": "x"}, {"pemicu": "tanya", "jawaban": "jawab", "kata_unit": null}]}"#,
        )
        .unwrap();
        assert_eq!(v.usulan.len(), 1);
        assert_eq!(v.usulan[0].kata_unit, None);
        assert_eq!(v.skor, None);
    }
}
