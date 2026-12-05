//! Jadwal Latihan 24 Jam (perintah pemilik 2026-12-05): sesi latihan/ujian
//! dibuat otomatis oleh scheduler tanpa menekan Mulai Sesi.
//!
//! Pola dua-duanya dihitung dalam WIB (UTC+7 tetap, sama seperti
//! `report::jadwal`): `interval` = tiap N jam dari titik jalan terakhir,
//! `harian` = tiap hari pada jam `HH:MM` WIB. Fungsi hitung murni (tanpa
//! DB/jam sistem) supaya teruji unit; [`proses_jadwal`] adalah tik
//! scheduler-nya — dipanggil perintah konsol `latihan:jadwal` tiap menit.

use laravel::model::{create, update};
use laravel::time::Timestamp;
use serde_json::json;

use crate::models::{JadwalLatihan, PesanLatihan, SesiLatihan};

/// Geser WIB terhadap UTC (detik).
const GESER_WIB: i64 = 7 * 3600;

/// Parse "HH:MM" ketat → detik sejak tengah malam WIB. None bila tak sah.
pub fn parse_jam_harian(teks: &str) -> Option<i64> {
    let (j, m) = teks.trim().split_once(':')?;
    if j.len() != 2 || m.len() != 2 {
        return None;
    }
    let jam: i64 = j.parse().ok()?;
    let menit: i64 = m.parse().ok()?;
    if !(0..=23).contains(&jam) || !(0..=59).contains(&menit) {
        return None;
    }
    Some(jam * 3600 + menit * 60)
}

/// Epoch jalan berikutnya setelah `dari` (epoch detik UTC).
/// - interval: `dari + interval_jam jam`.
/// - harian: kemunculan `jam_harian` WIB berikutnya yang KETAT setelah
///   `dari` (hari yang sama bila belum lewat, selain itu besok).
pub fn hitung_berikutnya(jenis: &str, interval_jam: Option<i64>, jam_harian: Option<&str>, dari: i64) -> Option<i64> {
    match jenis {
        "interval" => {
            let n = interval_jam?;
            if !(1..=24).contains(&n) {
                return None;
            }
            Some(dari + n * 3600)
        }
        "harian" => {
            let detik_hari = parse_jam_harian(jam_harian?)?;
            let lokal = dari + GESER_WIB;
            let awal_hari = lokal.div_euclid(86_400) * 86_400;
            let mut kandidat = awal_hari + detik_hari;
            if kandidat <= lokal {
                kandidat += 86_400;
            }
            Some(kandidat - GESER_WIB)
        }
        _ => None,
    }
}

/// Validasi gabungan untuk API + MCP. Mengembalikan pesan galat siap tampil.
pub fn validasi(
    mode: &str,
    jenis: &str,
    interval_jam: Option<i64>,
    jam_harian: Option<&str>,
    jumlah_giliran: i64,
) -> Result<(), String> {
    if mode != "latihan" && mode != "ujian" {
        return Err("mode harus latihan atau ujian".to_owned());
    }
    if !(1..=10).contains(&jumlah_giliran) {
        return Err("jumlah_giliran harus antara 1 dan 10".to_owned());
    }
    match jenis {
        "interval" => match interval_jam {
            Some(n) if (1..=24).contains(&n) => Ok(()),
            _ => Err("interval_jam wajib antara 1 dan 24 untuk jenis interval".to_owned()),
        },
        "harian" => match jam_harian {
            Some(t) if parse_jam_harian(t).is_some() => Ok(()),
            _ => Err("jam_harian wajib berformat HH:MM (00:00–23:59) untuk jenis harian".to_owned()),
        },
        _ => Err("jenis harus interval atau harian".to_owned()),
    }
}

fn cap(epoch: i64) -> Timestamp {
    Timestamp::from_second(epoch).unwrap_or_else(|_| laravel::now().into())
}

/// Sesi jadwal dinyatakan gagal bila juri/AI menutupnya dengan ringkasan
/// galat, atau tidak ada satu pun balasan CS (tak ada yang terlatih).
fn sesi_gagal(sesi: &SesiLatihan, jumlah_cs: usize) -> bool {
    if jumlah_cs == 0 {
        return true;
    }
    let ringkasan = sesi.ringkasan_juri.as_deref().unwrap_or("");
    [
        "AI siswa gagal",
        "AI juri gagal",
        "AI siswa membalas kosong",
        "fungsi ",
        "provider fungsi",
        "pesan latihan tidak bisa disimpan",
    ]
    .iter()
    .any(|p| ringkasan.starts_with(p))
}

