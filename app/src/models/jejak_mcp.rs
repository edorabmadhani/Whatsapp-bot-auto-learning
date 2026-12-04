use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "jejak_mcp")]
pub struct JejakMcp {
    pub id: u64,
    pub token_mcp_id: u64,
    pub nama_token: String,
    pub tool: String,
    pub argumen: Option<String>,
    pub hasil: String,
    pub waktu: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
