use laravel::console::{Console, command};

/// Tik Jadwal Latihan 24 Jam (tiap menit dari scheduler): jadwal aktif
/// yang jatuh tempo dibuatkan sesi lewat antrean — atau dilewati bila
/// sesi sebelumnya masih berjalan.
#[command("latihan:jadwal")]
pub async fn latihan_jadwal(console: &mut Console) -> laravel::Result<()> {
    let sekarang = laravel::now().timestamp().as_second();
    let dibuat = crate::latihan::jadwal::proses_jadwal(sekarang).await;
    if dibuat > 0 {
        console.line(format!("jadwal latihan: {dibuat} sesi dibuat"));
    }
    Ok(())
}
