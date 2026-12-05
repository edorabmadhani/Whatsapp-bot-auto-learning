use laravel::console::{Console, command};

/// Retensi log error (terjadwal harian): buang baris berumur > 30 hari
/// dan jaga total maksimum 10.000 baris terbaru.
#[command("log:pangkas")]
pub async fn log_pangkas(console: &mut Console) -> laravel::Result<()> {
    let (lama, lebih) = crate::log_error::pangkas().await;
    if lama + lebih > 0 {
        console.line(format!(
            "log error dipangkas: {lama} kedaluwarsa (>30 hari), {lebih} kelebihan batas 10.000"
        ));
    }
    Ok(())
}
