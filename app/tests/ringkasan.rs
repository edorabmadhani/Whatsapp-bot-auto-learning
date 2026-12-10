use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::percakapan::dari_epoch;
use app::models::{Grup, LogAutoreply, Nomor, Percakapan, Pesan, ReportGrup, User};

async fn seed() {
    let n = create!(Nomor {
        nomor: "6289876543210",
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let p = create!(Percakapan {
        nomor_id: n.id,
        kontak: "6281512345930",
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let awal = app::ringkasan::awal_hari_wib(sekarang);
    // Pesan masuk: 2 hari ini, 1 kemarin (di luar batas WIB).
    for (i, waktu) in [awal + 600, awal + 1200, awal - 600].into_iter().enumerate() {
        create!(Pesan {
            percakapan_id: p.id,
            arah: "masuk",
            isi: Some("halo"),
            waktu: dari_epoch(waktu),
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        let _ = i;
    }
    // Log auto-reply: bank+ai+handoff hari ini, bank kemarin tidak dihitung.
    for (keputusan, waktu) in [
        ("bank", awal + 700),
        ("ai", awal + 800),
        ("handoff", awal + 900),
        ("bank", awal - 700),
        ("lewat", awal + 950),
    ] {
        create!(LogAutoreply {
            percakapan_id: p.id,
            keputusan: keputusan,
            alasan: "uji",
            waktu: dari_epoch(waktu),
        })
        .await
        .unwrap();
    }
    let g = create!(Grup {
        nomor_id: n.id,
        jid: "120363999888@g.us",
        nama: "Grup Uji",
        direkam: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    for status in ["menunggu", "terkirim"] {
        create!(ReportGrup {
            grup_id: g.id,
            periode_mulai: dari_epoch(awal),
            periode_selesai: dari_epoch(sekarang),
            isi: "isi report",
            status: status,
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
    }
}

#[laravel::test]
async fn ringkasan_api_hitungan_batas_wib(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed().await;
    let resp = app.get("/api/ringkasan").acting_as(&user).await;
    resp.assert_ok()
        .assert_json_path("data.hari_ini.pesan_masuk", 2)
        .assert_json_path("data.hari_ini.dijawab_bank", 1)
        .assert_json_path("data.hari_ini.dijawab_ai", 1)
        .assert_json_path("data.hari_ini.handoff", 1)
        .assert_json_path("data.report_menunggu.jumlah", 1)
        .assert_json_path("data.report_menunggu.daftar.0.grup_nama", "Grup Uji");
    let body = resp.json();
    assert_eq!(body["data"]["nomor"][0]["nomor"], "6289876543210");
    assert_eq!(body["data"]["nomor"][0]["jalur"], "unofficial");
    assert_eq!(body["data"]["nomor"][0]["status"], "connected");
}

#[laravel::test]
async fn ringkasan_api_tanpa_login_401(app: Application) {
    app.get("/api/ringkasan").await.assert_status(401);
}
