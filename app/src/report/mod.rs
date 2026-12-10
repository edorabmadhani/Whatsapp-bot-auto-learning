//! Report harian grup (PRD §4 no.9, anti-goal §6).
//!
//! Alur WAJIB: buat report → status `draf` → draf dikirim sebagai pesan
//! 1-on-1 ke WA PEMILIK → status `menunggu`. Posting ke grup HANYA terjadi
//! lewat [`kirim_ke_grup`], yang HANYA dipanggil handler persetujuan
//! (`POST /api/report/{id}/setujui`). Tidak ada jalur lain — scheduler dan
//! pembuatan report tidak pernah menyentuh kirim grup.
//!
//! Ringkasan isi memakai AI fungsi `report`; bila fungsi itu belum diatur
//! atau provider gagal, ringkasan jatuh ke statistik deterministik dan
//! report TETAP dibuat (fallback dicatat di log, bukan kegagalan).

use laravel::model::{create, update};

use crate::jalur::GalatKirimPesan;
use crate::models::percakapan::dari_epoch;
use crate::models::{FungsiAi, Grup, Nomor, Pengaturan, PesanGrup, ProviderAi, ReportGrup, Usaha};

pub const TEMPLATE_BAWAAN: &str = "Report Harian {{nama_grup}} — {{tanggal}}\n\n{{ringkasan}}\n\nTotal pesan: {{jumlah_pesan}} dari {{jumlah_pengirim}} pengirim.";

/// Konversi waktu + penentu jadwal terbit. Murni (tanpa jam sistem, tanpa
/// DB) supaya bisa di-unit-test terpisah. WIB = UTC+7 tetap.
pub mod jadwal {
    /// (tahun, bulan, hari) kalender dari jumlah hari sejak 1970-01-01
    /// (algoritma civil Howard Hinnant).
    fn civil(dz: i64) -> (i64, u32, u32) {
        let z = dz + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        (if m <= 2 { y + 1 } else { y }, m, d)
    }

    fn pecah_wib(epoch: i64) -> (i64, u32, u32, u32, u32) {
        let lokal = epoch + 7 * 3600;
        let hari = lokal.div_euclid(86_400);
        let sisa = lokal.rem_euclid(86_400);
        let (y, m, d) = civil(hari);
        (y, m, d, (sisa / 3600) as u32, ((sisa % 3600) / 60) as u32)
    }

    /// Tanggal WIB `YYYY-MM-DD` untuk epoch detik UTC.
    pub fn tanggal_wib(epoch: i64) -> String {
        let (y, m, d, _, _) = pecah_wib(epoch);
        format!("{y:04}-{m:02}-{d:02}")
    }

    /// Jam WIB `HH:MM` untuk epoch detik UTC.
    pub fn jam_menit_wib(epoch: i64) -> String {
        let (_, _, _, h, mi) = pecah_wib(epoch);
        format!("{h:02}:{mi:02}")
    }

    /// Report grup harus dibuat sekarang? Benar hanya bila jam WIB sekarang
    /// persis `jam_terbit` grup dan belum ada report untuk tanggal WIB ini.
    pub fn harus_terbit(jam_terbit: &str, sekarang_epoch: i64, sudah_ada_hari_ini: bool) -> bool {
        if sudah_ada_hari_ini {
            return false;
        }
        jam_menit_wib(sekarang_epoch) == jam_terbit
    }
}

/// Isi placeholder template report. Murni, di-unit-test.
pub fn isi_template(
    template: &str,
    nama_grup: &str,
    tanggal: &str,
    jumlah_pesan: usize,
    jumlah_pengirim: usize,
    ringkasan: &str,
) -> String {
    template
        .replace("{{nama_grup}}", nama_grup)
        .replace("{{tanggal}}", tanggal)
        .replace("{{jumlah_pesan}}", &jumlah_pesan.to_string())
        .replace("{{jumlah_pengirim}}", &jumlah_pengirim.to_string())
        .replace("{{ringkasan}}", ringkasan)
}

