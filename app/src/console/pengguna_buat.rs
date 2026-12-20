use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::User;

/// Buat akun administrator dengan sandi, atau ganti sandi akun yang sudah ada.
#[command("pengguna:buat")]
pub async fn pengguna_buat(
    /// Email akun.
    #[arg(long)]
    email: Option<String>,
    /// Nama tampilan.
    #[arg(long)]
    nama: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let email = match email {
        Some(e) => e,
        None => console.ask("Email").required(true).await?,
    };
    let email = email.trim().to_ascii_lowercase();
    if !email.contains('@') {
        return Err(laravel::Error::msg("Email tidak valid"));
    }
    let sandi = console.password("Sandi (minimal 8 karakter)").required(true).await?;
    if sandi.chars().count() < 8 {
        return Err(laravel::Error::msg("Sandi minimal 8 karakter"));
    }

    if let Some(mut user) = User::first_where(User::email.eq(email.as_str())).await? {
        update!(user { password: &sandi, status: "aktif" }).await?;
        console.success(format!("Sandi akun {email} diperbarui."));
        return Ok(());
    }

    let nama = match nama {
        Some(n) => n,
        None => console.ask("Nama").default(email.as_str()).await?,
    };
    create!(User {
        name: nama.trim(),
        email: email.as_str(),
        email_verified_at: laravel::now(),
        password: &sandi,
    })
    .await?;
    console.success(format!("Akun {email} dibuat. Silakan masuk di panel."));
    Ok(())
}
