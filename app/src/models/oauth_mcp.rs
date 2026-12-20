use laravel::model::model;
use laravel::time::Timestamp;

use super::token_mcp::hash_token;

pub const CAKUPAN_BACA: &str = "mcp:baca";
pub const CAKUPAN_TULIS: &str = "mcp:tulis";
pub const CAKUPAN_HAPUS: &str = "mcp:hapus";
/// Cakupan khusus control-plane: hanya untuk tool pencabutan kredensial
/// (cabut_token_mcp / cabut_klien_oauth). Tidak tersirat dari mcp:hapus.
pub const CAKUPAN_ADMIN: &str = "mcp:admin";
pub const SEMUA_CAKUPAN: [&str; 4] = [CAKUPAN_BACA, CAKUPAN_TULIS, CAKUPAN_HAPUS, CAKUPAN_ADMIN];

/// Saring daftar cakupan yang diminta ke yang dikenal; urutan baku
/// baca, tulis, hapus, admin. Kosong berarti klien tidak meminta
/// cakupan apa pun.
pub fn saring_cakupan(mentah: &str) -> Vec<String> {
    let diminta: Vec<&str> = mentah.split_whitespace().collect();
    SEMUA_CAKUPAN
        .iter()
        .filter(|c| diminta.contains(c))
        .map(|c| c.to_string())
        .collect()
}

/// Cakupan yang lebih tinggi mencakup yang lebih rendah untuk hak data:
/// mcp:hapus ⊃ mcp:tulis ⊃ mcp:baca. mcp:admin berdiri sendiri (tidak
/// tersirat dari, dan tidak menyiratkan, cakupan data di fungsi ini —
/// kecuali kebutuhan admin hanya dipenuhi admin).
pub fn punya_cakupan(cakupan: &str, butuh: &str) -> bool {
    let milik: Vec<&str> = cakupan.split_whitespace().collect();
    if milik.contains(&butuh) {
        return true;
    }
    match butuh {
        CAKUPAN_BACA => milik.contains(&CAKUPAN_TULIS) || milik.contains(&CAKUPAN_HAPUS),
        CAKUPAN_TULIS => milik.contains(&CAKUPAN_HAPUS),
        _ => false,
    }
}

/// Tingkat hak data (untuk aturan non-eskalasi pencabutan):
/// baca = 1, tulis = 2, hapus = 3. mcp:admin bukan hak data sehingga
/// tidak menaikkan tingkat ini.
pub fn tingkat_cakupan(cakupan: &str) -> u8 {
    let milik: Vec<&str> = cakupan.split_whitespace().collect();
    if milik.contains(&CAKUPAN_HAPUS) {
        3
    } else if milik.contains(&CAKUPAN_TULIS) {
        2
    } else if milik.contains(&CAKUPAN_BACA) {
        1
    } else {
        0
    }
}

/// Punya cakupan control-plane mcp:admin (disebut persis, tidak tersirat).
pub fn punya_admin(cakupan: &str) -> bool {
    cakupan.split_whitespace().any(|c| c == CAKUPAN_ADMIN)
}

#[model(table = "oauth_klien")]
pub struct OauthKlien {
    pub id: u64,
    pub client_id: String,
    pub nama: String,
    /// JSON array string.
    pub redirect_uris: String,
    pub cakupan: String,
    /// Kredensial terlindungi tidak bisa dicabut lewat MCP.
    pub terlindungi: bool,
    pub dibuat_pada: Timestamp,
    pub dicabut_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthKlien {
    pub fn daftar_redirect(&self) -> Vec<String> {
        serde_json::from_str(&self.redirect_uris).unwrap_or_default()
    }

    pub fn redirect_sah(&self, uri: &str) -> bool {
        self.daftar_redirect().iter().any(|u| u == uri)
    }
}

#[model(table = "oauth_kode")]
pub struct OauthKode {
    pub id: u64,
    #[serde(skip)]
    pub kode_hash: String,
    pub klien_id: u64,
    pub user_id: u64,
    pub redirect_uri: String,
    pub cakupan: String,
    pub code_challenge: String,
    pub kedaluwarsa_pada: Timestamp,
    pub dipakai_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "oauth_token")]
pub struct OauthToken {
    pub id: u64,
    #[serde(skip)]
    pub akses_hash: String,
    #[serde(skip)]
    pub refresh_hash: Option<String>,
    pub klien_id: u64,
    pub user_id: u64,
    pub cakupan: String,
    /// Rumpun token sejak satu authorization code; rotasi refresh
    /// mempertahankan nilai ini (dasar deteksi pemakaian ulang).
    /// NULL pada baris warisan sebelum migrasi 0029.
    pub keluarga: Option<String>,
    pub kedaluwarsa_pada: Timestamp,
    pub terakhir_dipakai_pada: Option<Timestamp>,
    pub dicabut_pada: Option<Timestamp>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl OauthToken {
    pub async fn dari_akses(mentah: &str) -> laravel::Result<Option<OauthToken>> {
        OauthToken::first_where(OauthToken::akses_hash.eq(hash_token(mentah).as_str())).await
    }

    pub async fn dari_refresh(mentah: &str) -> laravel::Result<Option<OauthToken>> {
        OauthToken::first_where(OauthToken::refresh_hash.eq(hash_token(mentah).as_str())).await
    }

    pub fn berlaku(&self) -> bool {
        self.dicabut_pada.is_none() && laravel::now().timestamp() <= self.kedaluwarsa_pada
    }
}
