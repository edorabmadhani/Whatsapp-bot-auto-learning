//! Mesin auto-reply (aturan OSC, PRD §4 no.6):
//! guard → handoff → bank (>=80% + unit) → AI. Setiap keputusan dicatat
//! di `log_autoreply`. Semua kirim lewat kontrak jalur (via layanan
//! percakapan `balas_teks`), jadi aturan jendela 24 jam official berlaku.

use laravel::model::{create, update};

use crate::jalur::GalatKirimPesan;
use crate::models::percakapan::epoch;
use crate::models::{
    BankJawaban, FungsiAi, LogAutoreply, Nomor, Pengaturan, Percakapan, Persona, Pesan, ProviderAi, SerahTerima, Usaha,
};

pub const KATA_HANDOFF_BAWAAN: [&str; 6] = ["admin", "manusia", "cs", "orang", "diskon", "nego"];
pub const JEDA_BAWAAN: i64 = 20;

pub async fn kata_handoff() -> Vec<String> {
    match Pengaturan::nilai("autoreply.kata_handoff").await {
        Ok(Some(v)) => serde_json::from_str::<Vec<String>>(&v)
            .unwrap_or_else(|_| KATA_HANDOFF_BAWAAN.iter().map(|s| s.to_string()).collect()),
        _ => KATA_HANDOFF_BAWAAN.iter().map(|s| s.to_string()).collect(),
    }
}

pub async fn jeda_detik() -> i64 {
    match Pengaturan::nilai("autoreply.jeda_detik").await {
        Ok(Some(v)) => v.parse().unwrap_or(JEDA_BAWAAN),
        _ => JEDA_BAWAAN,
    }
}

async fn catat(percakapan_id: u64, pesan_id: Option<u64>, keputusan: &str, alasan: &str, skor: Option<f64>) {
    let usaha_id = Percakapan::find(percakapan_id).await.ok().flatten().and_then(|p| p.usaha_id);
    let _ = create!(LogAutoreply {
        percakapan_id: percakapan_id,
        usaha_id: usaha_id,
        pesan_id: pesan_id,
        keputusan: keputusan,
        alasan: alasan,
        skor_bank: skor,
        waktu: laravel::now(),
    })
    .await;
}

async fn tandai_dibalas(percakapan: &Percakapan) {
    if let Ok(Some(mut p)) = Percakapan::find(percakapan.id).await {
        let _ = update!(p {
            terakhir_dibalas_pada: Some(laravel::now())
        })
        .await;
    }
}

async fn official_kembar_aktif(nomor: &str) -> bool {
    matches!(
        Nomor::cari(nomor, "official").await,
        Ok(Some(n)) if n.aktif && n.auto_reply && n.koneksi_kirim_id.is_some()
    )
}

