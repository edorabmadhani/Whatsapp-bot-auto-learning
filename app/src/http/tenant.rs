//! Otorisasi tenant SaaS terpusat (Fase 1 fondasi, dipakai Fase 2
//! isolasi menyeluruh). Konteks tenant selalu diambil dari membership
//! pengguna yang login, bukan dari `usaha_id` kiriman klien. Objek
//! milik tenant lain menjawab 404 agar keberadaannya tidak bocor.

use laravel::http::Response;
use laravel::model::{create, update};

use crate::http::balasan;
use crate::http::handlers::masuk;
use crate::models::{AnggotaUsaha, Usaha, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeranTenant {
    Staf = 1,
    Admin = 2,
    Owner = 3,
}

impl PeranTenant {
    pub fn parse(nilai: &str) -> Option<PeranTenant> {
        match nilai {
            "staf" => Some(PeranTenant::Staf),
            "admin" => Some(PeranTenant::Admin),
            "owner" => Some(PeranTenant::Owner),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PeranTenant::Staf => "staf",
            PeranTenant::Admin => "admin",
            PeranTenant::Owner => "owner",
        }
    }
}

/// Superadmin platform: penanda di database, atau email bootstrap dari
/// env `ULTIWA_SUPERADMIN_EMAIL`/`ULTIWA_SUPERADMIN_EMAILS` (pemilik lama tidak boleh terkunci
/// keluar hanya karena kolom baru belum terisi).
pub fn adalah_superadmin_platform(user: &User) -> bool {
    user.superadmin_platform || masuk::superadmin(&user.email)
}

pub fn akun_ditangguhkan(user: &User) -> bool {
    user.status == "ditangguhkan" && !masuk::superadmin(&user.email)
}

/// Selaraskan bootstrap pemilik lama: tandai superadmin platform dan
/// pastikan ia owner usaha Utama yang sudah ada. Idempoten.
pub async fn pastikan_bootstrap_superadmin(user: &User) -> laravel::Result<()> {
    if !masuk::superadmin(&user.email) {
        return Ok(());
    }
    if !user.superadmin_platform || user.status != "aktif" {
        let mut salinan = user.clone();
        update!(salinan { superadmin_platform: true, status: "aktif" }).await?;
    }
    if let Some(utama) = Usaha::first_where(Usaha::slug.eq("utama")).await? {
        let sudah = AnggotaUsaha::first_where(
            AnggotaUsaha::usaha_id.eq(utama.id) & AnggotaUsaha::user_id.eq(user.id),
        )
        .await?;
        if sudah.is_none() {
            create!(AnggotaUsaha {
                usaha_id: utama.id,
                user_id: user.id,
                peran: "owner",
                status: "aktif",
            })
            .await?;
        }
    }
    Ok(())
}

/// Membership aktif pengguna, urut usaha_id.
pub async fn membership(user: &User) -> laravel::Result<Vec<AnggotaUsaha>> {
    let mut daftar: Vec<AnggotaUsaha> = AnggotaUsaha::query()
        .filter(AnggotaUsaha::user_id.eq(user.id) & AnggotaUsaha::status.eq("aktif"))
        .get()
        .await?;
    daftar.sort_by_key(|a| a.usaha_id);
    Ok(daftar)
}

pub async fn peran_di(user: &User, usaha_id: u64) -> laravel::Result<Option<PeranTenant>> {
    if adalah_superadmin_platform(user) {
        return Ok(Some(PeranTenant::Owner));
    }
    let anggota = AnggotaUsaha::first_where(
        AnggotaUsaha::usaha_id.eq(usaha_id)
            & AnggotaUsaha::user_id.eq(user.id)
            & AnggotaUsaha::status.eq("aktif"),
    )
    .await?;
    Ok(anggota.and_then(|a| PeranTenant::parse(&a.peran)))
}

/// Pendaftaran usaha baru (beta tertutup). Mode `pendaftaran` di
/// Pengaturan: "terbuka" = siapa saja yang login; selain itu (default,
/// termasuk belum diatur) = hanya email di `pendaftaran_email` dan
/// superadmin platform. Undangan ke usaha yang sudah ada tidak terpengaruh.
pub async fn pendaftaran_diizinkan(user: &User) -> bool {
    use crate::models::Pengaturan;
    if adalah_superadmin_platform(user) {
        return true;
    }
    if Pengaturan::nilai("pendaftaran").await.ok().flatten().as_deref() == Some("terbuka") {
        return true;
    }
    let daftar = Pengaturan::nilai("pendaftaran_email").await.ok().flatten().unwrap_or_default();
    daftar.split([',', ';', '\n']).any(|e| e.trim().eq_ignore_ascii_case(&user.email))
}

/// Konteks akses satu request: pengguna + peran per tenant, dimuat
/// SEKALI dari membership (bukan dari kiriman klien). Dipakai semua
/// handler Fase 2 untuk menyaring query daftar dan memeriksa objek.
pub struct Akses {
    pub user: User,
    pub platform: bool,
    peran: std::collections::HashMap<u64, PeranTenant>,
}

impl Akses {
    pub async fn muat(user: User) -> laravel::Result<Akses> {
        let platform = adalah_superadmin_platform(&user);
        let mut peran = std::collections::HashMap::new();
        for a in membership(&user).await? {
            if let Some(p) = PeranTenant::parse(&a.peran) {
                peran.insert(a.usaha_id, p);
            }
        }
        Ok(Akses { user, platform, peran })
    }

    pub fn peran_di(&self, usaha_id: u64) -> Option<PeranTenant> {
        if self.platform {
            return Some(PeranTenant::Owner);
        }
        self.peran.get(&usaha_id).copied()
    }

    pub fn boleh(&self, usaha_id: u64, minimum: PeranTenant) -> bool {
        self.peran_di(usaha_id).is_some_and(|p| p >= minimum)
    }

    /// Objek tanpa usaha (data platform/warisan) hanya untuk platform.
    pub fn boleh_opt(&self, usaha_id: Option<u64>, minimum: PeranTenant) -> bool {
        match usaha_id {
            Some(id) => self.boleh(id, minimum),
            None => self.platform,
        }
    }

    /// 404 (bukan 403) bila tidak punya hak: keberadaan objek tidak bocor.
    pub fn wajib(&self, usaha_id: u64, minimum: PeranTenant) -> Result<(), Response> {
        if self.boleh(usaha_id, minimum) {
            Ok(())
        } else {
            Err(balasan::galat(404, "Tidak ditemukan"))
        }
    }

    pub fn wajib_opt(&self, usaha_id: Option<u64>, minimum: PeranTenant) -> Result<(), Response> {
        if self.boleh_opt(usaha_id, minimum) {
            Ok(())
        } else {
            Err(balasan::galat(404, "Tidak ditemukan"))
        }
    }

    pub fn wajib_platform(&self) -> Result<(), Response> {
        if self.platform {
            Ok(())
        } else {
            Err(balasan::galat(404, "Tidak ditemukan"))
        }
    }

    /// Id tenant yang boleh diakses dengan peran minimum; `None` = semua
    /// (superadmin platform) sehingga query tidak perlu disaring.
    pub fn ids(&self, minimum: PeranTenant) -> Option<Vec<u64>> {
        if self.platform {
            return None;
        }
        let mut ids: Vec<u64> = self
            .peran
            .iter()
            .filter(|(_, p)| **p >= minimum)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        Some(ids)
    }
}

/// Saring query ke tenant yang boleh diakses pemanggil:
/// `saring_tenant!(query, Model::usaha_id, &akses)`. Tanpa tenant ->
/// tidak ada baris (id 0 tidak pernah ada). Superadmin platform: tanpa saringan.
#[macro_export]
macro_rules! saring_tenant {
    ($q:expr, $kolom:expr, $akses:expr) => {{
        let q = $q;
        match $akses.ids($crate::http::tenant::PeranTenant::Staf) {
            None => q,
            Some(ids) => {
                let mut iter = ids.into_iter();
                let mut f = $kolom.eq(iter.next().unwrap_or(0));
                for id in iter {
                    f = f | $kolom.eq(id);
                }
                q.filter(f)
            }
        }
    }};
}

/// `let akses = akses_login!(auth);` — login + konteks tenant, atau
/// langsung `return` respons 401/403/500.
#[macro_export]
macro_rules! akses_login {
    ($auth:expr) => {
        match $crate::http::tenant::akses(&$auth).await {
            Ok(a) => a,
            Err(r) => return r,
        }
    };
}

/// Login + tangguhkan akun + muat konteks akses. Pengganti
/// `wajib_login` untuk semua handler tenant.
pub async fn akses(auth: &laravel::auth::Auth<User>) -> Result<Akses, Response> {
    let user = crate::http::handlers::usaha::wajib_login(auth).await?;
    Akses::muat(user)
        .await
        .map_err(|_| balasan::galat(500, "Otorisasi tenant tidak bisa dibaca"))
}

/// Wajibkan peran minimum pada tenant; selain itu 404 (bukan 403)
/// supaya tenant lain tidak bisa memastikan objek itu ada.
pub async fn wajib_tenant(
    user: &User,
    usaha_id: u64,
    minimum: PeranTenant,
) -> Result<PeranTenant, Response> {
    match peran_di(user, usaha_id).await {
        Ok(Some(peran)) if peran >= minimum => Ok(peran),
        Ok(_) => Err(balasan::galat(404, "Tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Otorisasi tenant tidak bisa dibaca")),
    }
}