/// Ringkasan fallback deterministik bila AI fungsi `report` tidak tersedia:
/// total + pengirim teraktif. Murni atas daftar pesan.
pub fn ringkasan_fallback(pesan: &[PesanGrup]) -> String {
    if pesan.is_empty() {
        return "Tidak ada pesan yang terekam pada periode ini.".to_owned();
    }
    let mut hitung: Vec<(String, usize)> = Vec::new();
    for p in pesan {
        let nama = p
            .nama_pengirim
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| p.pengirim.clone());
        if let Some(e) = hitung.iter_mut().find(|(n, _)| *n == nama) {
            e.1 += 1;
        } else {
            hitung.push((nama, 1));
        }
    }
    hitung.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let teratas: Vec<String> = hitung.iter().take(3).map(|(n, c)| format!("{n} ({c} pesan)")).collect();
    format!(
        "Periode ini terekam {} pesan dari {} pengirim. Pengirim teraktif: {}.",
        pesan.len(),
        hitung.len(),
        teratas.join(", ")
    )
}

async fn fungsi_provider(nama: &str, usaha_id: Option<u64>) -> Result<(ProviderAi, String), String> {
    let fungsi = FungsiAi::untuk(nama, usaha_id).await.ok().flatten();
    let (Some(provider_id), Some(model)) = (
        fungsi.as_ref().and_then(|f| f.provider_ai_id),
        fungsi
            .as_ref()
            .and_then(|f| f.model.clone().filter(|m| !m.trim().is_empty())),
    ) else {
        return Err(format!("fungsi {nama} belum diatur"));
    };
    match ProviderAi::untuk_usaha(provider_id, usaha_id).await {
        Ok(Some(p)) => Ok((p, model)),
        _ => Err(format!("provider fungsi {nama} tidak ditemukan")),
    }
}

/// Panggilan AI report: tenant dalam mode terbatas / kuota AI platform habis
/// jatuh ke ringkasan statistik; pemakaian dicatat.
async fn grup_boleh_ai(grup: &Grup, provider: &ProviderAi) -> bool {
    let Some(uid) = grup.usaha_id else { return true };
    if crate::kuota::cek_ai(uid, provider.usaha_id.is_none()).await.is_err() {
        return false;
    }
    crate::kuota::catat_ai(uid, 0).await;
    true
}

struct Susunan {
    isi: String,
    mulai: i64,
    selesai: i64,
}

/// Susun teks report untuk jendela 24 jam yang berakhir sekarang.
async fn susun(grup: &Grup) -> Result<Susunan, String> {
    let selesai = laravel::now().timestamp().as_second();
    let mulai = selesai - 24 * 3600;
    let semua = PesanGrup::query()
        .filter(PesanGrup::grup_id.eq(grup.id))
        .order_by(PesanGrup::id.asc())
        .get()
        .await
        .map_err(|_| "pesan grup tidak bisa dibaca".to_owned())?;
    let pesan: Vec<PesanGrup> = semua
        .into_iter()
        .filter(|p| {
            let w = p.waktu.as_second();
            w >= mulai && w <= selesai
        })
        .collect();
    let mut pengirim_unik: Vec<&str> = Vec::new();
    for p in &pesan {
        if !pengirim_unik.contains(&p.pengirim.as_str()) {
            pengirim_unik.push(p.pengirim.as_str());
        }
    }

    // Ringkasan: AI fungsi report; gagal/belum diatur → fallback statistik.
    let gaya = match grup.gaya_bahasa.clone().filter(|g| !g.trim().is_empty()) {
        Some(g) => Some(g),
        None => match grup.usaha_id {
            Some(uid) => Usaha::find(uid)
                .await
                .ok()
                .flatten()
                .and_then(|u| u.gaya_bahasa)
                .filter(|g| !g.trim().is_empty()),
            None => None,
        },
    };
    let ringkasan = match fungsi_provider("report", grup.usaha_id).await {
        Ok((provider, model)) if grup_boleh_ai(grup, &provider).await => {
            let sistem = format!(
                "Kamu menyusun ringkasan report harian grup WhatsApp \"{}\". Tulis ringkasan singkat Bahasa Indonesia tentang topik dan suasana obrolan dari pesan-pesan yang diberikan.{}",
                grup.nama,
                gaya.as_ref().map(|g| format!(" Gaya bahasa: {g}")).unwrap_or_default()
            );
            let transkrip = pesan
                .iter()
                .take(300)
                .map(|p| {
                    let nama = p
                        .nama_pengirim
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| p.pengirim.clone());
                    format!("{nama}: {}", p.isi.clone().unwrap_or_default())
                })
                .collect::<Vec<_>>()
                .join("\n");
            match crate::ai::pemanggil::panggil_fungsi("report", &provider, &model, &sistem, &transkrip).await {
                Ok(t) if !t.trim().is_empty() => t.trim().to_owned(),
                Ok(_) => {
                    tracing::warn!(
                        grup_id = grup.id,
                        "AI report membalas kosong — memakai ringkasan fallback"
                    );
                    ringkasan_fallback(&pesan)
                }
                Err(e) => {
                    tracing::warn!(grup_id = grup.id, galat = %e.pesan, "AI report gagal — memakai ringkasan fallback");
                    ringkasan_fallback(&pesan)
                }
            }
        }
        Ok(_) => ringkasan_fallback(&pesan),
        Err(alasan) => {
            tracing::info!(grup_id = grup.id, alasan = %alasan, "fungsi report belum tersedia — memakai ringkasan fallback");
            ringkasan_fallback(&pesan)
        }
    };

    let template = grup
        .template_report
        .clone()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| TEMPLATE_BAWAAN.to_owned());
    let isi = isi_template(
        &template,
        &grup.nama,
        &jadwal::tanggal_wib(selesai),
        pesan.len(),
        pengirim_unik.len(),
        &ringkasan,
    );
    Ok(Susunan { isi, mulai, selesai })
}