/// Proses satu pesan masuk baru. Tidak pernah melempar: kegagalan dicatat.
pub async fn proses(nomor: &Nomor, percakapan: &Percakapan, pesan: &Pesan) {
    let pid = Some(pesan.id);
    // (0) GUARDS
    // Sakelar utama nomor: nonaktif = pesan tetap dicatat pemanggil, tapi
    // tidak ada balasan bank/AI dan tidak ada notifikasi handoff.
    if !nomor.aktif {
        catat(
            percakapan.id,
            pid,
            "lewat",
            "nomor nonaktif — chat dicatat, tidak dibalas",
            None,
        )
        .await;
        return;
    }
    if !nomor.auto_reply {
        catat(percakapan.id, pid, "lewat", "auto_reply nomor mati", None).await;
        return;
    }
    if nomor.dipakai_sistem_lama {
        catat(
            percakapan.id,
            pid,
            "lewat",
            "nomor dipakai sistem lama (anti-goal)",
            None,
        )
        .await;
        return;
    }
    // Nomor terdaftar di dua jalur (official + Baileys): keputusan pemilik
    // 2026-12-15, hanya official yang membalas selama baris official aktif.
    // Pesan yang sama bisa tiba lewat dua jalur; tanpa ini pelanggan
    // menerima dua balasan.
    if !nomor.official() && official_kembar_aktif(&nomor.nomor).await {
        catat(
            percakapan.id,
            pid,
            "lewat",
            "nomor juga aktif di jalur official — official yang membalas",
            None,
        )
        .await;
        return;
    }
    if percakapan.status_bot == "jeda" {
        catat(percakapan.id, pid, "lewat", "status bot jeda (handoff)", None).await;
        return;
    }
    // Mode terbatas (trial/langganan habis, tunggakan, ditangguhkan):
    // pesan tetap dicatat, auto-reply berhenti, data tidak disentuh.
    if let Some(uid) = percakapan.usaha_id.or(nomor.usaha_id) {
        if let Err(k) = crate::kuota::pastikan_aktif(uid).await {
            catat(percakapan.id, pid, "lewat", &format!("mode terbatas: {}", k.0), None).await;
            return;
        }
    }
    let teks = pesan.isi.clone().unwrap_or_default();
    if teks.trim().is_empty() {
        catat(percakapan.id, pid, "lewat", "pesan tanpa teks", None).await;
        return;
    }
    let jeda = jeda_detik().await;
    if let Some(terakhir) = &percakapan.terakhir_dibalas_pada {
        let selisih = laravel::now().timestamp().as_second() - epoch(terakhir);
        if selisih < jeda {
            catat(percakapan.id, pid, "lewat", "jeda per chat belum lewat", None).await;
            return;
        }
    }

    // (1) HANDOFF
    let token_masuk = crate::bank::token(&teks);
    for kata in kata_handoff().await {
        let kata_norm = crate::bank::normalisasi(&kata);
        if !kata_norm.is_empty() && token_masuk.contains(&kata_norm) {
            if let Ok(Some(mut p)) = Percakapan::find(percakapan.id).await {
                let _ = update!(p { status_bot: "jeda" }).await;
            }
            let serah = create!(SerahTerima {
                percakapan_id: percakapan.id,
                usaha_id: percakapan.usaha_id,
                alasan: "kata handoff/sensitif",
                kata_pemicu: Some(kata.as_str()),
                waktu: laravel::now(),
            })
            .await;
            // Notifikasi pemilik lewat nomor yang sama (best-effort).
            // `nomor_pemilik` adalah nomor pribadi pemilik platform: hanya
            // usaha Utama (milik pemilik) yang boleh meneruskan handoff ke
            // sana. Tenant lain tidak boleh membocorkan chat pelanggannya.
            let usaha_platform = match percakapan.usaha_id {
                Some(uid) => Usaha::find(uid).await.ok().flatten().is_some_and(|u| u.slug == "utama"),
                None => false,
            };
            if let (true, Ok(setelan)) = (usaha_platform, Pengaturan::ambil().await) {
                if let Some(pemilik) = setelan.nomor_pemilik.as_deref() {
                    let terbuka = !nomor.official() || percakapan.jendela_terbuka();
                    let isi = format!(
                        "Handoff ULTIWA: chat dari {} di nomor {} butuh manusia (kata: {}). Bot dijeda.",
                        percakapan.kontak, nomor.nomor, kata
                    );
                    let idem = laravel::str::random(32);
                    if crate::jalur::kirim_pesan(nomor, pemilik, &isi, terbuka, &idem)
                        .await
                        .is_ok()
                    {
                        if let Ok(mut s) = serah {
                            let _ = update!(s {
                                diberitahu_pada: Some(laravel::now())
                            })
                            .await;
                        }
                    }
                }
            }
            catat(percakapan.id, pid, "handoff", &format!("kata pemicu: {kata}"), None).await;
            return;
        }
    }

    let usaha_id = percakapan.usaha_id.or(nomor.usaha_id);
    let Some(usaha_id) = usaha_id else {
        catat(percakapan.id, pid, "lewat", "percakapan tanpa usaha", None).await;
        return;
    };
    // Himpunan gabung multi-usaha: semua usaha yang ditempel ke nomor
    // ini (pivot nomor_usaha, utama lebih dulu). Usaha percakapan
    // (primary) selalu anggota himpunan — tempelan boleh berubah
    // sesudah percakapan lahir, percakapan lama tidak boleh kehilangan
    // usaha jawabnya.
    let mut himpunan = nomor.himpunan_usaha_id().await;
    if !himpunan.contains(&usaha_id) {
        himpunan.insert(0, usaha_id);
    }

    // (2)+(3) BANK → AI lewat inti keputusan bersama (juga dipakai latihan).
    let mut riwayat = Pesan::query()
        .filter(Pesan::percakapan_id.eq(percakapan.id))
        .order_by(Pesan::id.desc())
        .limit(10)
        .get()
        .await
        .unwrap_or_default();
    riwayat.reverse();
    let konteks: Vec<(bool, String)> = riwayat
        .iter()
        .filter_map(|p| p.isi.clone().map(|isi| (p.arah == "masuk", isi)))
        .collect();
    let keputusan = putuskan_jawaban_multi(usaha_id, &himpunan, &teks, &konteks, "live").await;
    match keputusan.sumber {
        SumberJawaban::Gagal => {
            catat(percakapan.id, pid, "lewat", &keputusan.alasan, keputusan.skor_bank).await;
        }
        SumberJawaban::Bank | SumberJawaban::Ai => {
            let jawaban = keputusan.teks.clone().unwrap_or_default();
            let (maks, jendela) = crate::batas::bawaan::KIRIM_NOMOR;
            if !crate::batas::izinkan(&format!("kirim_auto:{}", nomor.id), maks, jendela) {
                catat(percakapan.id, pid, "lewat", "batas kecepatan kirim nomor tercapai", keputusan.skor_bank).await;
                return;
            }
            match crate::percakapan::balas_teks(percakapan, nomor, &jawaban).await {
                Ok(_) => {
                    tandai_dibalas(percakapan).await;
                    let (keputusan_log, alasan) = match keputusan.sumber {
                        SumberJawaban::Bank => ("bank", "jawaban bank terkirim".to_owned()),
                        _ => ("ai", {
                            let mut a = keputusan.alasan.clone();
                            if a.is_empty() {
                                a = "jawaban AI terkirim".to_owned();
                            }
                            a
                        }),
                    };
                    catat(percakapan.id, pid, keputusan_log, &alasan, keputusan.skor_bank).await;
                }
                Err(e) => {
                    catat(
                        percakapan.id,
                        pid,
                        "lewat",
                        &alasan_gagal_kirim(&e),
                        keputusan.skor_bank,
                    )
                    .await
                }
            }
        }
    }
}