/// Tik scheduler: proses semua jadwal aktif yang sudah jatuh tempo pada
/// `sekarang` (epoch detik UTC). Mengembalikan jumlah sesi yang dibuat.
pub async fn proses_jadwal(sekarang: i64) -> usize {
    let semua = JadwalLatihan::query()
        .filter(JadwalLatihan::aktif.eq(true))
        .order_by(JadwalLatihan::id.asc())
        .get()
        .await
        .unwrap_or_default();
    let mut dibuat = 0;
    for mut j in semua {
        let berikut = j.berikutnya_jalan_pada.as_ref().map(|t| t.as_second());
        match berikut {
            // Jadwal tanpa titik berikut (data lama): tetapkan dari sekarang.
            None => {
                if let Some(b) = hitung_berikutnya(&j.jenis, j.interval_jam, j.jam_harian.as_deref(), sekarang) {
                    let _ = update!(j {
                        berikutnya_jalan_pada: Some(cap(b))
                    })
                    .await;
                }
                continue;
            }
            Some(b) if b > sekarang => continue,
            _ => {}
        }

        // Sesi terakhir dari jadwal ini menentukan lewati / evaluasi.
        let terakhir = SesiLatihan::query()
            .filter(SesiLatihan::jadwal_id.eq(j.id))
            .order_by(SesiLatihan::id.desc())
            .first()
            .await
            .ok()
            .flatten();

        if let Some(s) = &terakhir {
            if s.status == "berjalan" {
                // Masih berjalan: lewati putaran ini, geser ke slot berikut.
                crate::log_error::catat(
                    crate::log_error::PERINGATAN,
                    crate::log_error::LATIHAN,
                    &format!(
                        "Jadwal latihan #{} dilewati: sesi sebelumnya (#{}) masih berjalan",
                        j.id, s.id
                    ),
                    Some(json!({ "jadwal_id": j.id, "sesi_id": s.id })),
                    Some(j.usaha_id),
                    None,
                )
                .await;
                if let Some(b) = hitung_berikutnya(&j.jenis, j.interval_jam, j.jam_harian.as_deref(), sekarang) {
                    let _ = update!(j {
                        berikutnya_jalan_pada: Some(cap(b))
                    })
                    .await;
                }
                continue;
            }
            // Evaluasi hasil sesi selesai — sekali per sesi.
            if s.status == "selesai" && j.sesi_dievaluasi_id != Some(s.id) {
                let jumlah_cs = PesanLatihan::query()
                    .filter(PesanLatihan::sesi_id.eq(s.id))
                    .filter(PesanLatihan::peran.eq("cs".to_owned()))
                    .count()
                    .await
                    .unwrap_or(0) as usize;
                let gagal = sesi_gagal(s, jumlah_cs);
                let beruntun = if gagal { j.kegagalan_beruntun + 1 } else { 0 };
                let sid = s.id;
                if gagal && beruntun == 3 {
                    crate::log_error::catat(
                        crate::log_error::PERINGATAN,
                        crate::log_error::LATIHAN,
                        &format!(
                            "Jadwal latihan #{} gagal 3 kali beruntun (terakhir sesi #{}) — periksa fungsi AI siswa/juri",
                            j.id, sid
                        ),
                        Some(json!({ "jadwal_id": j.id, "sesi_id": sid, "kegagalan_beruntun": beruntun })),
                        Some(j.usaha_id),
                        None,
                    )
                    .await;
                }
                let _ = update!(j {
                    kegagalan_beruntun: beruntun,
                    sesi_dievaluasi_id: Some(sid),
                })
                .await;
            }
        }

        // Buat sesi lewat jalur yang sama dengan tombol Mulai Sesi.
        let sesi = match create!(SesiLatihan {
            usaha_id: j.usaha_id,
            mode: j.mode.as_str(),
            topik: j.topik.as_deref(),
            status: "berjalan",
            jumlah_giliran: j.jumlah_giliran,
            jadwal_id: Some(j.id),
            dibuat_pada: laravel::now(),
        })
        .await
        {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _ = crate::latihan::JalankanLatihan { sesi_id: sesi.id }.dispatch().await;
        dibuat += 1;
        let berikut_baru = hitung_berikutnya(&j.jenis, j.interval_jam, j.jam_harian.as_deref(), sekarang);
        let _ = update!(j {
            terakhir_jalan_pada: Some(cap(sekarang)),
            berikutnya_jalan_pada: berikut_baru.map(cap),
        })
        .await;
    }
    dibuat
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2025-12-12 03:00:00 UTC = 10:00:00 WIB.
    const JAM10_WIB: i64 = 1_765_508_400;

    #[test]
    fn interval_menambah_jam() {
        assert_eq!(
            hitung_berikutnya("interval", Some(6), None, JAM10_WIB),
            Some(JAM10_WIB + 6 * 3600)
        );
        assert_eq!(
            hitung_berikutnya("interval", Some(1), None, JAM10_WIB),
            Some(JAM10_WIB + 3600)
        );
        assert_eq!(
            hitung_berikutnya("interval", Some(24), None, JAM10_WIB),
            Some(JAM10_WIB + 86_400)
        );
        assert_eq!(hitung_berikutnya("interval", Some(0), None, JAM10_WIB), None);
        assert_eq!(hitung_berikutnya("interval", Some(25), None, JAM10_WIB), None);
        assert_eq!(hitung_berikutnya("interval", None, None, JAM10_WIB), None);
    }

    #[test]
    fn harian_hari_sama_bila_belum_lewat() {
        // Sekarang 10:00 WIB, jam harian 16:30 → hari ini 16:30 WIB = 09:30 UTC.
        let hasil = hitung_berikutnya("harian", None, Some("16:30"), JAM10_WIB).unwrap();
        assert_eq!(hasil, JAM10_WIB + 6 * 3600 + 30 * 60);
    }

    #[test]
    fn harian_besok_bila_sudah_lewat() {
        // Sekarang 10:00 WIB, jam harian 07:00 → besok 07:00 WIB.
        let hasil = hitung_berikutnya("harian", None, Some("07:00"), JAM10_WIB).unwrap();
        assert_eq!(hasil, JAM10_WIB + 21 * 3600);
    }

    #[test]
    fn harian_persis_di_jam_itu_masuk_besok() {
        // Ketat setelah `dari`: tepat 07:00 WIB → besok 07:00 WIB.
        let jam7 = JAM10_WIB - 3 * 3600; // 07:00 WIB
        let hasil = hitung_berikutnya("harian", None, Some("07:00"), jam7).unwrap();
        assert_eq!(hasil, jam7 + 86_400);
    }

    #[test]
    fn harian_lewat_tengah_malam_wib() {
        // 23:30 WIB; jam harian 00:15 → besok 00:15 WIB.
        let malam = JAM10_WIB + 13 * 3600 + 30 * 60; // 23:30 WIB
        let hasil = hitung_berikutnya("harian", None, Some("00:15"), malam).unwrap();
        assert_eq!(hasil, malam + 45 * 60);
    }

    #[test]
    fn parse_dan_validasi() {
        assert_eq!(parse_jam_harian("07:00"), Some(7 * 3600));
        assert_eq!(parse_jam_harian("23:59"), Some(23 * 3600 + 59 * 60));
        assert_eq!(parse_jam_harian("24:00"), None);
        assert_eq!(parse_jam_harian("7:00"), None);
        assert_eq!(parse_jam_harian("07:60"), None);
        assert!(validasi("latihan", "interval", Some(6), None, 5).is_ok());
        assert!(validasi("ujian", "harian", None, Some("07:00"), 10).is_ok());
        assert!(validasi("latihan", "interval", None, None, 5).is_err());
        assert!(validasi("latihan", "interval", Some(25), None, 5).is_err());
        assert!(validasi("latihan", "harian", None, None, 5).is_err());
        assert!(validasi("latihan", "harian", None, Some("9:99"), 5).is_err());
        assert!(validasi("salah", "interval", Some(6), None, 5).is_err());
        assert!(validasi("latihan", "interval", Some(6), None, 11).is_err());
    }
}
