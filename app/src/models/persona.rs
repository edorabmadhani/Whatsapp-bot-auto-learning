use laravel::model::model;
use laravel::time::Timestamp;

/// Persona CS satu usaha: nama bot, karakter, gaya bahasa & sapaan,
/// instruksi wajib, dan larangan dari pemilik. Maksimal satu baris
/// per usaha (unik di migrasi 0033); tidak adanya baris berarti
/// persona nonaktif untuk usaha itu.
#[model(table = "persona")]
pub struct Persona {
    pub id: u64,
    pub usaha_id: u64,
    #[default]
    pub nama: String,
    #[default]
    pub karakter: String,
    #[default]
    pub gaya_bahasa: String,
    pub instruksi_wajib: Option<String>,
    pub larangan: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Persona {
    /// Persona milik satu usaha, bila pemilik sudah mengaturnya.
    pub async fn untuk_usaha(usaha_id: u64) -> laravel::Result<Option<Persona>> {
        Persona::first_where(Persona::usaha_id.eq(usaha_id)).await
    }
}
