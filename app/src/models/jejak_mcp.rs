use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "jejak_mcp")]
pub struct JejakMcp {
    pub id: u64,
    /// Terisi untuk token statis (lama); NULL untuk panggilan OAuth.
    pub token_mcp_id: Option<u64>,
    /// Terisi untuk panggilan OAuth; NULL untuk token statis.
    pub oauth_token_id: Option<u64>,
    pub nama_token: String,
    pub tool: String,
    pub argumen: Option<String>,
    pub hasil: String,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
