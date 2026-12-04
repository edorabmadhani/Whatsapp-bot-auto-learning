use laravel::model::model;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

#[model(table = "token_mcp")]
pub struct TokenMcp {
    pub id: u64,
    pub nama: String,
    #[serde(skip)]
    pub hash: String,
    pub cakupan: String,
    pub terakhir_dipakai_pada: Option<Timestamp>,
    pub dicabut_pada: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
