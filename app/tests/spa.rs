use laravel::testing::prelude::*;

fn siapkan_index() {
    let path = std::path::Path::new("public/index.html");
    if !path.exists() {
        std::fs::create_dir_all("public").unwrap();
        std::fs::write(path, "<!doctype html><html><body><div id=\"root\"></div></body></html>").unwrap();
    }
}

#[laravel::test]
async fn rute_spa_dapat_index(app: Application) {
    siapkan_index();
    app.get("/pengaturan")
        .await
        .assert_ok()
        .assert_see("<div id=\"root\">");
}

#[laravel::test]
async fn api_tak_dikenal_404_json(app: Application) {
    app.get("/api/tidak-ada")
        .await
        .assert_status(404)
        .assert_json_path("success", false);
}

#[laravel::test]
async fn aset_tidak_ada_404(app: Application) {
    siapkan_index();
    app.get("/assets/x.js").await.assert_status(404);
}
