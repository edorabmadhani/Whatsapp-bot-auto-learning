use laravel::model::model;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

#[model(table = "token_mcp")]
pub struct TokenMcp {
    pub id: u64,
    pub nama: String,
    pub usaha_id: Option<u64>,
    pub user_id: Option<u64>,
    #[serde(skip)]
    pub hash: String,
    pub cakupan: String,
    /// NULL = token warisan tanpa kedaluwarsa (tetap berlaku; panel
    /// menandainya sebagai risiko audit).
    pub kedaluwarsa_pada: Option<Timestamp>,
    /// Kredensial terlindungi tidak bisa dicabut lewat MCP.
    pub terlindungi: bool,
    pub terakhir_dipakai_pada: Option<Timestamp>,
    pub dicabut_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TokenMcp {
    /// Token warisan (kedaluwarsa_pada NULL) tidak pernah kedaluwarsa
    /// pada tahap ini — hanya ditandai berisiko di panel.
    pub fn kedaluwarsa(&self) -> bool {
        match &self.kedaluwarsa_pada {
            Some(k) => laravel::now().timestamp() > *k,
            None => false,
        }
    }

    /// Tingkat hak data token statis: baca = 1, baca+ubah = 3
    /// (setara mcp:hapus, tanpa mcp:admin).
    pub fn tingkat(&self) -> u8 {
        if self.cakupan == "baca+ubah" { 3 } else { 1 }
    }
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