/// Sumber jawaban dari inti keputusan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumberJawaban {
    Bank,
    Ai,
    Gagal,
}

/// Hasil inti keputusan penjawab: teks jawaban (bila ada) + sumber + alasan.
/// `alasan` terisi untuk sumber Ai bila ada catatan (mis. placeholder bank
/// gagal) dan selalu terisi untuk Gagal.
#[derive(Debug, Clone)]
pub struct KeputusanJawaban {
    pub sumber: SumberJawaban,
    pub teks: Option<String>,
    pub skor_bank: Option<f64>,
    pub alasan: String,
}

/// Susun prompt sistem fungsi `balas` dari persona usaha.
///
/// URUTAN SENGAJA: persona mengatur SUARA bot (nama, karakter, gaya
/// bicara, instruksi & larangan pemilik) — bukan fakta. Blok aturan
/// dasar di akhir prompt SELALU menang bila bertentangan dengan blok
/// persona: persona tidak boleh membuat bot mengarang fakta di luar
/// konteks percakapan, bank jawaban, dan rujukan dokumen yang
/// diberikan. Karena latihan memakai `putuskan_jawaban` yang sama,
/// persona ini otomatis berlaku juga untuk CS yang dilatih.
pub fn susun_prompt_persona(p: &Persona) -> String {
    let mut s = format!(
        "Nama kamu {}, customer service dari usaha ini.\n\nKarakter kamu: {}",
        p.nama.trim(),
        p.karakter.trim()
    );
    if !p.gaya_bahasa.trim().is_empty() {
        s.push_str(&format!("\n\nGaya bahasa kamu: {}", p.gaya_bahasa.trim()));
    }
    if let Some(w) = p.instruksi_wajib.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        s.push_str(&format!("\n\nInstruksi wajib dari pemilik usaha:\n{w}"));
    }
    if let Some(l) = p.larangan.as_deref().map(str::trim).filter(|x| !x.is_empty()) {
        s.push_str(&format!("\n\nLarangan dari pemilik usaha:\n{l}"));
    }
    s.push_str(
        "\n\nAturan dasar menjawab (menang atas gaya di atas bila bertentangan): \
         jawab dalam Bahasa Indonesia; jawab hanya berdasarkan konteks percakapan \
         dan rujukan yang diberikan — jangan mengarang fakta di luar itu; \
         jawab ringkas dan jelas.",
    );
    s
}

