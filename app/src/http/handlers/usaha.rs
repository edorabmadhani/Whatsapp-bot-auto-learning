use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{self, PeranTenant};
use crate::models::{AnggotaUsaha, ModeUsaha, Paket, Pengaturan, Usaha, User};

pub async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => {
            if tenant::akun_ditangguhkan(&user) {
                Err(balasan::galat(403, "Akun ditangguhkan"))
            } else {
                Ok(user)
            }
        }
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

fn ringkasan(u: &Usaha) -> serde_json::Value {
    json!({
        "id": u.id,
        "nama": u.nama,
        "slug": u.slug,
        "aktif": u.aktif,
        "status_tenant": u.status_tenant,
        "paket_id": u.paket_id,
        "trial_berakhir_pada": u.trial_berakhir_pada.map(|t| t.to_string()),
        "langganan_berakhir_pada": u.langganan_berakhir_pada.map(|t| t.to_string()),
    })
}

async fn buat_tenant(
    user: &User,
    nama: &str,
    status_tenant: &str,
    nama_paket: &str,
    trial_hari: Option<i64>,
) -> Result<Usaha, Response> {
    let nama = nama.trim();
    if nama.is_empty() {
        return Err(balasan::galat(422, "nama wajib diisi"));
    }
    let slug = Usaha::slug_unik(nama)
        .await
        .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))?;
    let paket_id = Paket::berdasarkan_nama(nama_paket)
        .await
        .ok()
        .flatten()
        .map(|p| p.id);
    let trial_berakhir_pada = trial_hari.map(|hari| {
        laravel::time::Timestamp::from_second(
            laravel::now().timestamp().as_second() + hari * 86400,
        )
        .unwrap_or_else(|_| laravel::now().into())
    });
    let usaha = create!(Usaha {
        nama: nama,
        slug: slug.as_str(),
        status_tenant: status_tenant,
        paket_id: paket_id,
        trial_berakhir_pada: trial_berakhir_pada,
        dibuat_pada: laravel::now()
    })
    .await
    .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))?;
    create!(AnggotaUsaha {
        usaha_id: usaha.id,
        user_id: user.id,
        peran: "owner",
        status: "aktif",
    })
    .await
    .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))?;
    Ok(usaha)
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = tenant::pastikan_bootstrap_superadmin(&user).await;
    let platform = tenant::adalah_superadmin_platform(&user);
    if platform {
        // Perilaku lama pemilik: usaha Utama selalu ada.
        let _ = Usaha::utama().await;
    }
    let milik: Vec<u64> = if platform {
        Vec::new()
    } else {
        match tenant::membership(&user).await {
            Ok(m) => m.iter().map(|a| a.usaha_id).collect(),
            Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
        }
    };
    let semua = match Usaha::query().order_by(Usaha::id.asc()).get().await {
        Ok(s) => s,
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    let cari = param
        .cari
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let tersaring: Vec<&Usaha> = semua
        .iter()
        .filter(|u| platform || milik.contains(&u.id))
        .filter(|u| param.termasuk_nonaktif == Some(true) || u.aktif)
        .filter(|u| {
            cari.as_deref()
                .map(|c| u.nama.to_lowercase().contains(c))
                .unwrap_or(true)
        })
        .collect();
    let total = tersaring.len() as u64;
    let items: Vec<_> = tersaring
        .into_iter()
        .skip(param.offset() as usize)
        .take(param.per_halaman() as usize)
        .map(ringkasan)
        .collect();
    bungkus(items, total, &param).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanUsaha {
    #[validate(required)]
    pub nama: String,
    /// Persetujuan Syarat & Ketentuan — wajib bagi pengguna non-platform.
    pub setuju_tos: Option<bool>,
}

const MAKS_USAHA_PER_PEMILIK: usize = 3;

/// Gerbang pembuatan tenant oleh pengguna biasa: ToS disetujui, rate
/// limit pendaftaran, dan batas jumlah usaha per pemilik (anti-spam).
async fn gerbang_pembuatan(user: &User, input: &SimpanUsaha) -> Result<(), Response> {
    if !tenant::pendaftaran_diizinkan(user).await {
        crate::notifikasi::untuk_platform(
            "user_menunggu",
            "Pengguna baru menunggu persetujuan",
            &format!("{} <{}> register dan menunggu izin membuat usaha.", user.name, user.email),
            Some(format!("user_menunggu:{}", user.id)),
        )
        .await;
        return Err(balasan::galat(
            403,
            "Akun Anda terdaftar dan menunggu persetujuan admin ULTIWA (beta tertutup). Anda belum bisa membuat usaha. Admin sudah diberi tahu; cek halaman status menunggu atau hubungi edo.rabmadhani@gmail.com.",
        ));
    }
    // Operator platform membuat usaha atas nama sendiri/pelanggan: tidak
    // diminta menyetujui ToS lewat panel.
    if !tenant::adalah_superadmin_platform(user) && input.setuju_tos != Some(true) && user.tos_disetujui_pada.is_none() {
        return Err(balasan::galat(422, "Anda harus menyetujui Syarat & Ketentuan (setuju_tos)"));
    }
    let (maks, jendela) = crate::batas::bawaan::PENDAFTARAN;
    if !crate::batas::izinkan_persisten(&format!("daftar:{}", user.email), maks, jendela).await {
        return Err(balasan::galat(429, "Terlalu banyak percobaan membuat usaha — coba lagi nanti"));
    }
    let punya = tenant::membership(user)
        .await
        .map_err(|_| balasan::galat(500, "Usaha tidak bisa disimpan"))?
        .iter()
        .filter(|a| a.peran == "owner")
        .count();
    if punya >= MAKS_USAHA_PER_PEMILIK {
        return Err(balasan::galat(422, "Batas jumlah usaha per akun tercapai"));
    }
    if user.tos_disetujui_pada.is_none() && input.setuju_tos == Some(true) {
        let mut salinan = user.clone();
        let _ = update!(salinan {
            tos_disetujui_pada: laravel::now(),
            tos_versi: Some(crate::http::handlers::publik::TOS_VERSI),
        })
        .await;
    }
    Ok(())
}

/// Onboarding SaaS: pengguna tanpa membership membuat usaha pertama,
/// otomatis owner, trial 14 hari, paket Starter. Pengguna yang sudah
/// punya membership ditolak agar tidak membuat duplikat tanpa sengaja.
pub async fn onboarding(auth: Auth<User>, Valid(input): Valid<SimpanUsaha>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    match tenant::membership(&user).await {
        Ok(m) if !m.is_empty() => {
            return balasan::galat(422, "Sudah punya usaha; onboarding hanya untuk usaha pertama");
        }
        Ok(_) => {}
        Err(_) => return balasan::galat(500, "Usaha tidak bisa disimpan"),
    }
    if let Err(r) = gerbang_pembuatan(&user, &input).await {
        return r;
    }
    match buat_tenant(&user, &input.nama, "trial", "Starter", Some(14)).await {
        Ok(u) => {
            crate::audit::catat_user(&user, "usaha.buat", Some(u.id), Some(("usaha", u.id)), None).await;
            let _ = crate::notifikasi::catat_pengingat(
                Some(u.id), Some(user.id), "selamat_datang",
                &format!("selamat_datang:{}", u.id),
                "Selamat datang di ULTIWA. Usaha Anda aktif masa trial 14 hari paket Starter. Hubungkan nomor WhatsApp untuk mulai.",
            ).await;
            crate::notifikasi::untuk_user(
                user.id, "selamat_datang", "Selamat datang di ULTIWA",
                "Usaha Anda aktif masa trial 14 hari paket Starter. Hubungkan nomor WhatsApp untuk mulai.",
                Some(format!("selamat_datang:{}", u.id)),
            ).await;
            (StatusCode::CREATED, balasan::ok(ringkasan(&u))).into_response()
        }
        Err(r) => r,
    }
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanUsaha>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let _ = tenant::pastikan_bootstrap_superadmin(&user).await;
    if tenant::adalah_superadmin_platform(&user) {
        match Pengaturan::ambil().await {
            Ok(s) if s.mode_usaha == ModeUsaha::Satu => {
                return balasan::galat(422, "Mode satu usaha: hanya ada usaha Utama");
            }
            Ok(_) => {}
            Err(_) => return balasan::galat(500, "Pengaturan tidak bisa dibaca"),
        }
        return match buat_tenant(&user, &input.nama, "aktif", "Pro", None).await {
            Ok(u) => (StatusCode::CREATED, balasan::ok(ringkasan(&u))).into_response(),
            Err(r) => r,
        };
    }
    let anggota = match tenant::membership(&user).await {
        Ok(m) => m,
        Err(_) => return balasan::galat(500, "Usaha tidak bisa disimpan"),
    };
    if !anggota.is_empty() && !anggota.iter().any(|a| a.peran == "owner") {
        return balasan::galat(422, "Hanya owner yang bisa membuat usaha tambahan");
    }
    // Usaha pertama lewat endpoint lama = onboarding trial.
    if let Err(r) = gerbang_pembuatan(&user, &input).await {
        return r;
    }
    match buat_tenant(&user, &input.nama, "trial", "Starter", Some(14)).await {
        Ok(u) => {
            crate::audit::catat_user(&user, "usaha.buat", Some(u.id), Some(("usaha", u.id)), None).await;
            let _ = crate::notifikasi::catat_pengingat(
                Some(u.id), Some(user.id), "selamat_datang",
                &format!("selamat_datang:{}", u.id),
                "Selamat datang di ULTIWA. Usaha Anda aktif masa trial 14 hari paket Starter. Hubungkan nomor WhatsApp untuk mulai.",
            ).await;
            crate::notifikasi::untuk_user(
                user.id, "selamat_datang", "Selamat datang di ULTIWA",
                "Usaha Anda aktif masa trial 14 hari paket Starter. Hubungkan nomor WhatsApp untuk mulai.",
                Some(format!("selamat_datang:{}", u.id)),
            ).await;
            (StatusCode::CREATED, balasan::ok(ringkasan(&u))).into_response()
        }
        Err(r) => r,
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahUsaha {
    pub nama: Option<String>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahUsaha>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if let Err(r) = tenant::wajib_tenant(&user, id, PeranTenant::Admin).await {
        return r;
    }
    let ditemukan = Usaha::find(id).await;
    let mut u = match ditemukan {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    if let Some(nama) = input.nama.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let slug = match Usaha::slug_unik(nama).await {
            Ok(s) => s,
            Err(_) => return balasan::galat(500, "Usaha tidak bisa disimpan"),
        };
        let slug = if crate::models::usaha::buat_slug(nama) == u.slug {
            u.slug.clone()
        } else {
            slug
        };
        if update!(u {
            nama: nama,
            slug: slug.as_str()
        })
        .await
        .is_err()
        {
            return balasan::galat(500, "Usaha tidak bisa disimpan");
        }
    }
    if let Some(aktif) = input.aktif {
        if update!(u { aktif: aktif }).await.is_err() {
            return balasan::galat(500, "Usaha tidak bisa disimpan");
        }
    }
    balasan::ok(ringkasan(&u)).into_response()
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let user = match wajib_login(&auth).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    // Menghapus usaha = keputusan owner (admin tidak cukup).
    if let Err(r) = tenant::wajib_tenant(&user, id, PeranTenant::Owner).await {
        return r;
    }
    let ditemukan = Usaha::find(id).await;
    let mut u = match ditemukan {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    crate::audit::catat_user(&user, "usaha.hapus", Some(id), Some(("usaha", id)), None).await;
    // Tenant biasa: penghapusan LUNAK — usaha dinonaktifkan dan
    // ditangguhkan, data tetap utuh dan bisa dipulihkan/diekspor oleh
    // admin platform. Hapus permanen hanya oleh superadmin platform.
    if !tenant::adalah_superadmin_platform(&user) {
        return match update!(u {
            aktif: false,
            status_tenant: "ditangguhkan"
        })
        .await
        {
            Ok(_) => StatusCode::NO_CONTENT.into_response(),
            Err(_) => balasan::galat(500, "Usaha tidak bisa dihapus"),
        };
    }
    if u.slug == "utama" && tenant::adalah_superadmin_platform(&user) {
        if let Ok(s) = Pengaturan::ambil().await {
            if s.mode_usaha == ModeUsaha::Satu {
                return balasan::galat(422, "Usaha Utama tidak bisa dihapus pada mode satu usaha");
            }
        }
    }
    match u.delete().await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Usaha tidak bisa dihapus"),
    }
}
