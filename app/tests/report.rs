use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::percakapan::dari_epoch;
use app::models::{FungsiAi, Grup, Nomor, Pengaturan, PesanGrup, ProviderAi, ReportGrup, User};

const NOMOR_UJI: &str = "6289876543210";
const JID: &str = "120363999888@g.us";
const PEMILIK: &str = "628111000999";
const URL_KIRIM: &str = "127.0.0.1:13716/nomor/6289876543210/kirim";
const URL_KIRIM_GRUP: &str = "127.0.0.1:13716/nomor/6289876543210/kirim-grup";

fn chat(teks: &str) -> serde_json::Value {
    serde_json::json!({ "choices": [{ "message": { "role": "assistant", "content": teks } }] })
}

fn ok_gateway() -> serde_json::Value {
    serde_json::json!({ "success": true, "data": { "id": "wa-1" }, "message": null })
}

async fn grup_dengan_pesan(template: Option<&str>) -> Grup {
    let n = create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let g = create!(Grup {
        nomor_id: n.id,
        jid: JID,
        nama: "Grup Uji",
        direkam: true,
        template_report: template,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    for (i, (pengirim, nama, isi)) in [
        ("628111222333", "Budi", "jadwal kopdar kapan?"),
        ("628111222333", "Budi", "sabtu ini ya"),
        ("628444555666", "Sari", "siap, aku bawa konsumsi"),
    ]
    .into_iter()
    .enumerate()
    {
        create!(PesanGrup {
            grup_id: g.id,
            pengirim: pengirim,
            nama_pengirim: Some(nama),
            isi: Some(isi),
            id_eksternal: Some(format!("gm-{i}").as_str()),
            waktu: dari_epoch(sekarang - 3600),
        })
        .await
        .unwrap();
    }
    Pengaturan::simpan("nomor_pemilik", PEMILIK).await.unwrap();
    g
}

async fn atur_fungsi_report() {
    let p = create!(ProviderAi {
        nama: "Report",
        metode_auth: "api_key",
        base_url: Some("https://report.contoh.id/v1"),
        api_key: Some("kunci-uji-1234"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(FungsiAi {
        fungsi: "report",
        provider_ai_id: Some(p.id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

async fn buat_report(app: &Application, user: &User, grup_id: u64) -> u64 {
    app.post("/api/report/buat")
        .acting_as(user)
        .json(serde_json::json!({ "grup_id": grup_id }))
        .await
        .assert_created();
    ReportGrup::query().order_by(ReportGrup::id.desc()).first().await.unwrap().unwrap().id
}

#[laravel::test]
async fn report_dari_ai_template_terisi_dan_draf_ke_pemilik(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(Some(
        "Report {{nama_grup}} ({{tanggal}}): {{ringkasan}} [{{jumlah_pesan}} pesan/{{jumlah_pengirim}} pengirim]",
    ))
    .await;
    atur_fungsi_report().await;
    let http = client::fake()
        .with("report.contoh.id/v1/chat/completions", client::response().json(chat("Ringkasan AI: grup membahas jadwal kopdar.")))
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));

    let id = buat_report(&app, &user, g.id).await;
    let r = ReportGrup::find(id).await.unwrap().unwrap();
    assert_eq!(r.status, "menunggu");
    assert!(r.isi.contains("Grup Uji"), "isi: {}", r.isi);
    assert!(r.isi.contains("Ringkasan AI: grup membahas jadwal kopdar."));
    assert!(r.isi.contains("[3 pesan/2 pengirim]"));
    assert!(!r.isi.contains("{{"));
    // Draf terkirim ke pemilik lewat kirim 1-on-1, berawalan DRAF.
    http.assert_sent(|req| {
        req.url().contains("kirim") && !req.url().contains("kirim-grup")
    });
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["tujuan"] == PEMILIK
            && body["isi"].as_str().map(|s| s.contains("DRAF REPORT GRUP")).unwrap_or(false)
    });
    // GERBANG: belum ada kirim ke grup sama sekali.
    http.assert_not_sent(|req| req.url().contains("kirim-grup"));
}

#[laravel::test]
async fn report_tanpa_ai_fallback_statistik(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    // Fungsi report TIDAK diatur → fallback deterministik.
    let http = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    let id = buat_report(&app, &user, g.id).await;
    let r = ReportGrup::find(id).await.unwrap().unwrap();
    assert_eq!(r.status, "menunggu");
    assert!(r.isi.contains("Report Harian Grup Uji"), "isi: {}", r.isi);
    assert!(r.isi.contains("Budi (2 pesan)"), "isi: {}", r.isi);
    assert!(r.isi.contains("Total pesan: 3 dari 2 pengirim."));
    http.assert_not_sent(|req| req.url().contains("kirim-grup"));
}

#[laravel::test]
async fn draf_gagal_ke_pemilik_report_tetap_menunggu(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    let _http = client::fake()
        .with(URL_KIRIM, 500)
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    let id = buat_report(&app, &user, g.id).await;
    let r = ReportGrup::find(id).await.unwrap().unwrap();
    assert_eq!(r.status, "menunggu");
    assert!(r.galat.as_deref().unwrap_or("").contains("draf gagal dikirim ke pemilik"));
}

#[laravel::test]
async fn setujui_memposting_tepat_satu_kali(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    let http = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    let id = buat_report(&app, &user, g.id).await;
    let r = ReportGrup::find(id).await.unwrap().unwrap();
    http.assert_not_sent(|req| req.url().contains("kirim-grup"));

    app.post(&format!("/api/report/{id}/setujui"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "terkirim");
    let segar = ReportGrup::find(id).await.unwrap().unwrap();
    assert!(segar.dikirim_pada.is_some());
    assert!(segar.disetujui_pada.is_some());
    // Tepat satu kirim-grup, JID grup, isi = teks report.
    http.assert_sent_count(2); // 1 draf ke pemilik + 1 posting grup
    http.assert_sent(|req| {
        if !req.url().contains("kirim-grup") {
            return false;
        }
        let body: serde_json::Value = req.json().unwrap();
        body["jid"] == JID && body["isi"] == r.isi
    });
    // Setujui ulang dari status terkirim → 422, tidak ada kirim tambahan.
    app.post(&format!("/api/report/{id}/setujui"))
        .acting_as(&user)
        .await
        .assert_status(422);
    http.assert_sent_count(2);
}

#[laravel::test]
async fn tolak_terminal_tidak_pernah_terkirim(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    let http = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    let id = buat_report(&app, &user, g.id).await;
    app.post(&format!("/api/report/{id}/tolak"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "ditolak");
    // Setujui sesudah ditolak → 422 dan tetap tidak ada kirim-grup.
    app.post(&format!("/api/report/{id}/setujui"))
        .acting_as(&user)
        .await
        .assert_status(422);
    http.assert_not_sent(|req| req.url().contains("kirim-grup"));
}

#[laravel::test]
async fn setujui_gagal_bisa_dicoba_lagi(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    let http = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, 500);
    let id = buat_report(&app, &user, g.id).await;
    app.post(&format!("/api/report/{id}/setujui"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "gagal");
    let r = ReportGrup::find(id).await.unwrap().unwrap();
    assert!(r.galat.is_some());
    drop(http);

    // Gateway pulih: setujui ulang dari status gagal → terkirim.
    let _http2 = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    app.post(&format!("/api/report/{id}/setujui"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "terkirim");
}

#[laravel::test]
async fn buat_ulang_regenerasi_report_menunggu(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let g = grup_dengan_pesan(None).await;
    let _http = client::fake()
        .with(URL_KIRIM, client::response().json(ok_gateway()))
        .with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));
    let id = buat_report(&app, &user, g.id).await;
    app.post(&format!("/api/report/{id}/buat-ulang"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "menunggu");
    assert_eq!(ReportGrup::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn api_report_butuh_login(app: Application) {
    let _ = &app;
    app.get("/api/report").await.assert_status(401);
    app.get("/api/report/1").await.assert_status(401);
    app.post("/api/report/buat")
        .json(serde_json::json!({ "grup_id": 1 }))
        .await
        .assert_status(401);
    app.post("/api/report/1/setujui").await.assert_status(401);
    app.post("/api/report/1/tolak").await.assert_status(401);
}
