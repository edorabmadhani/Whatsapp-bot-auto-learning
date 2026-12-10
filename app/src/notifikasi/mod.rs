//! Notifikasi panel + alert webhook terkonfigurasi + pengingat tercatat.
//! Webhook alert hanya aktif bila superadmin mengisi Pengaturan
//! `alert_webhook_url` (https publik); tanpa itu notifikasi tetap
//! tersimpan dan tampil di panel (polling).

use laravel::model::create;

use crate::models::{Notifikasi, Pengaturan, Pengingat};

async fn simpan(
    user_id: Option<u64>,
    untuk_platform: bool,
    jenis: &str,
    judul: &str,
    isi: &str,
    usaha_id: Option<u64>,
    kunci_unik: Option<String>,
) {
    if let Some(k) = &kunci_unik {
        let ada = Notifikasi::first_where(Notifikasi::kunci_unik.eq(k.as_str()))
            .await
            .ok()
            .flatten();
        if ada.is_some() {
            return;
        }
    }
    let _ = create!(Notifikasi {
        user_id: user_id,
        untuk_platform: untuk_platform,
        jenis: jenis,
        judul: judul,
        isi: isi,
        usaha_id: usaha_id,
        kunci_unik: kunci_unik.as_deref(),
    })
    .await;
    kirim_webhook(jenis, judul, isi).await;
}

pub async fn untuk_platform(jenis: &str, judul: &str, isi: &str, kunci_unik: Option<String>) {
    simpan(None, true, jenis, judul, isi, None, kunci_unik).await;
}

pub async fn untuk_user(user_id: u64, jenis: &str, judul: &str, isi: &str, kunci_unik: Option<String>) {
    simpan(Some(user_id), false, jenis, judul, isi, None, kunci_unik).await;
}

/// Alert eksternal siap konfigurasi: POST JSON ke webhook superadmin.
/// URL wajib https publik (penjaga SSRF yang sama); gagal = diabaikan,
/// notifikasi panel tetap jadi jalur utama.
pub async fn kirim_webhook(jenis: &str, judul: &str, isi: &str) {
    let url = match Pengaturan::nilai("alert_webhook_url").await {
        Ok(Some(u)) if !u.trim().is_empty() => u.trim().to_owned(),
        _ => return,
    };
    if crate::batas::resolusi_publik(&url).await.is_err() {
        return;
    }
    let _ = laravel::http::client::post(url)
        .json(serde_json::json!({ "jenis": jenis, "judul": judul, "isi": isi, "sumber": "ultiwa" }))
        .timeout(laravel::time::ToSpan::seconds(10))
        .configure_transport(|t| t.redirect(laravel::http::client::reqwest::redirect::Policy::none()).no_proxy())
        .await;
}

/// Catat pengingat sekali per kunci_unik (anti-duplikat scheduler).
/// Mengembalikan true bila baru tercatat.
pub async fn catat_pengingat(
    usaha_id: Option<u64>,
    user_id: Option<u64>,
    jenis: &str,
    kunci_unik: &str,
    pesan: &str,
) -> bool {
    let ada = Pengingat::first_where(Pengingat::kunci_unik.eq(kunci_unik))
        .await
        .ok()
        .flatten();
    if ada.is_some() {
        return false;
    }
    create!(Pengingat {
        usaha_id: usaha_id,
        user_id: user_id,
        jenis: jenis,
        kunci_unik: kunci_unik,
        pesan: pesan,
        terkirim_pada: laravel::now(),
    })
    .await
    .is_ok()
}

/// Sapu pengingat trial/jatuh tempo H-7/H-3/H-1 untuk semua tenant.
/// Dipanggil scheduler harian dan endpoint platform (uji/manual).
pub async fn sapu_pengingat() -> usize {
    use crate::models::{AnggotaUsaha, Usaha};
    let sekarang = laravel::now().timestamp().as_second();
    let mut dibuat = 0usize;
    let semua = Usaha::query().get().await.unwrap_or_default();
    for u in semua.iter().filter(|u| u.aktif && u.status_tenant != "ditangguhkan") {
        let (jenis_dasar, berakhir) = if u.status_tenant == "trial" {
            ("trial", u.trial_berakhir_pada.map(|t| t.as_second()))
        } else {
            ("jatuh_tempo", u.langganan_berakhir_pada.map(|t| t.as_second()))
        };
        let Some(berakhir) = berakhir else { continue };
        let sisa_hari = (berakhir - sekarang).div_euclid(86_400);
        for h in [7i64, 3, 1] {
            if sisa_hari == h {
                let pesan = format!(
                    "Usaha {}: masa {} berakhir dalam {} hari. Perpanjang lewat admin ULTIWA (pembayaran manual).",
                    u.nama,
                    if jenis_dasar == "trial" { "trial" } else { "langganan" },
                    h
                );
                let kunci = format!("{jenis_dasar}:{}:H-{h}:{berakhir}", u.id);
                if catat_pengingat(Some(u.id), None, jenis_dasar, &kunci, &pesan).await {
                    dibuat += 1;
                    let owner = AnggotaUsaha::query()
                        .filter(AnggotaUsaha::usaha_id.eq(u.id) & AnggotaUsaha::peran.eq("owner"))
                        .get()
                        .await
                        .unwrap_or_default();
                    for a in owner {
                        untuk_user(a.user_id, "pengingat", "Pengingat masa aktif", &pesan, Some(kunci.clone())).await;
                    }
                    untuk_platform("pengingat", "Pengingat jatuh tempo", &pesan, Some(format!("platform:{kunci}"))).await;
                }
            }
        }
    }
    dibuat
}