/// Kirim draf report ke WA pemilik (1-on-1 lewat nomor grup itu sendiri).
/// Mengembalikan pesan galat bila gagal/tidak bisa — TIDAK pernah melempar
/// dan TIDAK pernah mengirim ke grup.
async fn beritahu_pemilik(grup: &Grup, report: &ReportGrup) -> Option<String> {
    // `nomor_pemilik` adalah nomor pribadi pemilik platform: hanya usaha
    // Utama yang boleh diberitahu ke sana. Tenant lain meninjau draf di
    // panel (isi grup pelanggan tidak boleh keluar ke nomor platform).
    let usaha_platform = match grup.usaha_id {
        Some(uid) => Usaha::find(uid).await.ok().flatten().is_some_and(|u| u.slug == "utama"),
        None => true,
    };
    if !usaha_platform {
        return None;
    }
    let setelan = match Pengaturan::ambil().await {
        Ok(s) => s,
        Err(_) => return Some("pengaturan tidak bisa dibaca".to_owned()),
    };
    let Some(pemilik) = setelan.nomor_pemilik else {
        return Some("nomor pemilik belum diatur — draf tidak terkirim ke WA pemilik".to_owned());
    };
    let nomor = match Nomor::find(grup.nomor_id).await {
        Ok(Some(n)) => n,
        _ => return Some("nomor grup tidak ditemukan".to_owned()),
    };
    let teks = format!(
        "DRAF REPORT GRUP — belum diposting\nGrup: {}\nPeriode: {} s.d. {}\n\n{}\n\nSetujui atau tolak draf ini di panel ULTIWA (menu Report) — report TIDAK akan terposting sebelum disetujui.",
        grup.nama,
        jadwal::tanggal_wib(report.periode_mulai.as_second()),
        jadwal::tanggal_wib(report.periode_selesai.as_second()),
        report.isi
    );
    let idempotensi = format!("report-draf-{}", report.id);
    match crate::jalur::kirim_pesan(&nomor, &pemilik, &teks, true, &idempotensi).await {
        Ok(_) => None,
        Err(e) => Some(format!("draf gagal dikirim ke pemilik: {}", e.pesan())),
    }
}

/// Buat report baru untuk grup: status `draf` → notifikasi pemilik dicoba →
/// `menunggu`. Tidak pernah mengirim ke grup.
pub async fn buat(grup_id: u64) -> Result<ReportGrup, String> {
    let grup = Grup::find(grup_id)
        .await
        .map_err(|_| "grup tidak bisa dibaca".to_owned())?
        .ok_or_else(|| "grup tidak ditemukan".to_owned())?;
    let susunan = susun(&grup).await?;
    let mut report = create!(ReportGrup {
        grup_id: grup.id,
        periode_mulai: dari_epoch(susunan.mulai),
        periode_selesai: dari_epoch(susunan.selesai),
        isi: susunan.isi.as_str(),
        status: "draf",
        dibuat_pada: laravel::now(),
    })
    .await
    .map_err(|_| "report tidak bisa dibuat".to_owned())?;
    let galat = beritahu_pemilik(&grup, &report).await;
    update!(report {
        status: "menunggu",
        galat: galat.as_deref(),
    })
    .await
    .map_err(|_| "report tidak bisa diperbarui".to_owned())?;
    Ok(report)
}

