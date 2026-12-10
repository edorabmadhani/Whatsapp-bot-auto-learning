//! Halaman publik SaaS: paket/harga, status, bantuan, notifikasi saya,
//! status pendaftaran saya (menunggu persetujuan).

use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::akses_login;
use crate::http::balasan;
use crate::http::tenant::{self, PeranTenant};
use crate::models::{Notifikasi, Paket, Pengaturan, TiketBantuan, User};

pub const TOS_VERSI: &str = "draf-2026-12-09";
pub const KONTAK_BANTUAN: &str = "edo.rabmadhani@gmail.com";

fn paket_json(p: &Paket) -> serde_json::Value {
    json!({
        "id": p.id, "nama": p.nama,
        "limit_nomor": p.limit_nomor, "limit_anggota": p.limit_anggota,
        "limit_ai_per_bulan": p.limit_ai_per_bulan,
        "limit_dokumen": p.limit_dokumen, "limit_grup": p.limit_grup,
        "harga_bulanan": p.harga_bulanan,
        "harga_label": match p.harga_bulanan {
            Some(h) => format!("Rp{h}/bulan"),
            None => "Hubungi admin".to_owned(),
        },
    })
}

/// `GET /api/publik/paket` — tanpa login, untuk landing/harga.
pub async fn paket() -> Response {
    let semua = Paket::query()
        .filter(Paket::aktif.eq(true))
        .order_by(Paket::id.asc())
        .get()
        .await
        .unwrap_or_default();
    balasan::ok(json!({
        "items": semua.iter().map(paket_json).collect::<Vec<_>>(),
        "trial_hari": 14,
        "pembayaran": "manual",
        "kontak": KONTAK_BANTUAN,
    }))
    .into_response()
}

/// `GET /api/publik/status` — health publik + catatan SLA beta jujur.
pub async fn status() -> Response {
    let mode = Pengaturan::nilai("pendaftaran").await.ok().flatten();
    let captcha = Pengaturan::nilai("turnstile_site_key")
        .await
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty());
    balasan::ok(json!({
        "status": "operasional",
        "pendaftaran": if mode.as_deref() == Some("terbuka") { "terbuka" } else { "beta_tertutup" },
        "sla": "Beta tertutup: tanpa jaminan SLA. Layanan berjalan di satu server; gangguan dapat terjadi dan ditangani manual oleh admin.",
        "kontak": KONTAK_BANTUAN,
        "tos_versi": TOS_VERSI,
        "captcha_site_key": captcha,
    }))
    .into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct BuatBantuan {
    #[validate(required)]
    pub nama: String,
    #[validate(required)]
    pub email: String,
    #[validate(required)]
    pub subjek: String,
    #[validate(required)]
    pub pesan: String,
    pub captcha_token: Option<String>,
}

/// Verifikasi Turnstile hanya bila secret dikonfigurasi superadmin.
/// Tanpa kunci: tidak memblokir beta tertutup (dilaporkan apa adanya).
pub async fn captcha_lolos(token: Option<&str>) -> bool {
    let secret = match Pengaturan::nilai("turnstile_secret").await {
        Ok(Some(s)) if !s.trim().is_empty() => s,
        _ => return true,
    };
    let Some(token) = token.filter(|t| !t.trim().is_empty()) else {
        return false;
    };
    let hasil = laravel::http::client::post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
        .json(json!({ "secret": secret, "response": token }))
        .timeout(laravel::time::ToSpan::seconds(10))
        .await;
    match hasil {
        Ok(r) => r.json::<serde_json::Value>().map(|v| v["success"] == json!(true)).unwrap_or(false),
        Err(_) => false,
    }
}

