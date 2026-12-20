//! Otorisasi mode mandiri (self-hosted). Satu instalasi = satu pemilik:
//! setiap akun aktif yang berhasil masuk adalah administrator penuh untuk
//! semua usaha di instalasi ini. Akun dibuat lewat perintah CLI
//! `pengguna:buat`, atau lewat login Google untuk email yang terdaftar di
//! `WABOT_ADMIN_EMAILS`.
//!
//! API `Akses` dipertahankan agar handler tetap menyaring dan memeriksa
//! objek lewat satu pintu; di mode mandiri semua pemeriksaan lolos untuk
//! akun aktif.

use laravel::http::Response;

use crate::http::balasan;
use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeranTenant {
    Staf = 1,
    Admin = 2,
    Owner = 3,
}

impl PeranTenant {
    pub fn as_str(&self) -> &'static str {
        match self {
            PeranTenant::Staf => "staf",
            PeranTenant::Admin => "admin",
            PeranTenant::Owner => "owner",
        }
    }
}

/// Di mode mandiri setiap akun aktif adalah administrator instalasi.
pub fn adalah_superadmin_platform(user: &User) -> bool {
    !akun_ditangguhkan(user)
}

pub fn akun_ditangguhkan(user: &User) -> bool {
    user.status != "aktif"
}

/// Konteks akses satu request.
pub struct Akses {
    pub user: User,
    pub platform: bool,
}

impl Akses {
    pub fn muat(user: User) -> Akses {
        let platform = adalah_superadmin_platform(&user);
        Akses { user, platform }
    }

    pub fn peran_di(&self, _usaha_id: u64) -> Option<PeranTenant> {
        self.platform.then_some(PeranTenant::Owner)
    }

    pub fn boleh(&self, usaha_id: u64, minimum: PeranTenant) -> bool {
        self.peran_di(usaha_id).is_some_and(|p| p >= minimum)
    }

    pub fn boleh_opt(&self, _usaha_id: Option<u64>, _minimum: PeranTenant) -> bool {
        self.platform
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

    /// `None` = semua usaha (query tidak perlu disaring); akun nonaktif
    /// tidak mendapat usaha apa pun.
    pub fn ids(&self, _minimum: PeranTenant) -> Option<Vec<u64>> {
        if self.platform { None } else { Some(Vec::new()) }
    }
}

/// Saring query ke usaha yang boleh diakses pemanggil:
/// `saring_tenant!(query, Model::usaha_id, &akses)`.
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

/// `let akses = akses_login!(auth);` — login + konteks akses, atau
/// langsung `return` respons 401/403.
#[macro_export]
macro_rules! akses_login {
    ($auth:expr) => {
        match $crate::http::tenant::akses(&$auth).await {
            Ok(a) => a,
            Err(r) => return r,
        }
    };
}

pub async fn akses(auth: &laravel::auth::Auth<User>) -> Result<Akses, Response> {
    let user = crate::http::handlers::usaha::wajib_login(auth).await?;
    Ok(Akses::muat(user))
}

/// Wajibkan peran minimum pada usaha; selain itu 404.
pub async fn wajib_tenant(
    user: &User,
    usaha_id: u64,
    minimum: PeranTenant,
) -> Result<PeranTenant, Response> {
    match Akses::muat(user.clone()).peran_di(usaha_id) {
        Some(peran) if peran >= minimum => Ok(peran),
        _ => Err(balasan::galat(404, "Tidak ditemukan")),
    }
}
