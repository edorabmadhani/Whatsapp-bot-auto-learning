//! Anti-abuse dasar Fase 4: rate limit login, penjaga SSRF sumber data,
//! unggahan berbahaya, dan rahasia tidak bocor ke log.

use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::json;

use app::log_error;
use app::models::{DokumenPengetahuan, LogError, SumberData, Usaha, User};

async fn tenant(app: &Application, nama: &str) -> (User, Usaha) {
    app::models::Pengaturan::simpan("pendaftaran", "terbuka").await.unwrap();
    let user = User::factory().create().await.unwrap();
    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(json!({ "nama": nama, "setuju_tos": true }))
        .await
        .assert_created();
    let usaha = Usaha::first_where(Usaha::slug.eq(nama.to_lowercase().as_str()))
        .await
        .unwrap()
        .unwrap();
    (user, usaha)
}

#[laravel::test]
async fn login_dibatasi_per_ip(app: Application) {
    // IP unik per tes: limiter bersifat global antar tes paralel.
    let ip = "203.0.113.77";
    for _ in 0..20 {
        app.get("/api/auth/google").header("cf-connecting-ip", ip).await.assert_redirect();
    }
    app.get("/api/auth/google")
        .header("cf-connecting-ip", ip)
        .await
        .assert_redirect_to("/masuk?galat=terlalu_sering");
    app.get("/auth/google/callback")
        .header("cf-connecting-ip", ip)
        .await
        .assert_redirect_to("/masuk?galat=terlalu_sering");

    // IP lain tidak ikut terkunci.
    app.get("/api/auth/google")
        .header("cf-connecting-ip", "203.0.113.78")
        .await
        .assert_redirect();
}

#[laravel::test]
async fn sumber_data_tenant_tidak_boleh_menembak_alamat_internal(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;

    for url in [
        "http://localhost:8080/x",
        "http://127.0.0.1:3000/internal",
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.5/",
        "http://gateway:3000/",
        "file:///etc/passwd",
    ] {
        app.post("/api/sumber-data")
            .acting_as(&owner)
            .json(json!({ "usaha_id": usaha.id, "nama": "Jahat", "jenis": "http", "url": url }))
            .await
            .assert_status(422);
    }
    assert_eq!(SumberData::query().count().await.unwrap(), 0);

    // URL publik lolos; mengubahnya ke alamat internal ditolak dan tidak tersimpan.
    let dibuat = app
        .post("/api/sumber-data")
        .acting_as(&owner)
        .json(json!({ "usaha_id": usaha.id, "nama": "Stok", "jenis": "http", "url": "https://api.contoh.com/stok" }))
        .await
        .assert_created()
        .json();
    let id = dibuat["data"]["id"].as_u64().unwrap();
    app.patch(&format!("/api/sumber-data/{id}"))
        .acting_as(&owner)
        .json(json!({ "url": "http://127.0.0.1/" }))
        .await
        .assert_status(422);
    let baris = SumberData::find(id).await.unwrap().unwrap();
    assert_eq!(baris.url, "https://api.contoh.com/stok");

    // Baris lama yang sudah berisi alamat internal tidak dipanggil saat runtime.
    let mut lama = baris;
    laravel::model::update!(lama { url: "http://127.0.0.1:3000/rahasia" }).await.unwrap();
    let hasil = app::sumber::ambil_nilai(&lama, "stok").await;
    assert_eq!(hasil, Err("alamat sumber tidak diizinkan".to_string()));
}

#[laravel::test]
async fn unggahan_berbahaya_ditolak(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let unggah = |nama: &'static str, isi: Vec<u8>| {
        let app = &app;
        let owner = &owner;
        async move {
            app.post("/api/dokumen")
                .acting_as(owner)
                .form(json!({ "usaha_id": usaha.id }))
                .attach("berkas", Attachment::from_data(isi, nama))
                .await
        }
    };

    // Ekstensi yang bisa dieksekusi / tidak didukung.
    for nama in ["rakus.exe", "shell.php", "x.sh", "tanpa-ekstensi", "ganda.txt.exe"] {
        unggah(nama, b"isi".to_vec()).await.assert_status(422);
    }
    assert_eq!(DokumenPengetahuan::query().count().await.unwrap(), 0);

    // Terlalu besar (> 10 MB).
    let besar = vec![b'a'; 10 * 1024 * 1024 + 1];
    let r = unggah("besar.txt", besar).await;
    assert!(matches!(r.status().as_u16(), 413 | 422), "status {}", r.status().as_u16());
    assert_eq!(DokumenPengetahuan::query().count().await.unwrap(), 0);

    // Nama berkas path traversal: diterima sebagai label saja, jalur simpan
    // berasal dari id/hash server sehingga tidak keluar direktori.
    let r = unggah("../../../etc/passwd.txt", b"harga kopi 20 ribu".to_vec()).await;
    r.assert_status(201);
    let dok = DokumenPengetahuan::query().first().await.unwrap().unwrap();
    assert_eq!(dok.usaha_id, usaha.id);
    let jalur = app::pengetahuan::proses::jalur_berkas_hash(dok.usaha_id, dok.id, &dok.tipe, &dok.hash_isi);
    assert!(!jalur.contains(".."), "jalur simpan tidak boleh memuat '..': {jalur}");
}

#[laravel::test]
async fn rahasia_tidak_bocor_di_log(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;

    log_error::catat(
        log_error::ERROR,
        log_error::SISTEM,
        "gagal memanggil provider",
        Some(json!({
            "api_key": "sk-RAHASIA-PENUH-1234567890",
            "headers": { "Authorization": "Bearer tok_RAHASIA_BESAR_abcdef" },
            "dalam": [{ "webhook_secret": "whsec_RAHASIA_ZZZZ9999" }],
            "aman": "nilai biasa",
        })),
        Some(usaha.id),
        None,
    )
    .await;

    let tersimpan = LogError::query().first().await.unwrap().unwrap();
    let konteks = tersimpan.konteks.clone().unwrap();
    for rahasia in ["RAHASIA-PENUH", "RAHASIA_BESAR", "RAHASIA_ZZZZ"] {
        assert!(!konteks.contains(rahasia), "rahasia bocor di DB: {konteks}");
    }
    assert!(konteks.contains("nilai biasa"));
    assert!(konteks.contains("****7890"));

    let daftar = app.get("/api/log-error").acting_as(&owner).await.assert_ok().json().to_string();
    for rahasia in ["RAHASIA-PENUH", "RAHASIA_BESAR", "RAHASIA_ZZZZ"] {
        assert!(!daftar.contains(rahasia), "rahasia bocor di API log");
    }
}