/// `POST /api/publik/bantuan` — tiket bantuan tercatat (helpdesk minimal).
pub async fn bantuan_store(auth: Auth<User>, Valid(input): Valid<BuatBantuan>) -> Response {
    let email = input.email.trim().to_lowercase();
    if !email.contains('@') || input.nama.trim().is_empty() || input.pesan.trim().is_empty() {
        return balasan::galat(422, "Nama, email, dan pesan wajib diisi dengan benar");
    }
    if !crate::batas::izinkan_persisten(
        &format!("bantuan:{email}"),
        5,
        std::time::Duration::from_secs(3600),
    )
    .await
    {
        return balasan::galat(429, "Terlalu banyak tiket — coba lagi nanti");
    }
    if !captcha_lolos(input.captcha_token.as_deref()).await {
        return balasan::galat(422, "Verifikasi captcha gagal");
    }
    let user_id = auth.user().await.ok().flatten().map(|u| u.id);
    match create!(TiketBantuan {
        user_id: user_id,
        nama: input.nama.trim(),
        email: email.as_str(),
        subjek: input.subjek.trim(),
        pesan: input.pesan.trim(),
        status: "baru",
    })
    .await
    {
        Ok(t) => {
            crate::notifikasi::untuk_platform(
                "tiket_bantuan",
                "Tiket bantuan baru",
                &format!("{} <{}>: {}", t.nama, t.email, t.subjek),
                Some(format!("tiket:{}", t.id)),
            )
            .await;
            (StatusCode::CREATED, balasan::ok(json!({ "id": t.id, "status": t.status }))).into_response()
        }
        Err(_) => balasan::galat(500, "Tiket tidak bisa disimpan"),
    }
}

/// `GET /api/saya/status-pendaftaran` — polling tanpa login ulang.
pub async fn status_pendaftaran(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    let punya_usaha = akses.ids(PeranTenant::Staf).map(|v| !v.is_empty()).unwrap_or(true);
    let diizinkan = tenant::pendaftaran_diizinkan(&akses.user).await;
    let status = if akses.platform {
        "superadmin"
    } else if punya_usaha {
        "punya_usaha"
    } else if diizinkan {
        "diizinkan"
    } else {
        "menunggu_persetujuan"
    };
    balasan::ok(json!({
        "status": status,
        "pesan": match status {
            "menunggu_persetujuan" => "Akun Anda terdaftar dan menunggu persetujuan admin ULTIWA. Anda belum bisa membuat usaha. Hubungi admin bila sudah lama menunggu; halaman ini memperbarui status otomatis.",
            "diizinkan" => "Anda sudah diizinkan membuat usaha. Silakan lanjut onboarding.",
            _ => "Akun aktif.",
        },
        "kontak": KONTAK_BANTUAN,
        "tos_versi": TOS_VERSI,
    }))
    .into_response()
}

/// `GET /api/saya/notifikasi`
pub async fn notifikasi_index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    let mut semua = Notifikasi::query()
        .filter(Notifikasi::user_id.eq(akses.user.id))
        .order_by(Notifikasi::id.desc())
        .get()
        .await
        .unwrap_or_default();
    if akses.platform {
        let platform = Notifikasi::query()
            .filter(Notifikasi::untuk_platform.eq(true))
            .order_by(Notifikasi::id.desc())
            .get()
            .await
            .unwrap_or_default();
        semua.extend(platform);
        semua.sort_by_key(|n| std::cmp::Reverse(n.id));
    }
    let belum = semua.iter().filter(|n| n.dibaca_pada.is_none()).count();
    let items: Vec<_> = semua
        .iter()
        .take(50)
        .map(|n| {
            json!({
                "id": n.id, "jenis": n.jenis, "judul": n.judul, "isi": n.isi,
                "untuk_platform": n.untuk_platform,
                "dibaca": n.dibaca_pada.is_some(),
                "dibuat_pada": n.created_at.as_second(),
            })
        })
        .collect();
    balasan::ok(json!({ "items": items, "belum_dibaca": belum })).into_response()
}

/// `POST /api/saya/notifikasi/{id}/baca`
pub async fn notifikasi_baca(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    match Notifikasi::find(id).await {
        Ok(Some(mut n)) if n.user_id == Some(akses.user.id) || (akses.platform && n.untuk_platform) => {
            let _ = update!(n { dibaca_pada: laravel::now() }).await;
            balasan::ok(json!({ "id": id, "dibaca": true })).into_response()
        }
        Ok(_) => balasan::galat(404, "Notifikasi tidak ditemukan"),
        Err(_) => balasan::galat(500, "Notifikasi tidak bisa dibaca"),
    }
}
