use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::Ultiwa;
use crate::http::balasan;
use serde_json::json;

use crate::http::tenant;
use crate::models::{Usaha, User};

/// Gabung email superadmin tunggal lama + daftar tambahan dari env.
/// Hasil dinormalisasi huruf kecil, tanpa duplikat, urutan konfigurasi
/// dipertahankan (email pertama = penerima tautan darurat).
fn parse_daftar_superadmin(tunggal: Option<&str>, daftar: Option<&str>) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    for sumber in [tunggal, daftar].into_iter().flatten() {
        for email in sumber.split([',', ';', '\n']) {
            let email = email.trim().to_ascii_lowercase();
            if !email.is_empty() && !hasil.contains(&email) {
                hasil.push(email);
            }
        }
    }
    hasil
}

pub fn daftar_superadmin() -> Vec<String> {
    let binding = laravel::config();
    let config = binding.section::<Ultiwa>();
    parse_daftar_superadmin(
        config.superadmin_email.as_deref(),
        config.superadmin_emails.as_deref(),
    )
}

pub fn superadmin(email: &str) -> bool {
    let email = email.trim();
    !email.is_empty()
        && daftar_superadmin()
            .iter()
            .any(|target| target.eq_ignore_ascii_case(email))
}

/// Email superadmin pertama yang terkonfigurasi (tautan darurat).
pub fn email_superadmin_pertama() -> Option<String> {
    daftar_superadmin().into_iter().next()
}

fn redirect_aman(nilai: &str) -> Option<String> {
    if nilai.starts_with('/') && !nilai.starts_with("//") {
        Some(nilai.to_owned())
    } else {
        None
    }
}

fn ambil_query(uri: &str, kunci: &str) -> Option<String> {
    let query = uri.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == kunci
        {
            return Some(urldecode(v));
        }
    }
    None
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => out.push(b),
                    Err(_) => out.push(bytes[i]),
                }
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Batasi percobaan login per IP klien (header Cloudflare/proxy). Tanpa
/// header (akses lokal langsung) tidak dibatasi.
async fn login_dibatasi(request: &Request) -> bool {
    let ip = request
        .header("cf-connecting-ip")
        .or_else(|| request.header("x-forwarded-for"))
        .map(|v| v.split(',').next().unwrap_or("").trim().to_owned())
        .filter(|v| !v.is_empty());
    match ip {
        Some(ip) => {
            let (maks, jendela) = crate::batas::bawaan::LOGIN;
            !crate::batas::izinkan_persisten(&format!("login:{ip}"), maks, jendela).await
        }
        None => false,
    }
}

pub async fn google(session: Session, request: Request) -> laravel::Result<Redirect> {
    if login_dibatasi(&request).await {
        return Ok(Redirect::to("/masuk?galat=terlalu_sering"));
    }
    if let Some(target) = ambil_query(&request.uri().to_string(), "redirect")
        .and_then(|v| redirect_aman(&v))
    {
        session.put("ultiwa_redirect", target);
    }
    social::redirect(Provider::GOOGLE)
}

pub async fn callback(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    if login_dibatasi(&request).await {
        return Ok(Redirect::to("/masuk?galat=terlalu_sering"));
    }
    let profile = match social::user(Provider::GOOGLE).await {
        Ok(profile) => profile,
        Err(_) => return Ok(Redirect::to("/masuk?galat=akses")),
    };

    let linked = User::first_where(
        User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id),
    )
    .await?;

    let user = match linked {
        Some(user) => Some(user),
        None => {
            let Some(email) = profile.verified_email() else {
                return Ok(Redirect::to("/masuk?galat=akses"));
            };
            if let Some(mut existing) = User::first_where(User::email.eq(email)).await? {
                update!(existing { provider: &profile.provider, provider_id: &profile.id }).await?;
                Some(existing)
            } else {
                let user = create!(User {
                    name: profile.name.as_deref().unwrap_or(email),
                    email: email,
                    email_verified_at: laravel::now(),
                    provider: &profile.provider,
                    provider_id: &profile.id,
                })
                .await?;
                Some(user)
            }
        }
    };

    let Some(user) = user else {
        return Ok(Redirect::to("/masuk?galat=akses"));
    };

    // Akun ditangguhkan ditolak; email bootstrap superadmin dari env
    // selalu boleh masuk agar pemilik lama tidak terkunci keluar.
    if tenant::akun_ditangguhkan(&user) {
        return Ok(Redirect::to("/masuk?galat=akses"));
    }
    let _ = tenant::pastikan_bootstrap_superadmin(&user).await;

    auth.login(&user).remember(true).await?;

    let target = session
        .get::<String>("ultiwa_redirect")
        .and_then(|v| redirect_aman(&v))
        .unwrap_or_else(|| "/".to_owned());

    Ok(Redirect::to(&target))
}

pub async fn saya(auth: Auth<User>) -> Response {
    match auth.user().await {
        Ok(Some(user)) => {
            if tenant::akun_ditangguhkan(&user) {
                return balasan::galat(403, "Akun ditangguhkan");
            }
            let _ = tenant::pastikan_bootstrap_superadmin(&user).await;
            let platform = tenant::adalah_superadmin_platform(&user);
            let anggota = tenant::membership(&user).await.unwrap_or_default();
            let mut membership = Vec::new();
            for a in &anggota {
                if let Ok(Some(u)) = Usaha::find(a.usaha_id).await {
                    membership.push(json!({
                        "usaha_id": u.id,
                        "nama_usaha": u.nama,
                        "peran": a.peran,
                        "status_tenant": u.status_tenant,
                    }));
                }
            }
            let peran_legacy = if platform {
                "superadmin".to_owned()
            } else {
                anggota
                    .first()
                    .map(|a| a.peran.clone())
                    .unwrap_or_else(|| "pengguna".to_owned())
            };
            balasan::ok(json!({
                "id": user.id.to_string(),
                "created_at": user.created_at.to_string(),
                "updated_at": user.updated_at.to_string(),
                "nama": user.name,
                "email": user.email,
                "peran": peran_legacy,
                "peran_platform": if platform { "superadmin" } else { "pengguna" },
                "superadmin_platform": platform,
                "tos_disetujui": user.tos_disetujui_pada.is_some(),
                "status": user.status,
                "aktif": user.status == "aktif" || platform,
                "membership": membership,
            }))
            .into_response()
        }
        _ => balasan::galat(401, "Belum masuk"),
    }
}

pub async fn keluar(auth: Auth<User>) -> Response {
    let _ = auth.logout().await;
    StatusCode::NO_CONTENT.into_response()
}

#[cfg(test)]
mod tests {
    use super::parse_daftar_superadmin;

    #[test]
    fn daftar_superadmin_gabung_tunggal_dan_daftar() {
        let daftar = parse_daftar_superadmin(
            Some("Pemilik@Contoh.id"),
            Some("admin2@contoh.id, ADMIN3@contoh.id;pemilik@contoh.id\nadmin2@contoh.id"),
        );
        assert_eq!(
            daftar,
            vec![
                "pemilik@contoh.id",
                "admin2@contoh.id",
                "admin3@contoh.id"
            ]
        );
    }

    #[test]
    fn daftar_superadmin_kosong_bila_tidak_dikonfigurasi() {
        assert!(parse_daftar_superadmin(None, Some(" , ; \n")).is_empty());
        assert_eq!(
            parse_daftar_superadmin(None, Some("satu@contoh.id")),
            vec!["satu@contoh.id"]
        );
    }
}
