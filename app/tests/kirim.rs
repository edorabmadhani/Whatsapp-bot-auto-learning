use laravel::http::client;
use laravel::testing::prelude::*;

use app::models::{KoneksiKirim, User};

fn profil() -> serde_json::Value {
    serde_json::json!({"success":true,"data":{"phone":{"display_phone_number":"+62 812-3456-7890"},"scopes":["messages:send"]}})
}

#[laravel::test]
async fn key_benar_disimpan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    let response = app
        .post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await;
    response
        .assert_created()
        .assert_json_path("data.nomor", "6281234567890")
        .assert_json_path("data.api_key", "****a1b2");

    http.assert_sent(|req| req.header("authorization") == Some("Bearer kir_test_a1b2"));

    let mentah: Option<String> = laravel::db::table("koneksi_kirim")
        .value("api_key")
        .await
        .unwrap();
    assert_ne!(mentah.as_deref(), Some("kir_test_a1b2"));
}

#[laravel::test]
async fn key_ditolak_tidak_disimpan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", 401);

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_salah" }))
        .await
        .assert_status(422)
        .assert_json_path("message", "API key Kirim ditolak");

    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn kirim_mati(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let http = client::fake().with("api.kirim.ozolab.id/v1/me", client::failed_connection());

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_status(502)
        .assert_json_path("message", "Kirim tidak bisa dihubungi, coba lagi beberapa saat lagi");

    http.assert_sent_count(3);
    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn gangguan_transport_sesaat_dicoba_ulang(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let http = client::fake().with(
        "api.kirim.ozolab.id/v1/me",
        client::sequence()
            .push(client::failed_connection())
            .push(client::response().json(profil())),
    );

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created()
        .assert_json_path("data.nomor", "6281234567890");

    http.assert_sent_count(2);
    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn key_ditolak_tidak_dicoba_ulang(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let http = client::fake().with("api.kirim.ozolab.id/v1/me", 401);

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_salah" }))
        .await
        .assert_status(422);

    http.assert_sent_count(1);
}

#[laravel::test]
async fn status_upstream_galat_ditampilkan_tanpa_key(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let http = client::fake().with(
        "api.kirim.ozolab.id/v1/me",
        client::response()
            .status(500)
            .json(serde_json::json!({ "success": false, "message": "Layanan sedang\npemeliharaan untuk kir_test_a1b2" })),
    );

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_status(502)
        .assert_json_path(
            "message",
            "Kirim membalas status 500: Layanan sedang pemeliharaan untuk ****",
        );

    http.assert_sent_count(1);
    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn status_upstream_tanpa_message_tetap_format_lama(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", 503);

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_status(502)
        .assert_json_path("message", "Kirim membalas status 503");
}

#[laravel::test]
async fn nomor_sama_diperbarui(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created();
    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_c3d4" }))
        .await
        .assert_created()
        .assert_json_path("data.api_key", "****c3d4");

    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn json_tidak_pernah_bocor(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created();

    let response = app.get("/api/kirim").acting_as(&user).await;
    response.assert_ok();
    let body = format!("{:?}", response);
    assert!(!body.contains("kir_test_a1b2"), "key mentah bocor di GET /api/kirim");
}

fn profil_dua_nomor() -> serde_json::Value {
    serde_json::json!({"success":true,"data":{
        "phone":{"phone_number_id":"111","display_phone_number":"+62 812-3456-7890"},
        "phones":[
            {"phone_number_id":"111","display_phone_number":"+62 812-3456-7890"},
            {"phone_number_id":"222","display_phone_number":"+62 822-0000-1111"}
        ],
        "scopes":["send","read"]}})
}

#[laravel::test]
async fn satu_key_dua_nomor_official(app: Application) {
    use app::models::{Nomor, Usaha};
    use laravel::model::{create, update};

    let user = User::factory().superadmin().create().await.unwrap();
    let usaha = Usaha::utama().await.unwrap();
    // Baris official lama (nomor utama) sudah ditempel & diberi label.
    let mut lama = create!(Nomor {
        nomor: "6281234567890",
        jalur: "official",
        status: "terputus",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    update!(lama { usaha_id: Some(usaha.id), label: Some("CS".to_owned()), aktif: true }).await.unwrap();
    // Baris unofficial nomor kedua tidak boleh tersentuh.
    let unofficial = create!(Nomor {
        nomor: "6282200001111",
        jalur: "unofficial",
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil_dua_nomor()));
    for key in ["kir_test_a1b2", "kir_test_c3d4"] {
        app.post("/api/kirim")
            .acting_as(&user)
            .json(serde_json::json!({ "api_key": key }))
            .await
            .assert_created();
    }
    app.get("/api/nomor").acting_as(&user).await.assert_ok();

    let k = KoneksiKirim::query().first().await.unwrap().unwrap();
    assert_eq!(k.nomor_list(), vec!["6281234567890".to_owned(), "6282200001111".to_owned()]);

    let official = Nomor::query().filter(Nomor::jalur.eq("official")).get().await.unwrap();
    assert_eq!(official.len(), 2, "tiap nomor tepat satu baris official");
    for n in &official {
        assert_eq!(n.koneksi_kirim_id, Some(k.id));
        assert_eq!(n.status, "terhubung");
    }
    let utama = Nomor::find(lama.id).await.unwrap().unwrap();
    assert_eq!(utama.usaha_id, Some(usaha.id));
    assert_eq!(utama.label.as_deref(), Some("CS"));
    assert!(utama.aktif);
    let kedua = Nomor::cari("6282200001111", "official").await.unwrap().unwrap();
    assert_eq!(kedua.usaha_id, None);
    assert!(!kedua.aktif);

    let u = Nomor::find(unofficial.id).await.unwrap().unwrap();
    assert_eq!(u.koneksi_kirim_id, None);
    assert_eq!(u.jalur, "unofficial");

    // Hapus koneksi: semua nomor official terputus, baris tetap ada.
    app.delete(&format!("/api/kirim/{}", k.id)).acting_as(&user).await.assert_status(204);
    let official = Nomor::query().filter(Nomor::jalur.eq("official")).get().await.unwrap();
    assert_eq!(official.len(), 2);
    assert!(official.iter().all(|n| n.status == "terputus" && n.koneksi_kirim_id.is_none()));
}

#[laravel::test]
async fn nomor_hilang_dari_profil_ditandai_terputus(app: Application) {
    use app::models::Nomor;

    let user = User::factory().superadmin().create().await.unwrap();
    {
        let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil_dua_nomor()));
        app.post("/api/kirim")
            .acting_as(&user)
            .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
            .await
            .assert_created();
    }
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));
    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_c3d4" }))
        .await
        .assert_created();

    let kedua = Nomor::cari("6282200001111", "official").await.unwrap().unwrap();
    assert_eq!(kedua.status, "terputus");
    assert_eq!(kedua.koneksi_kirim_id, None);
    let utama = Nomor::cari("6281234567890", "official").await.unwrap().unwrap();
    assert_eq!(utama.status, "terhubung");
}

#[laravel::test]
async fn sinkron_melengkapi_daftar_koneksi_lama(app: Application) {
    use app::models::Nomor;
    use laravel::model::create;

    create!(KoneksiKirim {
        nomor: "6281234567890",
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake()
        .with("api.kirim.ozolab.id/v1/me", client::response().json(profil_dua_nomor()))
        .with("api.kirim.ozolab.id/v1/conversations", client::response().json(serde_json::json!({"data":[]})));

    app.command("kirim:sinkron").await.assert_successful();

    let official = Nomor::query().filter(Nomor::jalur.eq("official")).get().await.unwrap();
    assert_eq!(official.len(), 2);
    assert!(KoneksiKirim::query().first().await.unwrap().unwrap().daftar_nomor.is_some());
}
