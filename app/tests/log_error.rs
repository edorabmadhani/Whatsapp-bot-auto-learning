use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{LogError, ProviderAi, Usaha, User};

async fn catat_contoh(level: &str, sumber: &str, pesan: &str) {
    app::log_error::catat(level, sumber, pesan, None, None, None).await;
}

#[laravel::test]
async fn catat_menulis_baris_dan_menyamarkan_rahasia(app: Application) {
    let _ = &app;
    app::log_error::catat(
        "error",
        "ai",
        "Provider menolak panggilan",
        Some(json!({
            "provider_id": 7,
            "api_key": "kunci-sangat-rahasia-4321",
            "dalam": { "authorization": "Bearer abcdefghijkl", "aman": "terlihat" },
            "daftar": [{ "token": "token-rahasia-9876" }],
        })),
        None,
        None,
    )
    .await;

    let rows = LogError::query().get().await.unwrap();
    assert_eq!(rows.len(), 1);
    let konteks = rows[0].konteks.clone().unwrap_or_default();
    assert!(konteks.contains("****4321"), "api_key tersamar: {konteks}");
    assert!(konteks.contains("****ijkl"), "authorization tersamar: {konteks}");
    assert!(konteks.contains("****9876"), "token di array tersamar: {konteks}");
    assert!(!konteks.contains("kunci-sangat-rahasia"), "rahasia bocor: {konteks}");
    assert!(!konteks.contains("Bearer abcdefghijkl"), "bearer bocor: {konteks}");
    assert!(
        konteks.contains("terlihat"),
        "nilai aman tidak ikut tersamar: {konteks}"
    );
    assert_eq!(rows[0].level, "error");
    assert!(!rows[0].sudah_dibaca);
}

#[laravel::test]
async fn api_tanpa_login_401_dan_filter_paginasi(app: Application) {
    app.get("/api/log-error").await.assert_status(401);

    let user = User::factory().superadmin().create().await.unwrap();
    catat_contoh("error", "ai", "AI gagal total").await;
    catat_contoh("error", "gateway", "Gateway tidak terjangkau").await;
    catat_contoh("peringatan", "ai", "AI lambat merespons").await;
    catat_contoh("error", "ai", "AI gagal lagi").await;

    // Saring level + sumber.
    let r = app.get("/api/log-error?level=error&sumber=ai").acting_as(&user).await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["total"], json!(2));
    assert_eq!(r.json()["data"]["items"].as_array().unwrap().len(), 2);

    // Pencarian teks q.
    let r = app.get("/api/log-error?q=terjangkau").acting_as(&user).await;
    assert_eq!(r.json()["data"]["total"], json!(1));

    // Paginasi: 4 baris, per_halaman 3 → halaman 1 berisi 3.
    let r = app.get("/api/log-error?per_halaman=3&halaman=1").acting_as(&user).await;
    assert_eq!(r.json()["data"]["total"], json!(4));
    assert_eq!(r.json()["data"]["items"].as_array().unwrap().len(), 3);

    // Hanya belum dibaca.
    let r = app.get("/api/log-error?hanya_belum_dibaca=true").acting_as(&user).await;
    assert_eq!(r.json()["data"]["total"], json!(4));
}

