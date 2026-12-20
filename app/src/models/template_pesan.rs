use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "template_pesan")]
pub struct TemplatePesan {
    pub id: u64,
    pub usaha_id: u64,
    pub nama: String,
    #[default]
    pub bahasa: String,
    pub isi: String,
    #[default]
    pub aktif: bool,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TemplatePesan {
    /// Render sederhana: {{1}}, {{2}}, … diganti parameter berurutan.
    pub fn render(&self, parameter: &[String]) -> String {
        let mut hasil = self.isi.clone();
        for (i, p) in parameter.iter().enumerate() {
            hasil = hasil.replace(&format!("{{{{{}}}}}", i + 1), p);
        }
        hasil
    }
}