/// Inti keputusan penjawab ULTIWA: bank (≥80% + unit, placeholder dirender)
/// → dokumen pengetahuan sebagai rujukan AI → AI fungsi `balas`. MURNI
/// keputusan — tidak mengirim pesan, tidak mencatat log, tidak menyentuh
/// percakapan/jalur. Dipakai auto-reply (sesudah guard + handoff) dan
/// latihan/ujian (Rencana 5).
/// `konteks` = riwayat (masuk = pesan pelanggan, isi) urut kronologis,
/// pesan terakhir adalah `teks` yang harus dijawab. `sumber_tanya`
/// ("live"|"latihan") menandai asal pertanyaan untuk lingkaran belajar:
/// pertanyaan yang tidak menemukan bank maupun dokumen dicatat sebagai
/// tak terjawab.
pub async fn putuskan_jawaban(
    usaha_id: u64,
    teks: &str,
    konteks: &[(bool, String)],
    sumber_tanya: &str,
) -> KeputusanJawaban {
    putuskan_jawaban_multi(usaha_id, &[usaha_id], teks, konteks, sumber_tanya).await
}

/// Varian GABUNG multi-usaha (keputusan pemilik 2026-12-05) untuk nomor
/// yang ditempel ke banyak usaha: PENGETAHUAN digabung lintas himpunan
/// — bank dicocokkan atas entri semua usaha anggota (entri yang cocok
/// dirender dari sumber data usaha PEMILIK entri itu), dokumen dicari
/// lintas himpunan dengan perluasan sinonim gabungan — sedangkan SUARA
/// (persona/gaya) dan pencatatan tak-terjawab mengikuti usaha UTAMA
/// (`primer`). Himpunan satu usaha berperilaku persis seperti
/// `putuskan_jawaban` lama. Latihan TIDAK memakai varian ini: satu
/// sesi melatih tepat satu usaha.
pub async fn putuskan_jawaban_multi(
    primer: u64,
    himpunan: &[u64],
    teks: &str,
    konteks: &[(bool, String)],
    sumber_tanya: &str,
) -> KeputusanJawaban {
    let usaha_id = primer;
    let gabung = himpunan.len() > 1;
    let mut catatan_ai = String::new();
    // BANK — gabungan entri aktif semua usaha anggota himpunan.
    let mut entri: Vec<BankJawaban> = Vec::new();
    for uid in himpunan {
        let mut per_usaha = BankJawaban::query()
            .filter(BankJawaban::usaha_id.eq(*uid) & BankJawaban::aktif.eq(true))
            .get()
            .await
            .unwrap_or_default();
        entri.append(&mut per_usaha);
    }
    if let Some((cocok, skor)) = crate::bank::cari_cocok(&entri, teks) {
        // Placeholder SELALU dirender dari sumber data usaha pemilik
        // entri yang cocok — bukan dari usaha utama.
        match crate::bank::render(&cocok.jawaban, cocok.usaha_id).await {
            Ok(terrender) => {
                return KeputusanJawaban {
                    sumber: SumberJawaban::Bank,
                    teks: Some(terrender),
                    skor_bank: Some(skor),
                    alasan: String::new(),
                };
            }
            Err(gagal) => {
                catatan_ai = format!("placeholder bank tidak teratasi: {}", gagal.join(", "));
            }
        }
    }

    // DOKUMEN: rujukan untuk AI; zero-hit masuk lingkaran belajar
    // usaha utama.
    let konteks_dok = if gabung {
        crate::pengetahuan::konteks_multi(himpunan, teks).await
    } else {
        crate::pengetahuan::konteks(usaha_id, teks).await
    };
    if konteks_dok.is_none() {
        crate::pengetahuan::catat_tak_terjawab(usaha_id, teks, sumber_tanya).await;
    }

    // AI
    let gagal = |alasan: String| KeputusanJawaban {
        sumber: SumberJawaban::Gagal,
        teks: None,
        skor_bank: None,
        alasan,
    };
    let fungsi = FungsiAi::untuk("balas", Some(usaha_id)).await.ok().flatten();
    let (Some(provider_id), Some(model)) = (
        fungsi.as_ref().and_then(|f| f.provider_ai_id),
        fungsi.as_ref().and_then(|f| f.model.clone()),
    ) else {
        return gagal(if catatan_ai.is_empty() {
            "fungsi balas belum diatur".to_owned()
        } else {
            catatan_ai
        });
    };
    let provider = ProviderAi::untuk_usaha(provider_id, Some(usaha_id)).await.ok().flatten();
    let Some(provider) = provider else {
        return gagal("provider fungsi balas tidak ditemukan".to_owned());
    };
    if let Err(pesan) = crate::kuota::pakai_ai(usaha_id, &provider).await {
        return gagal(pesan);
    }
    let usaha = Usaha::find(usaha_id).await.ok().flatten();
    // Persona (bila diatur pemilik) menjadi dasar prompt sistem; tanpa
    // persona, perilaku lama dipertahankan persis: gaya_bahasa usaha
    // sebagai prompt utuh, atau kalimat bawaan.
    let persona = Persona::untuk_usaha(usaha_id).await.ok().flatten();
    let sistem = match &persona {
        Some(p) => susun_prompt_persona(p),
        None => usaha
            .as_ref()
            .and_then(|u| u.gaya_bahasa.clone())
            .filter(|g| !g.trim().is_empty())
            .unwrap_or_else(|| {
                "Kamu adalah asisten customer service yang ramah dan ringkas. Jawab dalam Bahasa Indonesia, hanya berdasarkan konteks percakapan.".to_owned()
            }),
    };
    let konteks_teks: Vec<String> = konteks
        .iter()
        .map(|(masuk, isi)| format!("{}: {}", if *masuk { "Pelanggan" } else { "Asisten" }, isi))
        .collect();
    let mut user = format!(
        "Percakapan terakhir:\n{}\n\nBalas pesan terakhir pelanggan.",
        konteks_teks.join("\n")
    );
    if let Some(dok) = &konteks_dok {
        user.push_str(&format!(
            "\n\nRujukan dokumen resmi usaha (jawab berdasarkan rujukan ini bila relevan; jangan mengarang fakta di luar rujukan):\n{dok}"
        ));
        if catatan_ai.is_empty() {
            catatan_ai = "jawaban AI memakai dokumen pengetahuan".to_owned();
        }
    }
    match crate::ai::pemanggil::panggil_fungsi("balas", &provider, &model, &sistem, &user).await {
        Ok(balasan) => KeputusanJawaban {
            sumber: SumberJawaban::Ai,
            teks: Some(balasan),
            skor_bank: None,
            alasan: catatan_ai,
        },
        Err(e) => gagal(format!("AI gagal: {}", e.pesan)),
    }
}

fn alasan_gagal_kirim(e: &GalatKirimPesan) -> String {
    match e {
        GalatKirimPesan::JendelaTutup => "jendela tertutup".to_owned(),
        lain => format!("gagal kirim: {}", lain.pesan()),
    }
}
