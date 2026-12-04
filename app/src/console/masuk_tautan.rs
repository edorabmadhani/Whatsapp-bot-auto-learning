use laravel::console::{Console, command};
use laravel::model::create;
use laravel::time::{Dates, ToSpan};

use crate::http::handlers::masuk;
use crate::models::{TautanMasuk, User};

/// Buat tautan masuk darurat sekali pakai untuk superadmin (berlaku 10 menit).
#[command("masuk:tautan")]
pub async fn masuk_tautan(console: &mut Console) -> laravel::Result<()> {
    let url = buat_tautan().await?;
    console.line(url);
    Ok(())
}

pub async fn buat_tautan() -> laravel::Result<String> {
    let email = laravel::config()
        .section::<crate::config::services::Ultiwa>()
        .superadmin_email
        .clone()
        .unwrap_or_default();
    let email = email.trim().to_owned();

    if email.is_empty() || !masuk::superadmin(&email) {
        return Err(laravel::Error::msg(
            "ULTIWA_SUPERADMIN_EMAIL belum diisi; tautan darurat tidak dibuat",
        ));
    }

    if User::first_where(User::email.eq(email.as_str())).await?.is_none() {
        create!(User {
            name: email.as_str(),
            email: email.as_str(),
            email_verified_at: laravel::now(),
        })
        .await?;
    }

    let nonce = laravel::str::random(48);
    create!(TautanMasuk {
        nonce: nonce.as_str(),
        kedaluwarsa_pada: laravel::now().plus(10.minutes()).timestamp(),
    })
    .await?;

    laravel::url::temporary_signed_route(
        crate::http::handlers::tautan::buka,
        10.minutes(),
        nonce.as_str(),
    )
}
