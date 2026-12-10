//! Menjalankan uji skrip operasional Fase 5 (backup/restore/monitor/watchdog)
//! di salinan data uji sementara. Skrip tidak pernah menyentuh data live:
//! semua jalur menunjuk folder /tmp buatan skrip uji.
//!
//! Dilewati bila `bash`/`sqlite3`/`python3` tidak ada di mesin uji, kecuali
//! `ULTIWA_WAJIB_UJI_OPS=1` (maka dianggap gagal).

use std::path::PathBuf;
use std::process::Command;

fn ada(nama: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {nama}"))
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[test]
fn skrip_backup_restore_monitor_watchdog_lulus_di_data_uji() {
    let wajib = std::env::var("ULTIWA_WAJIB_UJI_OPS").is_ok_and(|v| v == "1");
    let hilang: Vec<_> = ["bash", "python3", "curl", "tar", "sha256sum"].into_iter().filter(|n| !ada(n)).collect();
    if !hilang.is_empty() {
        assert!(!wajib, "alat uji ops tidak ada: {hilang:?}");
        eprintln!("DILEWATI: alat tidak ada: {hilang:?}");
        return;
    }
    let skrip: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../deploy/ops/uji-backup-restore.sh");
    let hasil = Command::new("bash").arg(&skrip).output().expect("bash bisa dijalankan");
    let keluar = String::from_utf8_lossy(&hasil.stdout);
    let galat = String::from_utf8_lossy(&hasil.stderr);
    println!("{keluar}\n{galat}");
    assert!(hasil.status.success(), "uji skrip ops gagal:\n{keluar}\n{galat}");
    assert!(keluar.contains("gagal=0"), "ringkasan tidak menyebut gagal=0:\n{keluar}");
}
