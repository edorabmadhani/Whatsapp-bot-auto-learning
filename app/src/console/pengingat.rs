use laravel::console::{Console, command};

/// Pengingat trial/jatuh tempo H-7/H-3/H-1 (terjadwal harian, anti-duplikat).
#[command("pengingat:sapu")]
pub async fn pengingat_sapu(console: &mut Console) -> laravel::Result<()> {
    let dibuat = crate::notifikasi::sapu_pengingat().await;
    if dibuat > 0 {
        console.line(format!("pengingat baru tercatat: {dibuat}"));
    }
    Ok(())
}