/// Regenerasi isi report yang masih `draf`/`menunggu`: periode + isi disusun
/// ulang, notifikasi pemilik dicoba lagi, status kembali `menunggu`.
pub async fn buat_ulang(report_id: u64) -> Result<ReportGrup, String> {
    let mut report = ReportGrup::find(report_id)
        .await
        .map_err(|_| "report tidak bisa dibaca".to_owned())?
        .ok_or_else(|| "report tidak ditemukan".to_owned())?;
    if report.status != "draf" && report.status != "menunggu" {
        return Err("report sudah diputuskan — tidak bisa dibuat ulang".to_owned());
    }
    let grup = Grup::find(report.grup_id)
        .await
        .map_err(|_| "grup tidak bisa dibaca".to_owned())?
        .ok_or_else(|| "grup tidak ditemukan".to_owned())?;
    let susunan = susun(&grup).await?;
    update!(report {
        periode_mulai: dari_epoch(susunan.mulai),
        periode_selesai: dari_epoch(susunan.selesai),
        isi: susunan.isi.as_str(),
        status: "draf",
        galat: None::<String>,
    })
    .await
    .map_err(|_| "report tidak bisa diperbarui".to_owned())?;
    let galat = beritahu_pemilik(&grup, &report).await;
    update!(report {
        status: "menunggu",
        galat: galat.as_deref(),
    })
    .await
    .map_err(|_| "report tidak bisa diperbarui".to_owned())?;
    Ok(report)
}

/// SATU-SATUNYA pintu kirim ke grup di seluruh panel. Hanya dipanggil oleh
/// `setujui_report` di modul ini (pemanggilnya: handler panel setujui dan
/// tool MCP `setujui_report`) — jangan
/// panggil dari scheduler, pembuatan report, atau tempat lain (anti-goal §6).
pub async fn kirim_ke_grup(report: &ReportGrup) -> Result<String, GalatKirimPesan> {
    let grup = Grup::find(report.grup_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| GalatKirimPesan::Lain("Grup report tidak ditemukan".into()))?;
    let nomor = Nomor::find(grup.nomor_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| GalatKirimPesan::Lain("Nomor grup tidak ditemukan".into()))?;
    if nomor.official() {
        return Err(GalatKirimPesan::Lain(
            "Grup hanya bisa dikirim lewat jalur unofficial".into(),
        ));
    }
    let klien = crate::gateway::KlienGateway::baru();
    let idempotensi = format!("report-{}", report.id);
    Ok(klien
        .kirim_grup(&nomor.nomor, &grup.jid, &report.isi, &idempotensi)
        .await?)
}

/// Jalankan jadwal terbit untuk satu momen (dipakai perintah `report:terbit`).
/// Mengembalikan jumlah report yang dibuat. Tidak pernah mengirim ke grup —
/// report yang dibuat berhenti di status `menunggu`.
pub async fn proses_terbit(sekarang_epoch: i64) -> usize {
    let grups = Grup::query()
        .filter(Grup::direkam.eq(true) & Grup::aktif.eq(true))
        .get()
        .await
        .unwrap_or_default();
    let mut dibuat = 0usize;
    for g in &grups {
        let Some(jam) = g.jam_terbit.clone().filter(|j| !j.trim().is_empty()) else {
            continue;
        };
        let tanggal_ini = jadwal::tanggal_wib(sekarang_epoch);
        let sudah = ReportGrup::query()
            .filter(ReportGrup::grup_id.eq(g.id))
            .get()
            .await
            .unwrap_or_default()
            .iter()
            .any(|r| jadwal::tanggal_wib(r.dibuat_pada.as_second()) == tanggal_ini);
        if jadwal::harus_terbit(&jam, sekarang_epoch, sudah) {
            match buat(g.id).await {
                Ok(_) => dibuat += 1,
                Err(e) => tracing::warn!(grup_id = g.id, galat = %e, "report terjadwal gagal dibuat"),
            }
        }
    }
    dibuat
}

