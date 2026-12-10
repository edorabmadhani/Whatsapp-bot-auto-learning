use laravel::testing::prelude::*;

use app::models::{Pengaturan, TemplatePesan, Usaha, User};

#[laravel::test]
async fn crud_penuh_mode_satu(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    // usaha_id kosong di mode satu → usaha Utama.
    let r = app
        .post("/api/template")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "sapa_kembali", "isi": "Halo {{1}}, terima kasih sudah menghubungi kami." }))
        .await;
    r.assert_created().assert_json_path("data.bahasa", "id");
    let utama = Usaha::utama().await.unwrap();
    let t = TemplatePesan::query().get().await.unwrap().into_iter().next().unwrap();
    assert_eq!(t.usaha_id, utama.id);

    app.patch(&format!("/api/template/{}", t.id))
        .acting_as(&user)
        .json(serde_json::json!({ "isi": "Halo {{1}}!" }))
        .await
        .assert_ok()
        .assert_json_path("data.isi", "Halo {{1}}!");

    app.get("/api/template")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1);

    app.delete(&format!("/api/template/{}", t.id))
        .acting_as(&user)
        .await
        .assert_no_content();
    app.get("/api/template")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 0);
}

#[laravel::test]
async fn nama_ganda_satu_usaha_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let body = serde_json::json!({ "nama": "promo", "isi": "Isi promo" });
    app.post("/api/template")
        .acting_as(&user)
        .json(body.clone())
        .await
        .assert_created();
    app.post("/api/template")
        .acting_as(&user)
        .json(body)
        .await
        .assert_status(422);
}

/// Regresi Audit #3 F-TPL-1: nama template yang sudah dihapus boleh
/// dipakai ulang — cek duplikat hanya menghitung baris aktif, dan
/// DELETE kini menghapus permanen (bukan soft-delete).
#[laravel::test]
async fn nama_template_nonaktif_boleh_dipakai_ulang(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let body = serde_json::json!({ "nama": "promo", "isi": "Isi promo" });
    app.post("/api/template")
        .acting_as(&user)
        .json(body.clone())
        .await
        .assert_created();
    let t = TemplatePesan::query().get().await.unwrap().into_iter().next().unwrap();
    app.delete(&format!("/api/template/{}", t.id))
        .acting_as(&user)
        .await
        .assert_no_content();
    app.post("/api/template")
        .acting_as(&user)
        .json(body)
        .await
        .assert_created();
}

#[laravel::test]
async fn usaha_tidak_ada_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/template")
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_id": 9999, "nama": "x", "isi": "y" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn render_parameter(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    app.post("/api/template")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "t", "isi": "Halo {{1}}, pesanan {{2}} siap." }))
        .await
        .assert_created();
    let t = TemplatePesan::query().get().await.unwrap().into_iter().next().unwrap();
    assert_eq!(t.render(&["Budi".into(), "A-1".into()]), "Halo Budi, pesanan A-1 siap.");
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/template").await.assert_status(401);
    app.post("/api/template")
        .json(serde_json::json!({ "nama": "x", "isi": "y" }))
        .await
        .assert_status(401);
}
