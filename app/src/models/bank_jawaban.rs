use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "bank_jawaban")]
pub struct BankJawaban {
    pub id: u64,
    pub usaha_id: u64,
    pub pemicu: String,
    pub jawaban: String,
    pub kata_unit: Option<String>,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
