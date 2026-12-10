use laravel::model::{create, model};
use laravel::time::Timestamp;

#[model(table = "usaha")]
pub struct Usaha {
    pub id: u64,
    pub nama: String,
    pub slug: String,
    #[default]
    pub aktif: bool,
    pub gaya_bahasa: Option<String>,
    #[default]
    pub status_tenant: String,
    pub paket_id: Option<u64>,
    pub trial_berakhir_pada: Option<Timestamp>,
    pub langganan_berakhir_pada: Option<Timestamp>,
    pub risiko_unofficial_disetujui_pada: Option<Timestamp>,
    pub wa_terverifikasi_pada: Option<Timestamp>,
    pub dibuat_pada: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub fn buat_slug(nama: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for c in nama.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
            dash = false;
        } else if !dash && !slug.is_empty() {
            slug.push('-');
            dash = true;
        }
    }
    let slug = slug.trim_matches('-').to_owned();
    if slug.is_empty() { "usaha".to_owned() } else { slug }
}

impl Usaha {
    /// Usaha bawaan mode satu — selalu ada tepat satu, dibuat bila belum ada.
    pub async fn utama() -> laravel::Result<Usaha> {
        if let Some(u) = Usaha::first_where(Usaha::slug.eq("utama")).await? {
            return Ok(u);
        }
        create!(Usaha {
            nama: "Utama",
            slug: "utama",
            status_tenant: "aktif",
            dibuat_pada: laravel::now(),
        })
        .await
    }

    pub async fn slug_unik(nama: &str) -> laravel::Result<String> {
        let dasar = buat_slug(nama);
        let mut kandidat = dasar.clone();
        let mut i = 2;
        while Usaha::first_where(Usaha::slug.eq(kandidat.as_str())).await?.is_some() {
            kandidat = format!("{dasar}-{i}");
            i += 1;
        }
        Ok(kandidat)
    }
}