#[laravel::test]
async fn tandai_dibaca_massal_dan_ringkasan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    catat_contoh("error", "ai", "satu").await;
    catat_contoh("peringatan", "mcp", "dua").await;
    catat_contoh("error", "api", "tiga").await;
    let rows = LogError::query().order_by(LogError::id.asc()).get().await.unwrap();

    // Tandai per ids.
    let r = app
        .post("/api/log-error/tandai-dibaca")
        .acting_as(&user)
        .json(json!({ "ids": [rows[0].id] }))
        .await;
    r.assert_ok().assert_json_path("data.ditandai", 1);

    // Ringkasan: belum 2, error belum 1.
    let r = app.get("/api/log-error/ringkasan").acting_as(&user).await;
    r.assert_ok()
        .assert_json_path("data.belum_dibaca", 2)
        .assert_json_path("data.error_belum_dibaca", 1)
        .assert_json_path("data.total", 3);

    // Tandai semua.
    let r = app
        .post("/api/log-error/tandai-dibaca")
        .acting_as(&user)
        .json(json!({ "semua": true }))
        .await;
    r.assert_ok().assert_json_path("data.ditandai", 2);
    let r = app.get("/api/log-error?hanya_belum_dibaca=true").acting_as(&user).await;
    assert_eq!(r.json()["data"]["total"], json!(0));

    // Tanpa ids/semua → 422.
    app.post("/api/log-error/tandai-dibaca")
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn hapus_satu_dan_bersihkan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    // Satu baris tua (40 hari) + satu segar, ditulis langsung ke model.
    let lama = laravel::time::Timestamp::from_second(laravel::now().timestamp().as_second() - 40 * 24 * 3600).unwrap();
    create!(LogError {
        dibuat_pada: lama,
        level: "error",
        sumber: "sistem",
        pesan: "log tua",
        konteks: None::<&str>,
        usaha_id: None::<u64>,
        nomor_id: None::<u64>,
        sudah_dibaca: false,
    })
    .await
    .unwrap();
    catat_contoh("error", "sistem", "log segar").await;
    let rows = LogError::query().order_by(LogError::id.asc()).get().await.unwrap();
    assert_eq!(rows.len(), 2);

    // Bersihkan tanpa penanda → 422.
    app.post("/api/log-error/bersihkan")
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_status(422);

    // Bersihkan > 30 hari → hanya yang tua.
    let r = app
        .post("/api/log-error/bersihkan")
        .acting_as(&user)
        .json(json!({ "lebih_dari_hari": 30 }))
        .await;
    r.assert_ok().assert_json_path("data.terhapus", 1);
    let sisa = LogError::query().get().await.unwrap();
    assert_eq!(sisa.len(), 1);
    assert_eq!(sisa[0].pesan, "log segar");

    // Hapus satu → 204, lalu show 404.
    app.delete(&format!("/api/log-error/{}", sisa[0].id))
        .acting_as(&user)
        .await
        .assert_status(204);
    app.get(&format!("/api/log-error/{}", sisa[0].id))
        .acting_as(&user)
        .await
        .assert_status(404);

    // Bersihkan semua.
    catat_contoh("info", "sistem", "x").await;
    let r = app
        .post("/api/log-error/bersihkan")
        .acting_as(&user)
        .json(json!({ "semua": true }))
        .await;
    r.assert_ok().assert_json_path("data.terhapus", 1);
    assert_eq!(LogError::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn pangkas_retensi_menghapus_yang_kedaluwarsa(app: Application) {
    let _ = &app;
    let lama = laravel::time::Timestamp::from_second(laravel::now().timestamp().as_second() - 31 * 24 * 3600).unwrap();
    create!(LogError {
        dibuat_pada: lama,
        level: "error",
        sumber: "sistem",
        pesan: "kedaluwarsa",
        konteks: None::<&str>,
        usaha_id: None::<u64>,
        nomor_id: None::<u64>,
        sudah_dibaca: false,
    })
    .await
    .unwrap();
    catat_contoh("error", "sistem", "masih segar").await;

    let (lama_terhapus, _) = app::log_error::pangkas().await;
    assert_eq!(lama_terhapus, 1);
    let sisa = LogError::query().get().await.unwrap();
    assert_eq!(sisa.len(), 1);
    assert_eq!(sisa[0].pesan, "masih segar");
}

#[laravel::test]
async fn kegagalan_ai_tercatat(app: Application) {
    let _ = &app;
    let p = create!(ProviderAi {
        nama: "Penyedia Uji",
        metode_auth: "api_key",
        base_url: Some("https://ai.contoh.id/v1"),
        api_key: Some("kunci-uji-1234"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        "ai.contoh.id/v1/chat/completions",
        client::response().status(500).json(json!({ "error": "meledak" })),
    );
    let hasil = app::ai::pemanggil::panggil(&p, "model-x", "sistem", "halo").await;
    assert!(hasil.is_err());

    let rows = LogError::query().get().await.unwrap();
    assert_eq!(rows.len(), 1, "satu baris log dari kegagalan AI");
    assert_eq!(rows[0].sumber, "ai");
    let konteks = rows[0].konteks.clone().unwrap_or_default();
    assert!(
        konteks.contains(&p.id.to_string()),
        "konteks memuat provider_id: {konteks}"
    );
    assert!(konteks.contains("model-x"), "konteks memuat model: {konteks}");
    assert!(
        !konteks.contains("kunci-uji-1234"),
        "API key tidak boleh tercatat: {konteks}"
    );
}

#[laravel::test]
async fn dokumen_gagal_proses_tercatat(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let usaha = Usaha::utama().await.unwrap();
    // PDF sah tanpa lapisan teks (setara hasil scan) → proses gagal jujur.
    let pdf_kosong = {
        use lopdf::content::{Content, Operation};
        use lopdf::{Dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let isi = Content {
            operations: vec![Operation::new("q", vec![])],
        };
        let content_id = doc.add_object(Stream::new(Dictionary::new(), isi.encode().unwrap()));
        let mut halaman = Dictionary::new();
        halaman.set("Type", "Page");
        halaman.set("Parent", pages_id);
        halaman.set("Contents", Object::Reference(content_id));
        let page_id = doc.add_object(Object::Dictionary(halaman));
        let mut pages = Dictionary::new();
        pages.set("Type", "Pages");
        pages.set("Kids", vec![Object::Reference(page_id)]);
        pages.set("Count", 1);
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut katalog = Dictionary::new();
        katalog.set("Type", "Catalog");
        katalog.set("Pages", Object::Reference(pages_id));
        let katalog_id = doc.add_object(Object::Dictionary(katalog));
        doc.trailer.set("Root", Object::Reference(katalog_id));
        let mut buf: Vec<u8> = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    };
    let resp = app
        .post("/api/dokumen")
        .acting_as(&user)
        .form(json!({ "usaha_id": usaha.id }))
        .attach("berkas", Attachment::from_data(pdf_kosong, "scan.pdf"))
        .await;
    resp.assert_created();
    let dok_id = resp.json()["data"]["id"].as_u64().unwrap();

    let rows = LogError::query()
        .filter(LogError::sumber.eq("pengetahuan".to_owned()))
        .get()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1, "kegagalan proses dokumen tercatat: {rows:?}");
    let konteks = rows[0].konteks.clone().unwrap_or_default();
    assert!(
        konteks.contains(&dok_id.to_string()),
        "konteks memuat dokumen_id: {konteks}"
    );
    assert_eq!(rows[0].usaha_id, Some(usaha.id));
}

#[laravel::test]
async fn respons_5xx_api_tercatat_oleh_middleware(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    // Paksa 500: jatuhkan tabel provider_ai agar GET /api/provider-ai
    // gagal di query dan handler membalas 500.
    laravel::db::default_connection()
        .unwrap()
        .query("DROP TABLE provider_ai")
        .statement()
        .await
        .unwrap();
    app.get("/api/provider-ai").acting_as(&user).await.assert_status(500);

    // Pencatatan middleware berjalan di latar — tunggu sebentar.
    let mut ketemu = false;
    for _ in 0..20 {
        let n = LogError::query()
            .filter(LogError::sumber.eq("api".to_owned()))
            .count()
            .await
            .unwrap_or(0);
        if n >= 1 {
            ketemu = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(ketemu, "respons 500 harus tercatat sebagai log sumber api");
}

#[laravel::test]
async fn tool_mcp_log_error(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    catat_contoh("error", "gateway", "Gateway putus total").await;

    let resp = app
        .post("/api/mcp/token")
        .acting_as(&user)
        .json(json!({ "nama": "uji", "cakupan": "baca" }))
        .await;
    resp.assert_created();
    let token = resp.json()["data"]["token"].as_str().unwrap().to_owned();

    let rpc = |body: Value| {
        app.post("/mcp")
            .header("authorization", &format!("Bearer {token}"))
            .json(body)
    };
    let r = rpc(json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "log_error_daftar", "arguments": {} }
    }))
    .await;
    r.assert_ok();
    let teks = r.json()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
    assert!(teks.contains("Gateway putus total"), "{teks}");
    let daftar: Value = serde_json::from_str(&teks).unwrap();
    let id = daftar["log"][0]["id"].as_u64().unwrap();

    let r = rpc(json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "log_error_ambil", "arguments": { "id": id } }
    }))
    .await;
    r.assert_ok();
    let teks = r.json()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
    assert!(teks.contains("gateway"), "{teks}");
}