/// Persetujuan report — dipakai panel DAN tool MCP `setujui_report`.
/// Satu-satunya pemanggil [`kirim_ke_grup`]. Status: hanya dari
/// `menunggu`/`gagal`; sukses -> `terkirim`, gagal kirim -> `gagal`+galat
/// (report tetap dikembalikan Ok supaya pemanggil bisa menampilkan status).
pub async fn setujui_report(report_id: u64) -> Result<ReportGrup, String> {
    let mut report = ReportGrup::find(report_id)
        .await
        .map_err(|_| "report tidak bisa dibaca".to_owned())?
        .ok_or_else(|| "report tidak ditemukan".to_owned())?;
    if report.status != "menunggu" && report.status != "gagal" {
        return Err("report tidak dalam status menunggu persetujuan".to_owned());
    }
    if report.disetujui_pada.is_none() {
        let _ = update!(report {
            disetujui_pada: Some(laravel::now())
        })
        .await;
    }
    match kirim_ke_grup(&report).await {
        Ok(_) => {
            update!(report {
                status: "terkirim",
                dikirim_pada: Some(laravel::now()),
                galat: None::<String>,
            })
            .await
            .map_err(|_| "report terkirim tapi status tidak bisa diperbarui".to_owned())?;
        }
        Err(e) => {
            let pesan = e.pesan();
            let _ = update!(report {
                status: "gagal",
                galat: Some(pesan.as_str())
            })
            .await;
        }
    }
    Ok(report)
}

/// Penolakan report — dipakai panel DAN tool MCP `tolak_report`.
/// Terminal, tidak pernah mengirim ke grup.
pub async fn tolak_report(report_id: u64) -> Result<ReportGrup, String> {
    let mut report = ReportGrup::find(report_id)
        .await
        .map_err(|_| "report tidak bisa dibaca".to_owned())?
        .ok_or_else(|| "report tidak ditemukan".to_owned())?;
    if !matches!(report.status.as_str(), "draf" | "menunggu" | "gagal") {
        return Err("report sudah diputuskan".to_owned());
    }
    update!(report { status: "ditolak" })
        .await
        .map_err(|_| "report tidak bisa diperbarui".to_owned())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::jadwal::*;
    use super::*;

    #[test]
    fn wib_dari_epoch() {
        // 2026-12-04 13:00 UTC = 20:00 WIB.
        assert_eq!(tanggal_wib(1_796_389_200), "2026-12-04");
        assert_eq!(jam_menit_wib(1_796_389_200), "20:00");
        // 2026-12-04 17:30 UTC = 2026-12-05 00:30 WIB (tanggal bergeser).
        assert_eq!(tanggal_wib(1_796_405_400), "2026-12-05");
        assert_eq!(jam_menit_wib(1_796_405_400), "00:30");
        // Epoch 0 = 1970-01-01 07:00 WIB.
        assert_eq!(tanggal_wib(0), "1970-01-01");
        assert_eq!(jam_menit_wib(0), "07:00");
    }

    #[test]
    fn harus_terbit_cocok_dan_tidak() {
        let epoch_0600_wib = 1_796_338_800; // 2026-12-03 23:00 UTC = 2026-12-04 06:00 WIB
        assert_eq!(jam_menit_wib(epoch_0600_wib), "06:00");
        assert!(harus_terbit("06:00", epoch_0600_wib, false));
        assert!(!harus_terbit("06:00", epoch_0600_wib, true)); // sudah ada
        assert!(!harus_terbit("07:00", epoch_0600_wib, false)); // jam beda
        assert!(!harus_terbit("bukan-jam", epoch_0600_wib, false));
    }

    #[test]
    fn template_terisi_semua_placeholder() {
        let isi = isi_template(
            TEMPLATE_BAWAAN,
            "Grup Uji",
            "2026-12-04",
            12,
            5,
            "Ringkasan AI di sini.",
        );
        assert!(isi.contains("Grup Uji"));
        assert!(isi.contains("2026-12-04"));
        assert!(isi.contains("Ringkasan AI di sini."));
        assert!(isi.contains("12"));
        assert!(isi.contains("5 pengirim"));
        assert!(!isi.contains("{{"));
    }
}
