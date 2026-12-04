use laravel::console::{Console, command};

/// Cek jadwal report grup (tiap menit dari scheduler): grup yang direkam +
/// punya jam_terbit dan belum punya report hari ini (WIB) dibuatkan report —
/// yang berhenti sebagai DRAF menunggu persetujuan pemilik, tidak pernah
/// langsung terposting (anti-goal PRD §6).
#[command("report:terbit")]
pub async fn report_terbit(console: &mut Console) -> laravel::Result<()> {
    let sekarang = laravel::now().timestamp().as_second();
    let dibuat = crate::report::proses_terbit(sekarang).await;
    if dibuat > 0 {
        console.line(format!("report terjadwal: {dibuat} draf report dibuat (menunggu persetujuan)"));
    }
    Ok(())
}
