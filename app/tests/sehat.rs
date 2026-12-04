use laravel::testing::prelude::*;

#[laravel::test]
async fn up_menjawab_ok(app: Application) {
    app.get("/up").await.assert_ok();
}
